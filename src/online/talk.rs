//! What the players of a room say to each other over the reliable channel.

use super::*;

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub(super) enum Talk {
    /// A guest knocks.
    Hello {
        protocol: u16,
        key: String,
        name: String,
    },
    Rejected(lobby::Rejection),
    Welcome {
        player: u64,
        lobby: Lobby,
        running: Option<OnlineMatch>,
    },
    LobbyCommand(LobbyCommand),
    Lobby(Lobby),
    Start(OnlineMatch),
    /// A guest sees the battlefield.
    Loaded,
    PlayerCommand(PlayerCommand<StableId>),
    /// A guest wants to go back to the room after the match.
    MayWeGoBack,
    BackToLobby(Lobby),
    /// A guest leaves for good.
    Goodbye,
    /// The host has closed the room.
    Closed,
}

fn packed(talk: &Talk) -> Vec<u8> {
    postcard::to_allocvec(talk).expect("whatever is said can be written")
}

pub(super) fn send(socket: &mut WebRtcTransport, peer: PeerId, talk: &Talk) -> Result<(), String> {
    socket.send_reliable(peer, packed(talk)).map_err(error_text)
}

pub(super) fn send_to_all(socket: &mut WebRtcTransport, talk: &Talk) -> Result<(), String> {
    socket.broadcast_reliable(&packed(talk)).map_err(error_text)
}

pub(super) fn show_lobby_to_all(session: &OnlineSession, socket: &mut WebRtcTransport) {
    if let Some(lobby) = session.lobby.clone() {
        // Whoever cannot be reached gets it with the next change or when they come back.
        let _ = send_to_all(socket, &Talk::Lobby(lobby));
    }
}

fn hello(session: &OnlineSession) -> Talk {
    Talk::Hello {
        protocol: ONLINE_PROTOCOL,
        key: session.session_key.clone(),
        name: session.name(),
    }
}

pub(super) fn poll_transport(
    time: Res<Time<Real>>,
    mut session: ResMut<OnlineSession>,
    mut transport: ResMut<OnlineTransport>,
    mut replica: ResMut<world::Replica>,
    mut inbox: ResMut<orders::CommandInbox>,
    mut lifecycle: ResMut<OnlineLifecycle>,
    mut setup: ResMut<MatchSetupSettings>,
    mut next_state: ResMut<NextState<AppScreen>>,
) {
    let session = &mut *session;
    session.silence += waited(&time);
    let recovering = transport.recovering;
    let is_rebuilt = recovering && !transport.needs_rebuild;
    let Some(socket) = transport.socket.as_mut() else {
        return;
    };
    knock_again(session, socket, recovering, time.delta_secs());
    let events = match socket.poll() {
        Ok(events) => events,
        Err(error) => {
            lifecycle.lose_connection(&error.to_string());
            return;
        }
    };
    let mut is_welcome = false;
    for event in events {
        match event {
            TransportEvent::PeerConnected(peer) => {
                if session.is_new_host(peer)
                    && let Err(error) = send(socket, peer, &hello(session))
                {
                    session.say(error);
                }
            }
            TransportEvent::PeerDisconnected(peer) => {
                note_disconnect(session, socket, &mut lifecycle, peer);
            }
            TransportEvent::ReliableMessage { peer, payload } => {
                let Ok(talk) = postcard::from_bytes::<Talk>(&payload) else {
                    continue;
                };
                if session.is_host {
                    hear_guest(session, socket, peer, talk, &mut inbox, &mut lifecycle);
                } else {
                    let welcomed = matches!(talk, Talk::Welcome { .. });
                    hear_host(
                        session,
                        peer,
                        talk,
                        &mut lifecycle,
                        &mut setup,
                        &mut next_state,
                    );
                    is_welcome |= welcomed && session.host_peer == Some(peer);
                }
            }
            TransportEvent::SnapshotMessage { peer, payload } => {
                let is_playing = !session.is_host && session.phase == OnlinePhase::InMatch;
                if is_playing && session.host_peer == Some(peer) {
                    session.silence = 0.0;
                    replica.receive(&payload);
                }
            }
        }
    }
    // A guest is back when its host lets it in, the host when the service knows it again.
    if session.is_host && is_rebuilt && socket.local_id().is_some() {
        transport.recovering = false;
        session.say("");
    } else if is_welcome && session.player.is_some() {
        transport.recovering = false;
    }
}

