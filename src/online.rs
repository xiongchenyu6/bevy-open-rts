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
mod name;
mod orders;
mod recovery;
mod rooms;
mod talk;
mod world;

use lobby::{HOST_PLAYER, HostRoom, OnlineMatch};
use rooms::Inbox;
use talk::Talk;

pub(crate) use lifecycle::{OnlineLifecycle, trouble};
pub(crate) use lobby::{Lobby, LobbyCommand, Occupant};
pub(crate) use name::{fitted_name, keep_name, restore_name};
pub(crate) use rooms::OpenRoom;

/// Players with different numbers cannot meet.
const ONLINE_PROTOCOL: u16 = 8;
const DEFAULT_SERVICE_URL: &str = "https://open-bevy-signaling.xiongchenyu6.workers.dev";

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

/// A tab of a browser keeps its key, so that its player can come back when the page had to be
/// loaded anew.
fn session_key() -> String {
    let key = Uuid::new_v4().simple().to_string();
    #[cfg(target_arch = "wasm32")]
    let key = crate::web_delivery::kept_in_tab("open-rts-player", key);
    key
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

/// What is known about the open rooms.
#[derive(Clone, Debug, Default, PartialEq)]
pub(crate) enum Rooms {
    /// The first answer of the service is still to come.
    #[default]
    Unknown,
    Listed(Vec<OpenRoom>),
    /// The service does not answer.
    Unreachable,
}

/// The room that this machine is in, if any.
#[derive(Resource)]
pub(crate) struct OnlineSession {
    pub(crate) phase: OnlinePhase,
    pub(crate) is_host: bool,
    pub(crate) service_url: String,
    /// The name as the player has typed it. It may be empty: see [`OnlineSession::name`].
    pub(crate) typed_name: String,
    /// One line about what goes on.
    pub(crate) status: String,
    pub(crate) rooms: Rooms,
    pub(crate) lobby: Option<Lobby>,
    /// The number of this player in the room.
    pub(crate) player: Option<u64>,
    room: Option<RoomDescriptor>,
    /// The last room that this player has opened and closed. The service still lists it for a while.
    closed_room: Option<RoomCode>,
    /// Proves after a lost connection that it is the same player.
    session_key: String,
    host_peer: Option<PeerId>,
    since_hello: f32,
    running: Option<OnlineMatch>,
    host_room: Option<HostRoom>,
    /// How long the host has shown nothing of the match.
    silence: f32,
}

impl Default for OnlineSession {
    fn default() -> Self {
        Self {
            phase: OnlinePhase::Home,
            is_host: false,
            service_url: service_url(),
            typed_name: String::new(),
            status: String::new(),
            rooms: Rooms::Unknown,
            lobby: None,
            player: None,
            room: None,
            closed_room: None,
            session_key: session_key(),
            host_peer: None,
            since_hello: 0.0,
            running: None,
            host_room: None,
            silence: 0.0,
        }
    }
}

impl OnlineSession {
    fn say(&mut self, status: impl Into<String>) {
        self.status = status.into();
    }

    /// Out of the room. The list of the others is asked for anew.
    fn reset(&mut self) {
        let own_room = self.room.take().filter(|_| self.is_host);
        *self = Self {
            service_url: std::mem::take(&mut self.service_url),
            typed_name: std::mem::take(&mut self.typed_name),
            session_key: std::mem::take(&mut self.session_key),
            closed_room: own_room
                .map(|room| room.room_code)
                .or(self.closed_room.take()),
            ..default()
        };
    }

    pub(crate) fn room_code(&self) -> Option<&str> {
        self.room.as_ref().map(|room| room.room_code.as_str())
    }

    /// The name of the person who leads a team in the match that runs.
    pub(crate) fn leader(&self, team: Team) -> Option<&str> {
        let player = self.running.as_ref()?.player_of(team)?;
        self.lobby.as_ref()?.name_of(player)
    }
}

/// A room as the service describes it.
#[cfg(test)]
fn described_room(code: &str) -> RoomDescriptor {
    RoomDescriptor {
        game_id: rooms::game_id(),
        build_id: rooms::build_id(),
        session_protocol: open_bevy_protocol::SESSION_PROTOCOL_VERSION,
        game_protocol: ONLINE_PROTOCOL,
        room_code: RoomCode::new(code).unwrap(),
        visibility: RoomVisibility::Public,
        max_peers: 8,
        peer_count: 1,
        host_connected: true,
        host_peer_id: None,
        created_at_unix_ms: 1,
        expires_at_unix_ms: 100_000_000,
        metadata: BTreeMap::default(),
    }
}

#[cfg(test)]
impl OnlineSession {
    /// As if this player sat in a room, without a connection to anybody.
    pub(crate) fn sit_in(&mut self, lobby: Lobby, player: u64) {
        self.phase = OnlinePhase::Lobby;
        self.is_host = player == HOST_PLAYER;
        self.player = Some(player);
        self.lobby = Some(lobby);
        self.room = Some(described_room("5595BC06"));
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
    CreateRoom,
    /// By its code.
    JoinRoom(String),
    Lobby(LobbyCommand),
    StartMatch,
    /// Back to the list of rooms, also from a door where nobody has answered yet.
    LeaveRoom,
}

pub(crate) fn add_online_scene(app: &mut App) -> &mut App {
    app.init_resource::<OnlineSession>()
        .init_resource::<OnlineTransport>()
        .init_resource::<OnlineLifecycle>()
        .init_resource::<Inbox>()
        .init_resource::<rooms::Lookout>()
        .init_resource::<world::Replica>()
        .init_resource::<world::Broadcast>()
        .init_resource::<orders::CommandOutbox>()
        .init_resource::<orders::CommandInbox>()
        .add_message::<OnlineRequest>()
        .add_systems(OnEnter(AppScreen::InMatch), reset_for_match)
        .add_systems(OnEnter(AppScreen::OnlineLobby), rooms::look_anew)
        .add_systems(OnExit(AppScreen::OnlineLobby), leave_the_page)
        .add_systems(
            Update,
            (
                rooms::hear_answers,
                serve_requests,
                rooms::look_for_rooms.run_if(in_state(AppScreen::OnlineLobby)),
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
    mut session: ResMut<OnlineSession>,
) {
    session.silence = 0.0;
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
            OnlineRequest::CreateRoom => rooms::create(session, transport, &inbox),
            OnlineRequest::JoinRoom(code) => rooms::join(session, transport, &inbox, code),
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

/// Leaves the room, or the door of one.
fn disconnect(session: &mut OnlineSession, transport: &mut OnlineTransport) {
    hang_up(session, transport);
    session.reset();
}

/// Ends the connection. The others hear it at once.
fn hang_up(session: &OnlineSession, transport: &mut OnlineTransport) {
    if let Some(socket) = transport.socket.as_mut() {
        let goodbye = if session.is_host {
            Talk::Closed
        } else {
            Talk::Goodbye
        };
        // Whoever cannot be reached any more finds it out alone.
        let _ = talk::send_to_all(socket, &goodbye);
        socket.close();
    }
    *transport = OnlineTransport {
        generation: transport.generation + 1,
        ..default()
    };
}

/// Nobody stays in a room without seeing it.
fn leave_the_page(mut session: ResMut<OnlineSession>, mut transport: ResMut<OnlineTransport>) {
    if session.phase != OnlinePhase::InMatch {
        disconnect(&mut session, &mut transport);
    }
}

/// What a player is told about a failure. The log has the details.
fn error_text(error: ClientError) -> String {
    warn!("Online play: {error}");
    let refusal = match &error {
        ClientError::Api { code, .. } => code.as_str(),
        _ => "",
    };
    let text = match refusal {
        "room_not_found" => t(
            "没有这个房间，请核对房间码。",
            "There is no such room. Check the code.",
        ),
        "host_not_connected" => host_has_left(),
        "build_mismatch" => lobby::Rejection::OtherVersion.text(),
        "room_full" => lobby::Rejection::Full.text(),
        _ => no_service(),
    };
    text.to_string()
}

fn no_service() -> &'static str {
    t(
        "连不上联机服务，请检查网络。",
        "The online service can't be reached. Check your connection.",
    )
}

fn host_has_left() -> &'static str {
    t("房主已经离开。", "The host has left.")
}

/// Seconds since the last frame for somebody who waits. A page that stood still in the background
/// or draws very slowly has not waited all that time.
fn waited(time: &Time<Real>) -> f32 {
    time.delta_secs().min(0.5)
}
