//! Matches between players in different places.
//!
//! One player opens a room and is its host: the match runs on that machine. The others send it
//! their commands and get the [`Battlefield`] back. A small service lists the rooms and brings
//! the players together; after that they talk to each other directly.

use std::{
    collections::{BTreeMap, HashMap, HashSet, VecDeque},
    future::Future,
    sync::{Arc, Mutex},
};

use bevy::tasks::IoTaskPool;
use open_bevy_net::{
    ClientError, MessageLoopFuture, OpenBevyGameClient, PeerId, TransportConfig, TransportEvent,
    WebRtcTransport, decode_snapshot_payload, encode_snapshot_payload,
};
use open_bevy_protocol::{
    BuildId, CreateRoomResponse, GameId, PlayerName, RoomCode, RoomDescriptor, RoomListResponse,
    RoomVisibility, ServiceConfigResponse,
};
use uuid::Uuid;

use crate::*;

mod lifecycle;
mod lobby;
mod orders;
mod recovery;
mod rooms;
mod talk;
mod world;

use lobby::{HOST_PLAYER, HostRoom, OnlineMatch};
use rooms::Inbox;
use talk::Talk;

pub(crate) use lifecycle::OnlineLifecycle;
pub(crate) use lobby::{Lobby, LobbyCommand, Occupant};

/// Players with different numbers cannot meet.
const ONLINE_PROTOCOL: u16 = 7;
const DEFAULT_SERVICE_URL: &str = "https://open-bevy-signaling.xiongchenyu6.workers.dev";
const LONGEST_STATUS_BYTES: usize = 180;

/// Where rooms are listed: the address that this run names, or the build, or the public service.
fn service_url() -> String {
    #[cfg(target_arch = "wasm32")]
    let named = crate::web_delivery::local_service();
    #[cfg(not(target_arch = "wasm32"))]
    let named = std::env::var("OPEN_BEVY_SIGNALING_URL").ok();
    named
        .or_else(|| option_env!("OPEN_BEVY_SIGNALING_URL").map(str::to_string))
        .filter(|url| !url.is_empty())
        .unwrap_or_else(|| DEFAULT_SERVICE_URL.to_string())
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) enum OnlinePhase {
    /// Not in a room.
    #[default]
    Home,
    Connecting,
    Lobby,
    InMatch,
}

/// The room that this machine is in, if any.
#[derive(Resource)]
pub(crate) struct OnlineSession {
    pub(crate) phase: OnlinePhase,
    pub(crate) is_host: bool,
    pub(crate) service_url: String,
    pub(crate) player_name: String,
    /// One line about what goes on.
    pub(crate) status: String,
    /// Rooms that one can join.
    pub(crate) rooms: Vec<RoomDescriptor>,
    pub(crate) lobby: Option<Lobby>,
    /// The number of this player in the room.
    pub(crate) player: Option<u64>,
    room: Option<RoomDescriptor>,
    /// Proves after a lost connection that it is the same player.
    session_key: String,
    host_peer: Option<PeerId>,
    since_hello: f32,
    running: Option<OnlineMatch>,
    host_room: Option<HostRoom>,
}

impl Default for OnlineSession {
    fn default() -> Self {
        Self {
            phase: OnlinePhase::Home,
            is_host: false,
            service_url: service_url(),
            player_name: t("指挥官", "Commander").to_string(),
            status: String::new(),
            rooms: Vec::new(),
            lobby: None,
            player: None,
            room: None,
            session_key: Uuid::new_v4().simple().to_string(),
            host_peer: None,
            since_hello: 0.0,
            running: None,
            host_room: None,
        }
    }
}

impl OnlineSession {
    fn say(&mut self, status: impl Into<String>) {
        let mut status = status.into();
        let end = status.floor_char_boundary(LONGEST_STATUS_BYTES);
        status.truncate(end);
        self.status = status;
    }

    /// Out of the room.
    fn reset(&mut self) {
        *self = Self {
            service_url: std::mem::take(&mut self.service_url),
            player_name: std::mem::take(&mut self.player_name),
            session_key: std::mem::take(&mut self.session_key),
            rooms: std::mem::take(&mut self.rooms),
            ..default()
        };
    }

    pub(crate) fn room_code(&self) -> Option<&str> {
        self.room.as_ref().map(|room| room.room_code.as_str())
    }
}

/// The connection to the others.
#[derive(Resource, Default)]
struct OnlineTransport {
    socket: Option<WebRtcTransport>,
    config: Option<TransportConfig>,
    /// Counts connections, so that news about an old one can be told from the present one.
    generation: u64,
    recovering: bool,
    needs_rebuild: bool,
    authority_pending: bool,
    retry_elapsed: f32,
}

/// What the player wants from the online menu.
#[derive(Message, Clone, Debug, PartialEq)]
pub(crate) enum OnlineRequest {
    FindRooms,
    CreateRoom,
    /// By its code.
    JoinRoom(String),
    Lobby(LobbyCommand),
    StartMatch,
    /// Back to the list of rooms.
    LeaveRoom,
}