/// A guest says hello once a second until the host answers.
fn knock_again(
    session: &mut OnlineSession,
    socket: &mut WebRtcTransport,
    recovering: bool,
    seconds: f32,
) {
    let is_waiting = session.phase == OnlinePhase::Connecting || recovering;
    let Some(host) = session.host_peer.filter(|_| !session.is_host && is_waiting) else {
        return;
    };
    session.since_hello += seconds;
    if session.since_hello >= 1.0 {
        session.since_hello = 0.0;
        if let Err(error) = send(socket, host, &hello(session)) {
            session.say(error);
        }
    }
}

fn note_disconnect(
    session: &mut OnlineSession,
    socket: &mut WebRtcTransport,
    lifecycle: &mut OnlineLifecycle,
    peer: PeerId,
) {
    if session.is_host {
        let is_running = session.phase == OnlinePhase::InMatch;
        let room = session.host_room.as_mut().zip(session.lobby.as_mut());
        let player = room.and_then(|(room, lobby)| room.disconnect(lobby, peer, is_running));
        match player {
            Some(player) if is_running => lifecycle.note_disconnect(player),
            Some(_) => show_lobby_to_all(session, socket),
            None => {}
        }
    } else if session.host_peer == Some(peer) {
        lifecycle.lose_connection("the host is gone");
    }
}

/// The host hears a guest.
fn hear_guest(
    session: &mut OnlineSession,
    socket: &mut WebRtcTransport,
    peer: PeerId,
    talk: Talk,
    inbox: &mut orders::CommandInbox,
    lifecycle: &mut OnlineLifecycle,
) {
    let player = session
        .host_room
        .as_ref()
        .and_then(|room| room.player_at(peer));
    let is_running = session.phase == OnlinePhase::InMatch;
    match (talk, player) {
        (
            Talk::Hello {
                protocol,
                key,
                name,
            },
            _,
        ) => {
            let answer = match admit(session, lifecycle, peer, protocol, key, name) {
                Ok(player) => Talk::Welcome {
                    player,
                    lobby: session.lobby.clone().expect("the host has a lobby"),
                    running: session.running.clone(),
                },
                Err(rejection) => Talk::Rejected(rejection),
            };
            let is_new = matches!(answer, Talk::Welcome { .. });
            if send(socket, peer, &answer).is_ok() && is_new {
                show_lobby_to_all(session, socket);
            }
        }
        (Talk::LobbyCommand(command), Some(player)) if !is_running => {
            if session
                .lobby
                .as_mut()
                .is_some_and(|lobby| lobby.apply(player, command))
            {
                show_lobby_to_all(session, socket);
            }
        }
        (Talk::PlayerCommand(command), Some(player)) if is_running => {
            inbox.accept(player, command);
        }
        (Talk::Loaded, Some(player)) if is_running => lifecycle.note_loaded(player),
        (Talk::MayWeGoBack, Some(_)) if is_running => lifecycle.guest_wants_back = true,
        (Talk::Goodbye, Some(player)) => {
            note_disconnect(session, socket, lifecycle, peer);
            lifecycle.note_goodbye(player);
        }
        _ => {}
    }
}

fn admit(
    session: &mut OnlineSession,
    lifecycle: &mut OnlineLifecycle,
    peer: PeerId,
    protocol: u16,
    key: String,
    name: String,
) -> Result<u64, lobby::Rejection> {
    if protocol != ONLINE_PROTOCOL {
        return Err(lobby::Rejection::OtherVersion);
    }
    let name = PlayerName::new(name).map_err(|_| lobby::Rejection::OtherVersion)?;
    let is_running = session.phase == OnlinePhase::InMatch;
    let room = session.host_room.as_mut().zip(session.lobby.as_mut());
    let (room, lobby) = room.ok_or(lobby::Rejection::Full)?;
    if room
        .player_with_key(&key)
        .is_some_and(|player| lifecycle.gave_up.contains(&player))
    {
        return Err(lobby::Rejection::GaveUp);
    }
    let player = room.admit(lobby, peer, key, name.to_string(), is_running)?;
    lifecycle.note_return(player);
    Ok(player)
}

