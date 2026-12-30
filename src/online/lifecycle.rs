//! Lost connections, players who do not come back, and the way out of a match.

use super::*;

/// A player who is away longer than this is out of the match.
const PATIENCE_SECONDS: f32 = 30.0;
/// Nobody waits longer than this for others who are still loading.
const LOADING_SECONDS: f32 = 30.0;
/// A guest who has seen nothing new from the host for so long is told why.
const SILENCE_SECONDS: f32 = 4.0;
/// A door that nobody opens for so long stays shut.
const KNOCKING_SECONDS: f32 = 20.0;

#[derive(Resource, Default)]
pub(crate) struct OnlineLifecycle {
    /// The player wants to go back to the room.
    pub(crate) back_to_lobby: bool,
    /// The player wants out.
    pub(crate) leave: bool,
    pub(super) guest_wants_back: bool,
    /// Why the player cannot stay, in words for the player.
    reason_to_go: Option<String>,
    is_connection_lost: bool,
    /// How long the player has been at the door of a room.
    knocking: f32,
    /// Who is away and how long the others still wait.
    away: HashMap<u64, f32>,
    pub(super) gave_up: HashSet<u64>,
    /// Guests who do not see the battlefield yet, and how long the host has waited for them.
    loading: HashSet<u64>,
    waited: f32,
    /// This guest has told the host that it sees the battlefield.
    has_told: bool,
}

impl OnlineLifecycle {
    pub(super) fn of_match(lobby: Option<&Lobby>) -> Self {
        Self {
            loading: lobby.into_iter().flat_map(Lobby::guests).collect(),
            ..default()
        }
    }

    /// Out of the room or of the match, back to the list of the rooms.
    pub(super) fn put_out(&mut self, reason: impl Into<String>) {
        self.reason_to_go = Some(reason.into());
    }

    #[cfg(test)]
    pub(super) fn reason_to_go(&self) -> Option<&str> {
        self.reason_to_go.as_deref()
    }

    /// `reason` is for the log.
    pub(super) fn lose_connection(&mut self, reason: &str) {
        warn!("Online play: the connection is lost: {reason}");
        self.is_connection_lost = true;
    }

    pub(super) fn note_loaded(&mut self, player: u64) {
        self.loading.remove(&player);
    }

    /// Whether the host still waits for somebody who is loading.
    fn waits(&mut self, seconds: f32) -> bool {
        self.waited += seconds;
        self.waited < LOADING_SECONDS && self.loading.iter().any(|p| !self.away.contains_key(p))
    }

    pub(super) fn note_disconnect(&mut self, player: u64) {
        if !self.gave_up.contains(&player) {
            self.away.insert(player, PATIENCE_SECONDS);
        }
    }

    pub(super) fn note_return(&mut self, player: u64) {
        self.away.remove(&player);
    }

    /// Nobody waits for a player who has left on purpose.
    pub(super) fn note_goodbye(&mut self, player: u64) {
        if let Some(left) = self.away.get_mut(&player) {
            *left = 0.0;
        }
    }

    /// Who has been away too long.
    fn give_up_on(&mut self, seconds: f32) -> Vec<u64> {
        for left in self.away.values_mut() {
            *left -= seconds;
        }
        let gone = self.away.iter().filter(|(_, left)| **left <= 0.0);
        let gone = gone.map(|(player, _)| *player).collect::<Vec<_>>();
        for player in &gone {
            self.away.remove(player);
            self.gave_up.insert(*player);
        }
        gone
    }
}

