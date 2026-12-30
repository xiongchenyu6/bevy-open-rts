//! Talks to the service that knows the open rooms.

use super::*;

/// Seconds between an answer and the next question for the open rooms.
const PAUSE_SECONDS: f32 = 4.0;
/// Seconds after which a service that says nothing counts as out of reach.
const PATIENCE_SECONDS: f32 = 10.0;
/// More rooms than this are not worth a list.
const MOST_ROOMS: usize = 64;

/// Answers of the service and news from connections, from other threads.
#[derive(Resource, Clone, Default)]
pub(super) struct Inbox(Arc<Mutex<VecDeque<Answer>>>);

pub(super) enum Answer {
    /// The room that the player wanted to open, if the player has not gone away since.
    Created {
        generation: u64,
        room: Result<(CreateRoomResponse, ServiceConfigResponse), String>,
    },
    /// The room that the player wanted to enter.
    Joined {
        generation: u64,
        room: Result<(RoomDescriptor, ServiceConfigResponse), String>,
    },
    Rooms {
        question: u64,
        found: Result<RoomListResponse, String>,
    },
    /// A connection has ended.
    Stopped { generation: u64, reason: String },
    /// Who the host is, asked for after the connection was lost. None if the room is gone.
    Host {
        generation: u64,
        room: Result<Option<RoomDescriptor>, String>,
    },
}

fn deliver(inbox: &Inbox, answer: Answer) {
    if let Ok(mut answers) = inbox.0.lock() {
        answers.push_back(answer);
    }
}

#[cfg(not(target_arch = "wasm32"))]
pub(super) fn ask(inbox: &Inbox, question: impl Future<Output = Answer> + Send + 'static) {
    let inbox = inbox.clone();
    IoTaskPool::get()
        .spawn(async move { deliver(&inbox, question.await) })
        .detach();
}

#[cfg(target_arch = "wasm32")]
pub(super) fn ask(inbox: &Inbox, question: impl Future<Output = Answer> + 'static) {
    let inbox = inbox.clone();
    IoTaskPool::get()
        .spawn_local(async move { deliver(&inbox, question.await) })
        .detach();
}

pub(super) fn spawn_message_loop(inbox: &Inbox, generation: u64, message_loop: MessageLoopFuture) {
    ask(inbox, async move {
        let reason = match message_loop.await {
            Ok(()) => "it has ended".to_string(),
            Err(error) => error.to_string(),
        };
        Answer::Stopped { generation, reason }
    });
}

pub(super) fn game_id() -> GameId {
    GameId::new("bevy-open-rts").expect("the id of the game is valid")
}

pub(super) fn build_id() -> BuildId {
    let build = option_env!("OPEN_BEVY_BUILD_ID")
        .filter(|value| !value.is_empty())
        .unwrap_or(env!("CARGO_PKG_VERSION"));
    BuildId::new(build).expect("the id of the build is valid")
}

/// The client for the service.
pub(super) fn client(session: &OnlineSession) -> Result<OpenBevyGameClient, String> {
    let url = session.service_url.trim();
    OpenBevyGameClient::new(url, game_id(), build_id(), ONLINE_PROTOCOL).map_err(error_text)
}

/// When the open rooms are asked for. It goes on for as long as the player looks for one.
#[derive(Resource, Default)]
pub(super) struct Lookout {
    /// The number of the last question. Answers to older ones come too late.
    question: u64,
    is_waiting: bool,
    /// Since the question, or since its answer.
    seconds: f32,
}

#[derive(Debug, PartialEq)]
enum Look {
    Rest,
    /// The question with this number is due.
    Ask(u64),
    GiveUp,
}

impl Lookout {
    /// `is_new` when nothing is known yet.
    fn go_on(&mut self, seconds: f32, is_new: bool) -> Look {
        self.seconds += seconds;
        if self.is_waiting {
            if self.seconds < PATIENCE_SECONDS {
                return Look::Rest;
            }
            self.rest();
            return Look::GiveUp;
        }
        if !is_new && self.seconds < PAUSE_SECONDS {
            return Look::Rest;
        }
        self.question += 1;
        self.is_waiting = true;
        self.seconds = 0.0;
        Look::Ask(self.question)
    }

    fn rest(&mut self) {
        self.is_waiting = false;
        self.seconds = 0.0;
    }
}

/// What was listed the last time may be long gone.
pub(super) fn look_anew(mut session: ResMut<OnlineSession>, mut lookout: ResMut<Lookout>) {
    session.rooms = Rooms::Unknown;
    lookout.rest();
}

pub(super) fn look_for_rooms(
    time: Res<Time<Real>>,
    mut session: ResMut<OnlineSession>,
    mut lookout: ResMut<Lookout>,
    inbox: Res<Inbox>,
) {
    if session.phase != OnlinePhase::Home {
        return;
    }
    let is_new = matches!(session.rooms, Rooms::Unknown);
    match lookout.go_on(waited(&time), is_new) {
        Look::Rest => {}
        Look::GiveUp => session.rooms = Rooms::Unreachable,
        Look::Ask(question) => match client(&session) {
            Ok(client) => ask(&inbox, async move {
                let found = client.list_rooms().await.map_err(error_text);
                Answer::Rooms { question, found }
            }),
            Err(_) => session.rooms = Rooms::Unreachable,
        },
    }
}