/// A guest hears the host.
pub(super) fn hear_host(
    session: &mut OnlineSession,
    peer: PeerId,
    talk: Talk,
    lifecycle: &mut OnlineLifecycle,
    setup: &mut MatchSetupSettings,
    next_state: &mut NextState<AppScreen>,
) {
    if session.host_peer != Some(peer) {
        return;
    }
    match talk {
        Talk::Welcome {
            player,
            lobby,
            running,
        } => {
            welcome(session, player, lobby, running, setup, next_state);
        }
        Talk::Lobby(lobby) => session.lobby = Some(lobby),
        Talk::Start(running) => begin(session, running, setup, next_state),
        Talk::BackToLobby(lobby) => {
            lifecycle::go_back_to_lobby(session, lifecycle, lobby, next_state);
        }
        Talk::Closed => lifecycle.put_out(t("房主关闭了房间。", "The host has closed the room.")),
        Talk::Rejected(rejection) => lifecycle.put_out(rejection.text()),
        _ => {}
    }
}

fn welcome(
    session: &mut OnlineSession,
    player: u64,
    lobby: Lobby,
    running: Option<OnlineMatch>,
    setup: &mut MatchSetupSettings,
    next_state: &mut NextState<AppScreen>,
) {
    let is_back = session.phase == OnlinePhase::InMatch && session.running.is_some();
    let is_same_player = session.player.is_none_or(|before| before == player);
    if !is_same_player || (is_back && running.is_some() && session.running != running) {
        session.say(t(
            "无法回到原来的对局。",
            "There is no way back into the match.",
        ));
        return;
    }
    session.player = Some(player);
    session.lobby = Some(lobby);
    match running {
        // The match goes on where it is.
        Some(_) if is_back => session.say(""),
        Some(running) => begin(session, running, setup, next_state),
        None => {
            session.running = None;
            session.phase = OnlinePhase::Lobby;
            session.say("");
            // Whoever left the page would leave the room as well.
            next_state.set_if_neq(AppScreen::OnlineLobby);
        }
    }
}

/// Goes into the match, on every machine.
fn begin(
    session: &mut OnlineSession,
    running: OnlineMatch,
    setup: &mut MatchSetupSettings,
    next_state: &mut NextState<AppScreen>,
) {
    let settings = session
        .player
        .and_then(|player| running.settings_for(player));
    let Some(settings) = settings else {
        session.say(t("对局无法开始。", "The match can't start."));
        return;
    };
    *setup = settings;
    session.running = Some(running);
    session.phase = OnlinePhase::InMatch;
    session.say("");
    next_state.set(AppScreen::InMatch);
}

pub(super) fn submit_lobby_command(
    session: &mut OnlineSession,
    transport: &mut OnlineTransport,
    command: LobbyCommand,
) {
    let Some(socket) = transport.socket.as_mut() else {
        return;
    };
    if session.is_host {
        if session
            .lobby
            .as_mut()
            .is_some_and(|lobby| lobby.apply(HOST_PLAYER, command))
        {
            show_lobby_to_all(session, socket);
        }
    } else if let Some(host) = session.host_peer
        && let Err(error) = send(socket, host, &Talk::LobbyCommand(command))
    {
        session.say(error);
    }
}

pub(super) fn start_match(
    session: &mut OnlineSession,
    transport: &mut OnlineTransport,
    setup: &mut MatchSetupSettings,
    next_state: &mut NextState<AppScreen>,
) {
    let lobby = session.lobby.as_ref().filter(|_| session.is_host);
    let (Some(lobby), Some(socket)) = (lobby, transport.socket.as_mut()) else {
        return;
    };
    if lobby.obstacle().is_some() {
        return;
    }
    let running = OnlineMatch::of(lobby);
    match send_to_all(socket, &Talk::Start(running.clone())) {
        Ok(()) => begin(session, running, setup, next_state),
        Err(error) => session.say(error),
    }
}