pub(super) fn process_lifecycle(
    time: Res<Time<Real>>,
    mut session: ResMut<OnlineSession>,
    mut transport: ResMut<OnlineTransport>,
    mut lifecycle: ResMut<OnlineLifecycle>,
    mut match_state: ResMut<MatchState>,
    mut next_state: ResMut<NextState<AppScreen>>,
) {
    let (session, transport) = (&mut *session, &mut *transport);
    if session.phase == OnlinePhase::Connecting {
        lifecycle.knocking += waited(&time);
        if lifecycle.knocking > KNOCKING_SECONDS {
            let knows_room = session.room.is_some();
            lifecycle.put_out(if knows_room {
                t(
                    "房主没有回应，请稍后再试。",
                    "The host does not answer. Try again in a moment.",
                )
            } else {
                no_service()
            });
        }
    } else {
        lifecycle.knocking = 0.0;
    }
    let is_over = session.phase == OnlinePhase::InMatch && !match_state.is_running();
    if let Some(reason) = lifecycle.reason_to_go.take() {
        if is_over {
            // There is no room any more, but the results can still be read.
            hang_up(session, transport);
            session.room = None;
        } else {
            disconnect(session, transport);
            NextState::set_if_neq(&mut next_state, AppScreen::OnlineLobby);
        }
        session.say(reason);
        *lifecycle = default();
        return;
    }
    if std::mem::take(&mut lifecycle.is_connection_lost) {
        lose_everybody(session, transport, &mut lifecycle);
        recovery::request_recovery(transport);
        session.say(t(
            "连接中断，正在重新连接…",
            "The connection is lost. Reconnecting…",
        ));
    }
    if std::mem::take(&mut lifecycle.leave) {
        disconnect(session, transport);
        *lifecycle = default();
        next_state.set(AppScreen::MainMenu);
        return;
    }
    let wants_back = std::mem::take(&mut lifecycle.back_to_lobby);
    let guest_wants_back = std::mem::take(&mut lifecycle.guest_wants_back);
    if session.phase != OnlinePhase::InMatch {
        return;
    }
    if session.is_host {
        for player in lifecycle.give_up_on(waited(&time)) {
            let team = session
                .running
                .as_ref()
                .and_then(|running| running.team_of(player));
            if let Some(team) = team {
                match_state.go_out(team, Fate::Left);
            }
        }
        if wants_back || (guest_wants_back && is_over) {
            host_goes_back(session, transport, &mut lifecycle, &mut next_state);
        }
    } else if wants_back && is_over {
        let host = transport.socket.as_mut().zip(session.host_peer);
        let asked = host.map(|(socket, host)| talk::send(socket, host, &Talk::MayWeGoBack));
        session.say(match asked {
            Some(Ok(())) => t("等待房主…", "Waiting for the host…").to_string(),
            Some(Err(problem)) => problem,
            None => host_has_left().to_string(),
        });
    }
}

/// What everybody in a match has to know about the connections: what is wrong, and what one waits
/// for.
pub(crate) fn trouble(
    session: &OnlineSession,
    lifecycle: &OnlineLifecycle,
) -> Option<(String, String)> {
    if session.phase != OnlinePhase::InMatch {
        return None;
    }
    if !session.status.is_empty() {
        return Some((session.status.clone(), String::new()));
    }
    if !session.is_host && session.silence > SILENCE_SECONDS {
        // The connection stands, but the machine of the host sleeps or has too much to do.
        let host = session.lobby.as_ref()?.name_of(HOST_PLAYER)?;
        let title = format!("{host}{}", t(" 没有响应", " does not answer"));
        let text = t(
            "对方恢复后战斗继续。",
            "The battle goes on as soon as they do.",
        );
        return Some((title, text.into()));
    }
    let away = lifecycle.away.iter();
    let (player, left) = away.min_by(|a, b| a.1.total_cmp(b.1))?;
    let name = session.lobby.as_ref()?.name_of(*player)?;
    let seconds = left.max(0.0).ceil() as u32;
    let title = format!("{name}{}", t(" 掉线了", " has lost the connection"));
    let text = match current_language() {
        Language::Zh => format!("还等 {seconds} 秒"),
        Language::En => format!("{seconds} seconds left to come back"),
    };
    Some((title, text))
}

/// Nobody starts to dig before the others see the battlefield, and a guest sees nothing before the
/// host shows something.
pub(super) fn wait_for_each_other(
    time: Res<Time<Real>>,
    session: Res<OnlineSession>,
    replica: Res<world::Replica>,
    mut transport: ResMut<OnlineTransport>,
    mut lifecycle: ResMut<OnlineLifecycle>,
    mut flow: ResMut<MatchFlow>,
) {
    let waits = match (session.phase, session.is_host) {
        (OnlinePhase::InMatch, true) => lifecycle.waits(time.delta_secs()),
        (OnlinePhase::InMatch, false) => {
            !replica.has_picture() && session.silence < LOADING_SECONDS
        }
        _ => false,
    };
    if flow.is_waiting != waits {
        flow.is_waiting = waits;
    }
    if session.phase != OnlinePhase::InMatch {
        return;
    }
    if !session.is_host
        && !flow.is_covered
        && !lifecycle.has_told
        && let Some((socket, host)) = transport.socket.as_mut().zip(session.host_peer)
    {
        lifecycle.has_told = talk::send(socket, host, &Talk::Loaded).is_ok();
    }
}