/// An open room as it is listed.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct OpenRoom {
    pub(crate) code: String,
    pub(crate) host: String,
    pub(crate) people: u16,
    /// Players of another version cannot come in.
    pub(crate) is_other_version: bool,
}

/// The rooms where somebody waits, those that one can enter first and the newest first. The
/// service lists a room for a while after its host has gone.
fn open_rooms(mut found: Vec<RoomDescriptor>, closed_room: Option<&RoomCode>) -> Vec<OpenRoom> {
    let own_build = build_id();
    found.retain(|room| room.host_connected && Some(&room.room_code) != closed_room);
    found.sort_by_key(|room| {
        (
            room.build_id != own_build,
            std::cmp::Reverse(room.created_at_unix_ms),
        )
    });
    found.truncate(MOST_ROOMS);
    found
        .into_iter()
        .map(|room| {
            let host = room.metadata.get("host").map(|name| fitted_name(name));
            OpenRoom {
                host: host
                    .filter(|name| !name.trim().is_empty())
                    .unwrap_or_else(|| t("房主", "Host").into()),
                people: room.peer_count.max(1),
                is_other_version: room.build_id != own_build,
                code: room.room_code.as_str().to_string(),
            }
        })
        .collect()
}

/// Goes to the door of a room. Not from inside of another one.
fn set_out(session: &mut OnlineSession, status: &str) -> Option<OpenBevyGameClient> {
    if session.phase != OnlinePhase::Home {
        return None;
    }
    match client(session) {
        Ok(client) => {
            session.phase = OnlinePhase::Connecting;
            session.say(status);
            Some(client)
        }
        Err(problem) => {
            session.say(problem);
            None
        }
    }
}

pub(super) fn create(session: &mut OnlineSession, transport: &OnlineTransport, inbox: &Inbox) {
    let Some(client) = set_out(session, t("正在创建房间…", "Creating a room…")) else {
        return;
    };
    let generation = transport.generation;
    let about = BTreeMap::from([("host".to_string(), session.name())]);
    ask(inbox, async move {
        let room = async {
            let config = client.service_config().await.map_err(error_text)?;
            let size = MAX_SKIRMISH_LOBBY_SLOTS as u16;
            let room = client
                .create_room(size, RoomVisibility::Public, about)
                .await;
            Ok((room.map_err(error_text)?, config))
        };
        Answer::Created {
            generation,
            room: room.await,
        }
    });
}

pub(super) fn join(
    session: &mut OnlineSession,
    transport: &OnlineTransport,
    inbox: &Inbox,
    code: &str,
) {
    let Ok(code) = RoomCode::new(code.trim().to_ascii_uppercase()) else {
        session.say(t("房间码不完整。", "The room code is not complete."));
        return;
    };
    let Some(client) = set_out(session, t("正在加入房间…", "Joining the room…")) else {
        return;
    };
    let generation = transport.generation;
    ask(inbox, async move {
        let room = async {
            let config = client.service_config().await.map_err(error_text)?;
            let room = client.room(&code).await.map_err(error_text)?;
            if room.build_id != build_id() {
                return Err(lobby::Rejection::OtherVersion.text().to_string());
            }
            if !room.host_connected {
                return Err(host_has_left().to_string());
            }
            Ok((room, config))
        };
        Answer::Joined {
            generation,
            room: room.await,
        }
    });
}

pub(super) fn hear_answers(
    mut session: ResMut<OnlineSession>,
    mut transport: ResMut<OnlineTransport>,
    mut lifecycle: ResMut<OnlineLifecycle>,
    mut lookout: ResMut<Lookout>,
    inbox: Res<Inbox>,
) {
    let answers = inbox
        .0
        .lock()
        .map(|mut answers| std::mem::take(&mut *answers));
    for answer in answers.unwrap_or_default() {
        let (session, transport) = (&mut *session, &mut *transport);
        // The player may have turned round at the door.
        let is_awaited = |session: &OnlineSession, generation: u64| {
            session.phase == OnlinePhase::Connecting && generation == transport.generation
        };
        let done = match answer {
            Answer::Created { generation, room } if is_awaited(session, generation) => {
                room.and_then(|(room, config)| open(session, transport, &inbox, room, config))
            }
            Answer::Joined { generation, room } if is_awaited(session, generation) => {
                room.and_then(|(room, config)| enter(session, transport, &inbox, room, config))
            }
            Answer::Created { .. } | Answer::Joined { .. } => Ok(()),
            Answer::Rooms { question, found } => {
                if question == lookout.question {
                    lookout.rest();
                    session.rooms = found.map_or(Rooms::Unreachable, |found| {
                        Rooms::Listed(open_rooms(found.rooms, session.closed_room.as_ref()))
                    });
                }
                Ok(())
            }
            Answer::Stopped { generation, reason } => {
                if recovery::is_present(transport, session, generation) {
                    lifecycle.lose_connection(&reason);
                }
                Ok(())
            }
            Answer::Host { generation, room } => {
                recovery::hear_host(session, transport, &mut lifecycle, &inbox, generation, room);
                Ok(())
            }
        };
        if let Err(problem) = done {
            session.reset();
            session.say(problem);
        }
    }
}

