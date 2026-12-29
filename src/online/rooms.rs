//! Talks to the service that knows the open rooms.

use super::*;

/// Answers of the service and news from connections, from other threads.
#[derive(Resource, Clone, Default)]
pub(super) struct Inbox(Arc<Mutex<VecDeque<Answer>>>);

pub(super) enum Answer {
    Created(Result<(CreateRoomResponse, ServiceConfigResponse), String>),
    Joined(Result<(RoomDescriptor, ServiceConfigResponse), String>),
    Rooms(Result<RoomListResponse, String>),
    /// A connection has ended.
    Stopped {
        generation: u64,
        reason: String,
    },
    /// Who the host is, asked for after the connection was lost.
    Host {
        generation: u64,
        room: Result<RoomDescriptor, String>,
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
            Ok(()) => "the connection has ended".to_string(),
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

/// The client for the service, if the name of the player and the address are good.
pub(super) fn client(session: &mut OnlineSession) -> Option<OpenBevyGameClient> {
    if let Err(error) = PlayerName::new(session.player_name.trim()) {
        session.say(format!(
            "{}: {error}",
            t("玩家名无效", "This name can't be used")
        ));
        return None;
    }
    let url = session.service_url.trim();
    match OpenBevyGameClient::new(url, game_id(), build_id(), ONLINE_PROTOCOL) {
        Ok(client) => Some(client),
        Err(error) => {
            session.say(format!(
                "{}: {error}",
                t("服务地址无效", "Invalid server address")
            ));
            None
        }
    }
}

pub(super) fn find(session: &mut OnlineSession, inbox: &Inbox) {
    let Some(client) = client(session) else {
        return;
    };
    session.say(t("正在查找房间…", "Looking for rooms…"));
    ask(inbox, async move {
        Answer::Rooms(client.list_rooms().await.map_err(error_text))
    });
}

pub(super) fn create(session: &mut OnlineSession, inbox: &Inbox) {
    let Some(client) = client(session).filter(|_| session.phase == OnlinePhase::Home) else {
        return;
    };
    session.phase = OnlinePhase::Connecting;
    session.say(t("正在创建房间…", "Creating a room…"));
    let about = BTreeMap::from([("host".to_string(), session.player_name.trim().to_string())]);
    ask(inbox, async move {
        let room = async {
            let config = client.service_config().await.map_err(error_text)?;
            let size = MAX_SKIRMISH_LOBBY_SLOTS as u16;
            let room = client
                .create_room(size, RoomVisibility::Public, about)
                .await;
            Ok((room.map_err(error_text)?, config))
        };
        Answer::Created(room.await)
    });
}

pub(super) fn join(session: &mut OnlineSession, inbox: &Inbox, code: &str) {
    let Some(client) = client(session).filter(|_| session.phase == OnlinePhase::Home) else {
        return;
    };
    let Ok(code) = RoomCode::new(code.trim().to_ascii_uppercase()) else {
        session.say(t("房间码无效", "That isn't a valid room code"));
        return;
    };
    session.phase = OnlinePhase::Connecting;
    session.say(t("正在加入房间…", "Joining the room…"));
    ask(inbox, async move {
        let room = async {
            let config = client.service_config().await.map_err(error_text)?;
            Ok((client.room(&code).await.map_err(error_text)?, config))
        };
        Answer::Joined(room.await)
    });
}

pub(super) fn hear_answers(
    mut session: ResMut<OnlineSession>,
    mut transport: ResMut<OnlineTransport>,
    mut lifecycle: ResMut<OnlineLifecycle>,
    inbox: Res<Inbox>,
) {
    let answers = inbox
        .0
        .lock()
        .map(|mut answers| std::mem::take(&mut *answers));
    for answer in answers.unwrap_or_default() {
        let (session, transport) = (&mut *session, &mut *transport);
        let done = match answer {
            Answer::Created(room) => {
                room.and_then(|(room, config)| open(session, transport, &inbox, room, config))
            }
            Answer::Joined(room) => {
                room.and_then(|(room, config)| enter(session, transport, &inbox, room, config))
            }
            Answer::Rooms(Ok(found)) => {
                session.rooms = found.rooms;
                session.say(if session.rooms.is_empty() {
                    t(
                        "没有公开房间，创建一个吧",
                        "No open rooms. Create one yourself",
                    )
                } else {
                    ""
                });
                Ok(())
            }
            Answer::Rooms(Err(error)) => {
                session.say(error);
                Ok(())
            }
            Answer::Stopped { generation, reason } => {
                if recovery::is_present(transport, session, generation) {
                    lifecycle.connection_lost = Some(reason);
                }
                Ok(())
            }
            Answer::Host { generation, room } => {
                recovery::hear_host(session, transport, &inbox, generation, room);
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
    let name = PlayerName::new(session.player_name.trim()).map_err(|error| error.to_string())?;
    connect(
        transport,
        inbox,
        TransportConfig::host(&room, name, config.ice_servers),
    )?;
    session.is_host = true;
    session.phase = OnlinePhase::Lobby;
    session.player = Some(HOST_PLAYER);
    session.host_room = Some(HostRoom::new(session.session_key.clone()));
    session.lobby = Some(Lobby::new(session.player_name.trim().to_string()));
    session.room = Some(room.room);
    session.say(t(
        "把房间码告诉朋友",
        "Share the room code with your friends",
    ));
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
    let name = PlayerName::new(session.player_name.trim()).map_err(|error| error.to_string())?;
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