/// The host has lost its own connection, and with it all the guests.
fn lose_everybody(
    session: &mut OnlineSession,
    transport: &OnlineTransport,
    lifecycle: &mut OnlineLifecycle,
) {
    if transport.recovering || transport.config.is_none() {
        return;
    }
    let is_running = session.phase == OnlinePhase::InMatch;
    if let Some((room, lobby)) = session.host_room.as_mut().zip(session.lobby.as_mut()) {
        for peer in room.peers() {
            let player = room.disconnect(lobby, peer, is_running);
            if let Some(player) = player.filter(|_| is_running) {
                lifecycle.note_disconnect(player);
            }
        }
    }
}

fn host_goes_back(
    session: &mut OnlineSession,
    transport: &mut OnlineTransport,
    lifecycle: &mut OnlineLifecycle,
    next_state: &mut NextState<AppScreen>,
) {
    let Some((room, lobby)) = session.host_room.as_mut().zip(session.lobby.as_mut()) else {
        return;
    };
    room.tidy(lobby, &lifecycle.gave_up);
    let lobby = lobby.clone();
    if let Some(socket) = transport.socket.as_mut()
        && let Err(error) = talk::send_to_all(socket, &Talk::BackToLobby(lobby.clone()))
    {
        session.say(error);
    }
    go_back_to_lobby(session, lifecycle, lobby, next_state);
}