impl OnlineSession {
    /// Whether to say hello to a new connection. Other guests connect too, but once the host has
    /// answered, nobody else can take its place.
    pub(super) fn is_new_host(&mut self, peer: PeerId) -> bool {
        if self.is_host || (self.player.is_some() && self.host_peer != Some(peer)) {
            return false;
        }
        self.host_peer = Some(peer);
        self.since_hello = 0.0;
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn peer(id: u64) -> PeerId {
        PeerId(format!("00000000-0000-0000-0000-{id:012}").parse().unwrap())
    }

    /// A guest and everything that changes when it hears something.
    #[derive(Default)]
    struct Guest {
        session: OnlineSession,
        lifecycle: OnlineLifecycle,
        setup: MatchSetupSettings,
        next: NextState<AppScreen>,
    }

    impl Guest {
        fn hears(&mut self, from: PeerId, talk: Talk) {
            let sent = postcard::to_allocvec(&talk).unwrap();
            hear_host(
                &mut self.session,
                from,
                postcard::from_bytes(&sent).unwrap(),
                &mut self.lifecycle,
                &mut self.setup,
                &mut self.next,
            );
        }
    }

    /// A lobby where player 2 sits on the second seat.
    fn lobby() -> Lobby {
        let mut lobby = Lobby::new("Host".into());
        lobby.seats[1].occupant = Occupant::Human {
            player: 2,
            name: "Guest".into(),
            ready: true,
        };
        lobby
    }

    fn welcome_to(running: Option<OnlineMatch>) -> Talk {
        Talk::Welcome {
            player: 2,
            lobby: lobby(),
            running,
        }
    }

    #[test]
    fn a_guest_who_is_let_in_stays_in() {
        let mut app = build_game_app(GameAppMode::Headless);
        let mut next = app.world_mut().resource_mut::<NextState<AppScreen>>();
        next.set(AppScreen::OnlineLobby);
        app.update();
        let mut guest = Guest::default();
        guest.session.is_new_host(peer(1));
        guest.hears(peer(1), welcome_to(None));
        app.insert_resource(guest.session);
        app.insert_resource(guest.next);
        app.update();
        let session = app.world().resource::<OnlineSession>();
        assert_eq!(session.phase, OnlinePhase::Lobby);
    }

    #[test]
    fn a_guest_stays_with_its_host_when_other_guests_connect() {
        let mut guest = Guest::default();
        assert!(guest.session.is_new_host(peer(1)));
        guest.hears(peer(1), welcome_to(None));
        assert_eq!(guest.session.phase, OnlinePhase::Lobby);
        for other in 3..=8 {
            assert!(!guest.session.is_new_host(peer(other)));
            guest.hears(peer(other), Talk::Start(OnlineMatch::of(&lobby())));
            assert_eq!(guest.session.host_peer, Some(peer(1)));
            assert_eq!(
                guest.session.phase,
                OnlinePhase::Lobby,
                "only the host may start"
            );
        }
        assert!(guest.session.is_new_host(peer(1)), "the host may come back");
    }

    #[test]
    fn a_guest_knocks_at_every_door_until_somebody_answers_but_a_host_never_does() {
        let mut session = OnlineSession::default();
        assert!(session.is_new_host(peer(1)) && session.is_new_host(peer(2)));
        assert_eq!(session.host_peer, Some(peer(2)));
        session.is_host = true;
        assert!(!session.is_new_host(peer(1)));
    }

    #[test]
    fn whoever_is_not_let_in_hears_why() {
        for (talk, reason) in [
            (Talk::Rejected(lobby::Rejection::Full), "full"),
            (Talk::Closed, "closed"),
        ] {
            let mut guest = Guest::default();
            guest.session.is_new_host(peer(1));
            guest.hears(peer(2), talk.clone());
            assert_eq!(
                guest.lifecycle.reason_to_go(),
                None,
                "that was not the host"
            );
            guest.hears(peer(1), talk);
            let told = guest.lifecycle.reason_to_go().unwrap_or_default();
            assert!(told.contains(reason), "{told}");
        }
    }

    #[test]
    fn the_match_begins_with_the_eyes_of_the_guest() {
        let mut guest = Guest::default();
        guest.session.is_new_host(peer(1));
        guest.hears(peer(1), welcome_to(None));
        guest.hears(peer(1), Talk::Start(OnlineMatch::of(&lobby())));
        assert_eq!(guest.session.phase, OnlinePhase::InMatch);
        assert_eq!(guest.setup.visible_player.team, Team::Player(1));
    }

    #[test]
    fn coming_back_goes_on_with_the_same_match_and_with_no_other() {
        let running = OnlineMatch::of(&lobby());
        let mut guest = Guest::default();
        guest.session.is_new_host(peer(1));
        guest.hears(peer(1), welcome_to(Some(running.clone())));
        guest.next = NextState::Unchanged;
        guest.hears(peer(1), welcome_to(Some(running.clone())));
        assert!(
            matches!(guest.next, NextState::Unchanged),
            "it must not start again"
        );
        let mut other = lobby();
        other.starting_resources = 0;
        guest.hears(peer(1), welcome_to(Some(OnlineMatch::of(&other))));
        assert_eq!(guest.session.running, Some(running));
        guest.hears(
            peer(1),
            Talk::Welcome {
                player: 3,
                lobby: lobby(),
                running: None,
            },
        );
        assert_eq!(
            (guest.session.player, guest.session.phase),
            (Some(2), OnlinePhase::InMatch)
        );
    }
}