pub(crate) fn add_online_scene(app: &mut App) -> &mut App {
    app.init_resource::<OnlineSession>()
        .init_resource::<OnlineTransport>()
        .init_resource::<OnlineLifecycle>()
        .init_resource::<Inbox>()
        .init_resource::<world::Replica>()
        .init_resource::<world::Broadcast>()
        .init_resource::<orders::CommandOutbox>()
        .init_resource::<orders::CommandInbox>()
        .add_message::<OnlineRequest>()
        .add_systems(OnEnter(AppScreen::InMatch), reset_for_match)
        .add_systems(
            Update,
            (
                rooms::hear_answers,
                serve_requests,
                talk::poll_transport,
                recovery::recover_transport,
                lifecycle::process_lifecycle,
                lifecycle::wait_for_each_other.run_if(in_state(AppScreen::InMatch)),
                world::show_frame,
            )
                .chain()
                .before(SimulationPhase::UiAndManagement),
        )
        .add_systems(
            Update,
            (orders::send_commands, orders::receive_commands)
                .chain()
                .in_set(SimulationPhase::UiAndManagement)
                .after(ai_director)
                .before(carry_out_commands)
                .run_if(match_in_progress),
        )
        .add_systems(
            Update,
            glide
                .in_set(SimulationPhase::PostCombat)
                .run_if(in_state(AppScreen::InMatch))
                .run_if(online_client_match),
        )
        .add_systems(
            Last,
            (world::note_events, world::send_frame)
                .chain()
                .run_if(in_state(AppScreen::InMatch)),
        );
    app
}

fn reset_for_match(
    mut replica: ResMut<world::Replica>,
    mut broadcast: ResMut<world::Broadcast>,
    mut outbox: ResMut<orders::CommandOutbox>,
    mut inbox: ResMut<orders::CommandInbox>,
    mut lifecycle: ResMut<OnlineLifecycle>,
    mut flow: ResMut<MatchFlow>,
    session: Res<OnlineSession>,
) {
    *replica = default();
    *broadcast = default();
    *outbox = default();
    *inbox = default();
    *lifecycle = OnlineLifecycle::of_match(session.lobby.as_ref());
    flow.is_waiting = false;
}

/// Whether the match is played out on this machine.
pub(crate) fn online_match_is_authoritative(session: Option<Res<OnlineSession>>) -> bool {
    session.is_none_or(|session| session.phase != OnlinePhase::InMatch || session.is_host)
}

/// Whether other people play along.
pub(crate) fn is_online_match(session: Option<&OnlineSession>) -> bool {
    session.is_some_and(|session| session.phase == OnlinePhase::InMatch)
}

fn online_client_match(session: Option<Res<OnlineSession>>) -> bool {
    session.is_some_and(|session| session.phase == OnlinePhase::InMatch && !session.is_host)
}

fn serve_requests(
    mut requests: MessageReader<OnlineRequest>,
    mut session: ResMut<OnlineSession>,
    mut transport: ResMut<OnlineTransport>,
    inbox: Res<Inbox>,
    mut setup: ResMut<MatchSetupSettings>,
    mut next_state: ResMut<NextState<AppScreen>>,
) {
    for request in requests.read() {
        let (session, transport) = (&mut *session, &mut *transport);
        match request {
            OnlineRequest::FindRooms => rooms::find(session, &inbox),
            OnlineRequest::CreateRoom => rooms::create(session, &inbox),
            OnlineRequest::JoinRoom(code) => rooms::join(session, &inbox, code),
            OnlineRequest::Lobby(command) => {
                talk::submit_lobby_command(session, transport, *command)
            }
            OnlineRequest::StartMatch => {
                talk::start_match(session, transport, &mut setup, &mut next_state);
            }
            OnlineRequest::LeaveRoom => disconnect(session, transport),
        }
    }
}

fn connect(
    transport: &mut OnlineTransport,
    inbox: &Inbox,
    config: TransportConfig,
) -> Result<(), String> {
    if let Some(socket) = transport.socket.as_mut() {
        socket.close();
    }
    transport.generation += 1;
    transport.config = Some(config.clone());
    let (socket, message_loop) = WebRtcTransport::connect(config).map_err(error_text)?;
    transport.socket = Some(socket);
    rooms::spawn_message_loop(inbox, transport.generation, message_loop);
    Ok(())
}

fn disconnect(session: &mut OnlineSession, transport: &mut OnlineTransport) {
    if let Some(socket) = transport.socket.as_mut() {
        socket.close();
    }
    *transport = OnlineTransport {
        generation: transport.generation + 1,
        ..default()
    };
    session.reset();
    session.say(t("已离开房间", "You left the room"));
}

fn error_text(error: ClientError) -> String {
    error.to_string()
}