pub(super) fn go_back_to_lobby(
    session: &mut OnlineSession,
    lifecycle: &mut OnlineLifecycle,
    lobby: Lobby,
    next_state: &mut NextState<AppScreen>,
) {
    session.lobby = Some(lobby);
    session.running = None;
    session.phase = OnlinePhase::Lobby;
    session.say("");
    *lifecycle = default();
    next_state.set_if_neq(AppScreen::OnlineLobby);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_player_who_is_away_too_long_gives_up_once() {
        let mut lifecycle = OnlineLifecycle::default();
        lifecycle.note_disconnect(2);
        lifecycle.note_disconnect(3);
        assert!(lifecycle.give_up_on(PATIENCE_SECONDS * 0.9).is_empty());
        lifecycle.note_return(3);
        assert_eq!(lifecycle.give_up_on(PATIENCE_SECONDS * 0.2), [2]);
        lifecycle.note_disconnect(2);
        assert!(lifecycle.give_up_on(PATIENCE_SECONDS * 2.0).is_empty());
    }

    #[test]
    fn nobody_waits_for_a_player_who_has_said_goodbye() {
        let mut lifecycle = OnlineLifecycle::default();
        lifecycle.note_disconnect(2);
        lifecycle.note_disconnect(3);
        lifecycle.note_goodbye(3);
        assert_eq!(lifecycle.give_up_on(0.01), [3]);
    }

    #[test]
    fn a_door_that_nobody_opens_stays_shut_and_says_so() {
        let mut app = build_game_app(GameAppMode::Headless);
        let world = app.world_mut();
        world.resource_mut::<OnlineSession>().phase = OnlinePhase::Connecting;
        world.resource_mut::<OnlineLifecycle>().knocking = KNOCKING_SECONDS;
        world
            .resource_mut::<Time<Real>>()
            .advance_by(std::time::Duration::from_secs_f32(0.1));
        world.run_system_cached(process_lifecycle).unwrap();
        let session = world.resource::<OnlineSession>();
        assert_eq!(session.phase, OnlinePhase::Home);
        assert_eq!(session.status, no_service());
    }

    #[test]
    fn the_host_sees_who_is_away_and_how_long_one_waits() {
        let mut lobby = Lobby::new("Host".into());
        lobby.seats[1].occupant = Occupant::Human {
            player: 2,
            name: "Bea".into(),
            ready: true,
        };
        let mut session = OnlineSession {
            lobby: Some(lobby),
            phase: OnlinePhase::InMatch,
            is_host: true,
            ..default()
        };
        let mut lifecycle = OnlineLifecycle::default();
        assert_eq!(trouble(&session, &lifecycle), None);
        lifecycle.note_disconnect(2);
        lifecycle.give_up_on(10.0);
        let (title, text) = trouble(&session, &lifecycle).unwrap();
        assert!(title.starts_with("Bea ") && text.starts_with("20 "));
        lifecycle.note_return(2);
        assert_eq!(trouble(&session, &lifecycle), None);
        session.say("Reconnecting");
        assert_eq!(trouble(&session, &lifecycle).unwrap().0, "Reconnecting");
    }

    /// A guest in a match, without a connection.
    fn guest() -> App {
        let mut app = build_game_app(GameAppMode::Headless);
        let mut session = app.world_mut().resource_mut::<OnlineSession>();
        session.sit_in(Lobby::new("Keen".into()), 2);
        session.phase = OnlinePhase::InMatch;
        app
    }

    #[test]
    fn a_guest_is_told_when_the_host_shows_nothing_new() {
        let mut app = guest();
        let mut session = app.world_mut().resource_mut::<OnlineSession>();
        let lifecycle = OnlineLifecycle::default();
        session.silence = SILENCE_SECONDS;
        assert_eq!(trouble(&session, &lifecycle), None);
        session.silence += 1.0;
        let (title, _) = trouble(&session, &lifecycle).unwrap();
        assert!(title.starts_with("Keen "), "{title}");
        session.is_host = true;
        assert_eq!(trouble(&session, &lifecycle), None);
    }

    #[test]
    fn a_guest_waits_for_the_first_picture_but_not_for_ever() {
        let mut app = guest();
        let world = app.world_mut();
        let waits = |world: &mut World, silence: f32| {
            world.resource_mut::<OnlineSession>().silence = silence;
            world.run_system_cached(wait_for_each_other).unwrap();
            world.resource::<MatchFlow>().is_waiting
        };
        assert!(waits(world, 1.0));
        assert!(!waits(world, LOADING_SECONDS));
        assert!(waits(world, 1.0));
        world.resource_mut::<OnlineSession>().phase = OnlinePhase::Home;
        assert!(!waits(world, 1.0), "nobody else is there");
        world.resource_mut::<OnlineSession>().phase = OnlinePhase::InMatch;
        world.resource_mut::<world::Replica>().show_something();
        assert!(!waits(world, 1.0));
    }

    #[test]
    fn who_reads_the_results_is_not_put_out_when_the_host_leaves() {
        let mut app = build_game_app(GameAppMode::Headless);
        let world = app.world_mut();
        let mut session = world.resource_mut::<OnlineSession>();
        session.sit_in(Lobby::new("Host".into()), 2);
        session.phase = OnlinePhase::InMatch;
        assert!(session.room_code().is_some());
        let mut battle = world.resource_mut::<MatchState>();
        battle.finish_if_not_set(MatchPhase::HumanVictory, "over");
        world.resource_mut::<OnlineLifecycle>().put_out("gone");
        world.run_system_cached(process_lifecycle).unwrap();
        let session = world.resource::<OnlineSession>();
        assert_eq!(session.phase, OnlinePhase::InMatch);
        assert_eq!(session.status, "gone");
        assert_eq!(session.room_code(), None, "nobody can go back to it");
        let next = world.resource::<NextState<AppScreen>>();
        assert!(matches!(next, NextState::Unchanged));
    }

    #[test]
    fn the_host_waits_for_guests_who_load_but_not_for_ever() {
        let mut lobby = Lobby::new("Host".into());
        for (seat, player) in [(1, 2), (2, 3)] {
            lobby.seats[seat].occupant = Occupant::Human {
                player,
                name: "Guest".into(),
                ready: true,
            };
        }
        let mut lifecycle = OnlineLifecycle::of_match(Some(&lobby));
        assert!(lifecycle.waits(1.0));
        lifecycle.note_loaded(2);
        assert!(lifecycle.waits(1.0), "player 3 is still loading");
        lifecycle.note_disconnect(3);
        assert!(!lifecycle.waits(1.0), "nobody is there who could load");
        lifecycle.note_return(3);
        assert!(lifecycle.waits(1.0));
        assert!(!lifecycle.waits(LOADING_SECONDS));
        assert!(!OnlineLifecycle::of_match(None).waits(0.0));
    }
}
