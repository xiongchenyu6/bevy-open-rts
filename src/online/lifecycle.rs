//! Lost connections, players who do not come back, and the way out of a match.

use super::*;

/// A player who is away longer than this is out of the match.
const PATIENCE_SECONDS: f32 = 30.0;
/// The host holds the clock until everybody sees the battlefield, but not longer than this.
const LOADING_SECONDS: f32 = 30.0;

#[derive(Resource, Default)]
pub(crate) struct OnlineLifecycle {
    /// The player wants to go back to the room.
    pub(crate) back_to_lobby: bool,
    /// The player wants out.
    pub(crate) leave: bool,
    pub(super) guest_wants_back: bool,
    pub(super) closed_by_host: bool,
    /// Why the connection was lost.
    pub(super) connection_lost: Option<String>,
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
    mut commands: Commands,
    time: Res<Time<Real>>,
    mut session: ResMut<OnlineSession>,
    mut transport: ResMut<OnlineTransport>,
    mut lifecycle: ResMut<OnlineLifecycle>,
    match_state: Res<MatchState>,
    mut build_queue: ResMut<BuildQueue>,
    mut next_state: ResMut<NextState<AppScreen>>,
    owned: Query<(Entity, &Team), With<MatchScopedEntity>>,
) {
    let (session, transport) = (&mut *session, &mut *transport);
    if lifecycle.closed_by_host {
        disconnect(session, transport);
        session.say(t("房主已关闭房间", "The host has closed the room"));
        *lifecycle = default();
        next_state.set(AppScreen::OnlineLobby);
        return;
    }
    if let Some(reason) = lifecycle.connection_lost.take() {
        lose_everybody(session, transport, &mut lifecycle);
        recovery::request_recovery(transport);
        let text = t("正在恢复连接", "Restoring the connection");
        session.say(format!("{text}: {reason}"));
    }
    if std::mem::take(&mut lifecycle.leave) {
        if session.is_host
            && let Some(socket) = transport.socket.as_mut()
        {
            let _ = talk::send_to_all(socket, &Talk::Closed);
        }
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
    let is_over = !match_state.is_running();
    if session.is_host {
        for player in lifecycle.give_up_on(time.delta_secs()) {
            let team = session
                .running
                .as_ref()
                .and_then(|running| running.team_of(player));
            if let Some(team) = team {
                build_queue.0.retain(|job| job.team != team);
                for (entity, _) in owned.iter().filter(|(_, owner)| **owner == team) {
                    commands.entity(entity).try_despawn();
                }
            }
        }
        if wants_back || (guest_wants_back && is_over) {
            host_goes_back(session, transport, &mut lifecycle, &mut next_state);
        }
    } else if wants_back && !is_over {
        session.say(t(
            "对局进行中，只有房主可以结束",
            "Only the host can end a running match",
        ));
    } else if wants_back {
        let host = transport.socket.as_mut().zip(session.host_peer);
        let asked = host.map(|(socket, host)| talk::send(socket, host, &Talk::MayWeGoBack));
        session.say(match asked {
            Some(Ok(())) => t("等待房主…", "Waiting for the host…").to_string(),
            Some(Err(error)) => error,
            None => t("房主不在线", "The host is not there").to_string(),
        });
    }
}

/// Nobody starts to dig before the others see the battlefield.
pub(super) fn wait_for_each_other(
    time: Res<Time<Real>>,
    session: Res<OnlineSession>,
    mut transport: ResMut<OnlineTransport>,
    mut lifecycle: ResMut<OnlineLifecycle>,
    mut flow: ResMut<MatchFlow>,
) {
    if session.phase != OnlinePhase::InMatch {
        return;
    }
    let waits = session.is_host && lifecycle.waits(time.delta_secs());
    if flow.is_waiting != waits {
        flow.is_waiting = waits;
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
            if let Some(player) = room.disconnect(lobby, peer).filter(|_| is_running) {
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
    next_state.set(AppScreen::OnlineLobby);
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
    fn the_host_waits_for_guests_who_load_but_not_for_ever() {
        let mut lobby = Lobby::new("Host".into());
        for (seat, player) in [(1, 2), (2, 3)] {
            lobby.seats[seat].occupant = Occupant::Human {
                player,
                name: "Guest".into(),
                ready: true,
                connected: true,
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