/// The room is there: the host waits in it.
fn open(
    session: &mut OnlineSession,
    transport: &mut OnlineTransport,
    inbox: &Inbox,
    room: CreateRoomResponse,
    config: ServiceConfigResponse,
) -> Result<(), String> {
    let name = session.player_name();
    connect(
        transport,
        inbox,
        TransportConfig::host(&room, name, config.ice_servers),
    )?;
    session.is_host = true;
    session.phase = OnlinePhase::Lobby;
    session.player = Some(HOST_PLAYER);
    session.host_room = Some(HostRoom::new(session.session_key.clone()));
    session.lobby = Some(Lobby::new(session.name()));
    session.room = Some(room.room);
    session.say("");
    Ok(())
}

/// The room exists: the guest knocks.
fn enter(
    session: &mut OnlineSession,
    transport: &mut OnlineTransport,
    inbox: &Inbox,
    room: RoomDescriptor,
    config: ServiceConfigResponse,
) -> Result<(), String> {
    let name = session.player_name();
    let (url, servers) = (&config.websocket_base_url, config.ice_servers);
    connect(
        transport,
        inbox,
        TransportConfig::player(url, &room, name, build_id(), None, servers),
    )?;
    session.room = Some(room);
    session.say(t("正在连接房主…", "Connecting to the host…"));
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn room(code: &str, host: &str, minute: u64) -> RoomDescriptor {
        RoomDescriptor {
            created_at_unix_ms: minute * 60_000,
            metadata: BTreeMap::from([("host".to_string(), host.to_string())]),
            ..described_room(code)
        }
    }

    #[test]
    fn only_rooms_where_somebody_waits_are_listed() {
        let mut deserted = room("DEAD0001", "Gone", 5);
        deserted.host_connected = false;
        let mut old = room("0DD00001", "Old", 9);
        old.build_id = BuildId::new("yesterday").unwrap();
        let own = room("0A000001", "Me", 4);
        let left = own.room_code.clone();
        let found = vec![
            old,
            room("AAAA0001", "First", 1),
            deserted,
            own,
            room("AAAA0002", " ", 3),
        ];
        let listed = open_rooms(found, Some(&left));
        let codes = listed.iter().map(|room| room.code.as_str());
        assert_eq!(
            codes.collect::<Vec<_>>(),
            ["AAAA0002", "AAAA0001", "0DD00001"]
        );
        assert_eq!(listed[0].host, "Host", "a room without a name");
        assert!(listed[2].is_other_version && !listed[1].is_other_version);
    }

    #[test]
    fn a_player_who_looks_for_a_room_asks_again_and_again_and_never_twice_at_once() {
        let mut lookout = Lookout::default();
        assert_eq!(lookout.go_on(0.0, true), Look::Ask(1), "at once");
        assert_eq!(lookout.go_on(1.0, true), Look::Rest);
        lookout.rest();
        assert_eq!(lookout.go_on(PAUSE_SECONDS * 0.9, false), Look::Rest);
        assert_eq!(lookout.go_on(PAUSE_SECONDS * 0.2, false), Look::Ask(2));
        assert_eq!(lookout.go_on(PATIENCE_SECONDS, false), Look::GiveUp);
        assert_eq!(lookout.go_on(PAUSE_SECONDS, false), Look::Ask(3));
    }

    #[test]
    fn a_room_that_opens_after_the_player_has_turned_round_stays_shut() {
        let mut app = build_game_app(GameAppMode::Headless);
        let world = app.world_mut();
        let inbox = world.resource::<Inbox>().clone();
        let answer = |generation| Answer::Joined {
            generation,
            room: Err("shut".into()),
        };
        // Not at any door, then at another one, then at this one.
        for (phase, generation, hears) in [
            (OnlinePhase::Home, 0, false),
            (OnlinePhase::Connecting, 7, false),
            (OnlinePhase::Connecting, 0, true),
        ] {
            let mut session = OnlineSession { phase, ..default() };
            session.say("before");
            world.insert_resource(session);
            deliver(&inbox, answer(generation));
            world.run_system_cached(hear_answers).unwrap();
            let status = &world.resource::<OnlineSession>().status;
            assert_eq!(status == "shut", hears, "{phase:?} {generation}");
        }
    }

    #[test]
    fn whoever_closes_a_room_does_not_see_it_again() {
        let own = room("0A000001", "Me", 4);
        let mut session = OnlineSession {
            phase: OnlinePhase::Lobby,
            is_host: true,
            room: Some(own.clone()),
            ..default()
        };
        session.reset();
        assert_eq!(session.closed_room, Some(own.room_code.clone()));
        let mut guest = OnlineSession {
            phase: OnlinePhase::Lobby,
            room: Some(own),
            ..default()
        };
        guest.reset();
        assert_eq!(guest.closed_room, None, "a guest may come back");
    }
}
