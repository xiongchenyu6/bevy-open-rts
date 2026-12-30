//! The room before a match: who sits where, with which faction, on which map.

use super::*;

/// The number of the player whose room it is.
pub(super) const HOST_PLAYER: u64 = 1;

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub(crate) enum Occupant {
    Open,
    Closed,
    Human {
        player: u64,
        name: String,
        ready: bool,
    },
    Ai(AiDifficulty),
}

/// What has to happen before a match can start.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum Obstacle {
    /// Nobody else is there.
    Alone,
    /// The player with this name still makes up their mind.
    NotReady(String),
    OneSide,
}

impl Obstacle {
    pub(crate) fn text(&self) -> String {
        match self {
            Self::Alone => t(
                "还缺一名玩家：把房间码告诉朋友。",
                "A second player is missing: give a friend the room code.",
            )
            .into(),
            Self::NotReady(name) => {
                format!("{name}{}", t("还没有准备好。", " is not ready yet."))
            }
            Self::OneSide => t(
                "所有人都在同一队：请换一个队伍字母。",
                "Everybody is on one team: change a team letter.",
            )
            .into(),
        }
    }
}

impl Occupant {
    pub(crate) fn plays(&self) -> bool {
        matches!(self, Self::Human { .. } | Self::Ai(_))
    }

    fn player(&self) -> Option<u64> {
        match self {
            Self::Human { player, .. } => Some(*player),
            _ => None,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub(crate) struct Seat {
    pub(crate) occupant: Occupant,
    pub(crate) faction: SkirmishFaction,
    pub(crate) alliance: usize,
    /// In [`PLAYER_COLOR_PALETTE`].
    pub(crate) color: usize,
}

impl Seat {
    fn new(index: usize, occupant: Occupant) -> Self {
        Self {
            occupant,
            faction: DEFAULT_LOBBY_FACTIONS[index],
            alliance: index,
            color: index,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub(crate) struct Lobby {
    #[serde(deserialize_with = "known_map")]
    pub(crate) map_id: Id,
    /// In [`STARTING_RESOURCES`].
    pub(crate) starting_resources: usize,
    pub(crate) victory: VictoryCondition,
    /// One for each start of the map.
    pub(crate) seats: Vec<Seat>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub(crate) enum LobbyCommand {
    Ready(bool),
    Faction {
        seat: usize,
        faction: SkirmishFaction,
    },
    Alliance {
        seat: usize,
        alliance: usize,
    },
    Color {
        seat: usize,
        color: usize,
    },
    Map(#[serde(deserialize_with = "known_map")] Id),
    StartingResources(usize),
    Victory(VictoryCondition),
    /// None closes the seat, a difficulty puts a computer on it.
    Computer {
        seat: usize,
        difficulty: Option<AiDifficulty>,
    },
    Open {
        seat: usize,
    },
}

impl Lobby {
    pub(crate) fn new(host_name: String) -> Self {
        let map = &SKIRMISH_MAPS[0];
        let mut seats = (0..map.players)
            .map(|index| Seat::new(index, Occupant::Closed))
            .collect::<Vec<_>>();
        seats[0].occupant = Occupant::Human {
            player: HOST_PLAYER,
            name: host_name,
            ready: true,
        };
        seats[1].occupant = Occupant::Open;
        Self {
            map_id: map.id,
            starting_resources: STANDARD_STARTING_RESOURCES,
            victory: VictoryCondition::default(),
            seats,
        }
    }

    pub(crate) fn map(&self) -> &'static SkirmishMapDef {
        skirmish_map(self.map_id).unwrap_or(&SKIRMISH_MAPS[0])
    }

    pub(crate) fn seat_of(&self, player: u64) -> Option<usize> {
        self.seats
            .iter()
            .position(|seat| seat.occupant.player() == Some(player))
    }

    pub(super) fn name_of(&self, player: u64) -> Option<&str> {
        match &self.seats[self.seat_of(player)?].occupant {
            Occupant::Human { name, .. } => Some(name),
            _ => None,
        }
    }

    /// The people who have come to the host's room.
    pub(super) fn guests(&self) -> impl Iterator<Item = u64> {
        (self.seats.iter())
            .filter_map(|seat| seat.occupant.player())
            .filter(|player| *player != HOST_PLAYER)
    }

    pub(crate) fn humans(&self) -> usize {
        self.seats
            .iter()
            .filter(|seat| seat.occupant.player().is_some())
            .count()
    }

    /// How many people are ready, and how many there are.
    #[cfg(target_arch = "wasm32")]
    pub(crate) fn attendance(&self) -> (usize, usize) {
        let is_ready = |seat: &&Seat| matches!(seat.occupant, Occupant::Human { ready: true, .. });
        (self.seats.iter().filter(is_ready).count(), self.humans())
    }

    /// A match needs at least two people, all of them ready, and two sides.
    pub(crate) fn obstacle(&self) -> Option<Obstacle> {
        let waiting = self.seats.iter().find_map(|seat| match &seat.occupant {
            Occupant::Human {
                name, ready: false, ..
            } => Some(name.clone()),
            _ => None,
        });
        if self.humans() < 2 {
            Some(Obstacle::Alone)
        } else if let Some(name) = waiting {
            Some(Obstacle::NotReady(name))
        } else {
            (!self.has_two_sides()).then_some(Obstacle::OneSide)
        }
    }

    /// Somebody has an enemy.
    pub(crate) fn has_two_sides(&self) -> bool {
        let mut playing = self.seats.iter().filter(|seat| seat.occupant.plays());
        let first = playing.next().map(|seat| seat.alliance);
        playing.any(|seat| Some(seat.alliance) != first)
    }

    /// The next colour that nobody else has.
    pub(crate) fn next_color(&self, seat: usize) -> Option<usize> {
        self.free_color(seat, 1)
    }

    /// The nearest colour that nobody else has, when one goes on by `step`.
    fn free_color(&self, seat: usize, step: usize) -> Option<usize> {
        let colors = PLAYER_COLOR_PALETTE.len();
        let now = self.seats.get(seat)?.color;
        (1..colors)
            .map(|count| (now + count * step) % colors)
            .find(|color| !self.is_color_taken(seat, *color))
    }

    /// What puts the next occupant on a seat. Only an online room has open seats.
    pub(crate) fn next_occupant(&self, seat: usize, is_online: bool) -> LobbyCommand {
        self.occupant_after(seat, is_online, 1)
    }

    /// `steps` further in the row of those who can sit on a seat.
    fn occupant_after(&self, seat: usize, is_online: bool, steps: usize) -> LobbyCommand {
        let computers = AiDifficulty::ALL.map(Occupant::Ai);
        let mut row = vec![Occupant::Closed];
        row.extend(computers);
        row.extend(is_online.then_some(Occupant::Open));
        let now = row
            .iter()
            .position(|occupant| *occupant == self.seats[seat].occupant);
        match &row[(now.unwrap_or(0) + steps) % row.len()] {
            Occupant::Open => LobbyCommand::Open { seat },
            Occupant::Ai(difficulty) => LobbyCommand::Computer {
                seat,
                difficulty: Some(*difficulty),
            },
            _ => LobbyCommand::Computer {
                seat,
                difficulty: None,
            },
        }
    }

    /// The step back from now, where `command` is the step ahead.
    pub(crate) fn reversed(&self, command: LobbyCommand, is_online: bool) -> LobbyCommand {
        match command {
            LobbyCommand::Computer { seat, .. } | LobbyCommand::Open { seat } => {
                let count = AiDifficulty::ALL.len() + 1 + usize::from(is_online);
                self.occupant_after(seat, is_online, count - 1)
            }
            LobbyCommand::Color { seat, color } => {
                let before = self.free_color(seat, PLAYER_COLOR_PALETTE.len() - 1);
                LobbyCommand::Color {
                    seat,
                    color: before.unwrap_or(color),
                }
            }
            LobbyCommand::Alliance { seat, .. } => {
                let count = self.seats.len();
                let alliance = (self.seats[seat].alliance + count - 1) % count;
                LobbyCommand::Alliance { seat, alliance }
            }
            _ => command,
        }
    }

    /// A match at this machine against one computer.
    pub(crate) fn skirmish() -> Self {
        let mut lobby = Self::new(String::new());
        lobby.seats[1].occupant = Occupant::Ai(AiDifficulty::Easy);
        lobby
    }

    /// Changes a match at this machine.
    pub(crate) fn change(&mut self, command: LobbyCommand) {
        self.apply(HOST_PLAYER, command);
    }

    /// The match at this machine. None as long as nobody has an enemy.
    pub(crate) fn skirmish_settings(&self) -> Option<MatchSetupSettings> {
        let running = self.has_two_sides().then(|| OnlineMatch::of(self))?;
        running.settings_for(HOST_PLAYER)
    }

    fn is_color_taken(&self, seat: usize, color: usize) -> bool {
        let mut others = self.seats.iter().enumerate();
        others.any(|(i, other)| i != seat && other.occupant.plays() && other.color == color)
    }

    /// Does what a player asks for. False if they may not, or if nothing changes.
    pub(super) fn apply(&mut self, player: u64, command: LobbyCommand) -> bool {
        let before = self.clone();
        let is_host = player == HOST_PLAYER;
        let own_seat = self.seat_of(player);
        // Everybody changes their own seat, the host also those of nobody.
        let may_change = |lobby: &Self, seat: usize| {
            own_seat == Some(seat)
                || (is_host
                    && lobby
                        .seats
                        .get(seat)
                        .is_some_and(|seat| seat.occupant.player().is_none()))
        };
        match command {
            LobbyCommand::Ready(now) => {
                if let Some(Occupant::Human { ready, .. }) =
                    own_seat.map(|seat| &mut self.seats[seat].occupant)
                {
                    *ready = now;
                }
            }
            LobbyCommand::Faction { seat, faction } if may_change(self, seat) => {
                self.seats[seat].faction = faction;
            }
            LobbyCommand::Alliance { seat, alliance }
                if may_change(self, seat) && alliance < MAX_SKIRMISH_LOBBY_SLOTS =>
            {
                self.seats[seat].alliance = alliance;
            }
            LobbyCommand::Color { seat, color }
                if may_change(self, seat)
                    && color < PLAYER_COLOR_PALETTE.len()
                    && !self.is_color_taken(seat, color) =>
            {
                self.seats[seat].color = color;
            }
            LobbyCommand::Map(id) if is_host => self.change_map(id),
            LobbyCommand::StartingResources(index)
                if is_host && index < STARTING_RESOURCES.len() =>
            {
                self.starting_resources = index;
            }
            LobbyCommand::Victory(victory) if is_host => self.victory = victory,
            LobbyCommand::Computer { seat, difficulty } if is_host && may_change(self, seat) => {
                if own_seat != Some(seat) {
                    self.seats[seat].occupant = difficulty.map_or(Occupant::Closed, Occupant::Ai);
                    self.settle_color(seat);
                }
            }
            LobbyCommand::Open { seat } if is_host && may_change(self, seat) => {
                if own_seat != Some(seat) {
                    self.seats[seat].occupant = Occupant::Open;
                }
            }
            _ => {}
        }
        *self != before
    }

    /// Gives a seat another colour if somebody else has the same.
    fn settle_color(&mut self, seat: usize) {
        if self.is_color_taken(seat, self.seats[seat].color)
            && let Some(color) = self.next_color(seat)
        {
            self.seats[seat].color = color;
        }
    }

    /// Takes another map if all the people have a place on it.
    fn change_map(&mut self, id: &str) {
        let Some(map) = skirmish_map(id).filter(|map| map.players >= self.humans()) else {
            return;
        };
        self.map_id = map.id;
        // People move up, so that nobody sits on a place that is gone.
        for seat in map.players..self.seats.len() {
            if self.seats[seat].occupant.player().is_some()
                && let Some(free) = self
                    .seats
                    .iter()
                    .position(|seat| seat.occupant.player().is_none())
            {
                self.seats.swap(seat, free);
            }
        }
        self.seats.truncate(map.players);
        for index in self.seats.len()..map.players {
            self.seats.push(Seat::new(index, Occupant::Closed));
        }
    }
}

/// The match that everybody in the room plays.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub(super) struct OnlineMatch {
    /// As the first player sees it.
    settings: MatchSetupSettings,
    /// Who leads which team. None for a computer.
    players: Vec<Option<u64>>,
}

impl OnlineMatch {
    pub(super) fn of(lobby: &Lobby) -> Self {
        let seats = lobby.seats.iter().enumerate();
        let playing = seats
            .filter(|(_, seat)| seat.occupant.plays())
            .collect::<Vec<_>>();
        let controllers = playing
            .iter()
            .map(|(_, seat)| match seat.occupant {
                Occupant::Ai(difficulty) => SkirmishPlayerController::Ai(difficulty),
                _ => SkirmishPlayerController::Human,
            })
            .collect::<Vec<_>>();
        let active_teams = vec![true; playing.len()];
        let alliances = playing
            .iter()
            .map(|(_, seat)| seat.alliance)
            .collect::<Vec<_>>();
        let settings = MatchSetupSettings {
            map_id: lobby.map_id,
            starting_resources: STARTING_RESOURCES[lobby.starting_resources],
            visible_player: VisiblePlayer::per_player(Team::Player(0)),
            ai_difficulties: skirmish_ai_difficulties_from_controllers(&controllers),
            team_relations: skirmish_team_relations_from_team_ids(&active_teams, &alliances),
            startup_loadout: StartupLoadoutMode::Headquarters,
            victory_condition: lobby.victory,
            active_teams,
            player_factions: playing.iter().map(|(_, seat)| seat.faction).collect(),
            player_color_slots: playing.iter().map(|(_, seat)| seat.color).collect(),
            player_controllers: controllers,
            player_spawn_slots: playing.iter().map(|(index, _)| *index).collect(),
        };
        let players = playing
            .iter()
            .map(|(_, seat)| seat.occupant.player())
            .collect();
        Self { settings, players }
    }

    pub(super) fn team_of(&self, player: u64) -> Option<Team> {
        self.players
            .iter()
            .position(|other| *other == Some(player))
            .map(Team::Player)
    }

    /// The match as this player sees it. None if they do not play in it or if it makes no sense.
    pub(super) fn settings_for(&self, player: u64) -> Option<MatchSetupSettings> {
        let team = self.team_of(player)?;
        let settings = MatchSetupSettings {
            visible_player: VisiblePlayer::per_player(team),
            ..self.settings.clone()
        };
        settings.is_sound().then_some(settings)
    }

    /// The person who leads the team.
    pub(super) fn player_of(&self, team: Team) -> Option<u64> {
        *self.players.get(team.economy_index()?)?
    }

    pub(super) fn is_human(&self, team: Team) -> bool {
        self.player_of(team).is_some()
    }
}

/// Why somebody may not come in.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub(super) enum Rejection {
    OtherVersion,
    Full,
    Running,
    GaveUp,
}

impl Rejection {
    pub(super) fn text(self) -> &'static str {
        match self {
            Self::OtherVersion => t(
                "房主的游戏版本不同，双方都重新打开游戏即可更新。",
                "The host has another version of the game. Both of you get the newest one by \
                 opening the game again.",
            ),
            Self::Full => t("房间满了。", "The room is full."),
            Self::Running => t(
                "这个房间的对局已经开始。",
                "The match in this room has already begun.",
            ),
            Self::GaveUp => t("你已经退出这场对局。", "You have left this match."),
        }
    }
}

/// What only the host knows: which connection belongs to which player.
pub(super) struct HostRoom {
    next_player: u64,
    peers: HashMap<PeerId, u64>,
    /// Players by their session key.
    keys: HashMap<String, u64>,
}

impl HostRoom {
    pub(super) fn new(host_key: String) -> Self {
        Self {
            next_player: HOST_PLAYER + 1,
            peers: HashMap::new(),
            keys: HashMap::from([(host_key, HOST_PLAYER)]),
        }
    }

    pub(super) fn player_at(&self, peer: PeerId) -> Option<u64> {
        self.peers.get(&peer).copied()
    }

    pub(super) fn player_with_key(&self, key: &str) -> Option<u64> {
        self.keys.get(key).copied()
    }

    pub(super) fn peers(&self) -> Vec<PeerId> {
        self.peers.keys().copied().collect()
    }

    /// Gives somebody a seat, or back the one they had in the match.
    pub(super) fn admit(
        &mut self,
        lobby: &mut Lobby,
        peer: PeerId,
        key: String,
        name: String,
        is_running: bool,
    ) -> Result<u64, Rejection> {
        if let Some(player) = self.player_with_key(&key) {
            let seat = lobby.seat_of(player).ok_or(Rejection::GaveUp)?;
            self.peers.retain(|_, other| *other != player);
            self.peers.insert(peer, player);
            if let Occupant::Human { name: known, .. } = &mut lobby.seats[seat].occupant {
                *known = name;
            }
            return Ok(player);
        }
        if is_running {
            return Err(Rejection::Running);
        }
        let open = lobby
            .seats
            .iter()
            .position(|seat| seat.occupant == Occupant::Open);
        let seat = open.ok_or(Rejection::Full)?;
        let player = self.next_player;
        self.next_player += 1;
        lobby.seats[seat].occupant = Occupant::Human {
            player,
            name,
            ready: false,
        };
        lobby.settle_color(seat);
        self.keys.insert(key, player);
        self.peers.insert(peer, player);
        Ok(player)
    }

    /// Notes that a connection is gone. Returns whose it was. In the room their seat is free at
    /// once, in a match it waits for them.
    pub(super) fn disconnect(
        &mut self,
        lobby: &mut Lobby,
        peer: PeerId,
        is_running: bool,
    ) -> Option<u64> {
        let player = self.peers.remove(&peer)?;
        if !is_running {
            self.keys.retain(|_, other| *other != player);
            if let Some(seat) = lobby.seat_of(player) {
                lobby.seats[seat].occupant = Occupant::Open;
            }
        }
        Some(player)
    }

    /// After a match: who is still there keeps the seat, the others make room.
    pub(super) fn tidy(&mut self, lobby: &mut Lobby, gave_up: &HashSet<u64>) {
        let present = self.peers.values().copied().chain([HOST_PLAYER]);
        let present = present
            .filter(|player| !gave_up.contains(player))
            .collect::<HashSet<_>>();
        for seat in &mut lobby.seats {
            if let Occupant::Human { player, ready, .. } = &mut seat.occupant {
                *ready = *player == HOST_PLAYER;
                if !present.contains(player) {
                    seat.occupant = Occupant::Open;
                }
            }
        }
        self.peers.retain(|_, player| present.contains(player));
        self.keys.retain(|_, player| present.contains(player));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn peer(id: u64) -> PeerId {
        PeerId(format!("00000000-0000-0000-0000-{id:012}").parse().unwrap())
    }

    /// A room with the host and one guest.
    fn room() -> (Lobby, HostRoom, u64) {
        let mut lobby = Lobby::new("Host".into());
        let mut room = HostRoom::new("host".into());
        let guest = room
            .admit(&mut lobby, peer(2), "key".into(), "Guest".into(), false)
            .unwrap();
        (lobby, room, guest)
    }

    #[test]
    fn a_match_needs_two_ready_people_on_two_sides() {
        assert_eq!(Lobby::new("Host".into()).obstacle(), Some(Obstacle::Alone));
        let (mut lobby, _, guest) = room();
        assert_eq!(lobby.obstacle(), Some(Obstacle::NotReady("Guest".into())));
        assert!(lobby.apply(guest, LobbyCommand::Ready(true)));
        assert_eq!(lobby.obstacle(), None);
        assert!(lobby.apply(
            guest,
            LobbyCommand::Alliance {
                seat: 1,
                alliance: 0
            }
        ));
        assert_eq!(lobby.obstacle(), Some(Obstacle::OneSide));
    }

    #[test]
    fn a_guest_who_leaves_the_room_makes_room_and_may_come_back() {
        let (mut lobby, mut host_room, guest) = room();
        assert!(lobby.apply(guest, LobbyCommand::Ready(true)));
        host_room.disconnect(&mut lobby, peer(2), false);
        assert_eq!(lobby.seats[1].occupant, Occupant::Open);
        assert_eq!(lobby.obstacle(), Some(Obstacle::Alone));
        let again = host_room.admit(&mut lobby, peer(3), "key".into(), "Guest".into(), false);
        let again = again.expect("the seat is free");
        assert_eq!(lobby.seat_of(again), Some(1));
        assert_eq!(host_room.player_at(peer(3)), Some(again));
        assert_eq!(host_room.player_at(peer(2)), None);
    }

    #[test]
    fn guests_change_only_their_own_seat() {
        let (mut lobby, _, guest) = room();
        let before = lobby.clone();
        for command in [
            LobbyCommand::Faction {
                seat: 0,
                faction: SkirmishFaction::Chaos,
            },
            LobbyCommand::Map("tech_divide"),
            LobbyCommand::StartingResources(0),
            LobbyCommand::Victory(VictoryCondition::Headquarters),
            LobbyCommand::Computer {
                seat: 2,
                difficulty: Some(AiDifficulty::Hard),
            },
            LobbyCommand::Open { seat: 2 },
            LobbyCommand::Color {
                seat: 1,
                color: lobby.seats[0].color,
            },
        ] {
            assert!(!lobby.apply(guest, command), "{command:?}");
        }
        assert_eq!(lobby, before);
        assert!(lobby.apply(
            guest,
            LobbyCommand::Faction {
                seat: 1,
                faction: SkirmishFaction::Chaos
            }
        ));
    }

    #[test]
    fn the_host_cannot_push_a_player_off_the_seat() {
        let (mut lobby, ..) = room();
        assert!(!lobby.apply(HOST_PLAYER, LobbyCommand::Open { seat: 1 }));
        assert!(!lobby.apply(HOST_PLAYER, LobbyCommand::Open { seat: 0 }));
        let computer = LobbyCommand::Computer {
            seat: 2,
            difficulty: Some(AiDifficulty::Easy),
        };
        assert!(lobby.apply(HOST_PLAYER, computer));
    }

    #[test]
    fn a_smaller_map_keeps_everybody_who_plays() {
        let (mut lobby, mut host_room, _) = room();
        assert!(lobby.apply(HOST_PLAYER, LobbyCommand::Map("caldera")));
        assert_eq!(lobby.seats.len(), 8);
        for seat in 2..8 {
            lobby.apply(HOST_PLAYER, LobbyCommand::Open { seat });
        }
        for id in 3..9 {
            let key = format!("key {id}");
            host_room
                .admit(&mut lobby, peer(id), key, "More".into(), false)
                .unwrap();
        }
        assert_eq!(lobby.humans(), 8);
        let colors = lobby
            .seats
            .iter()
            .map(|seat| seat.color)
            .collect::<HashSet<_>>();
        assert_eq!(colors.len(), 8, "everybody has another colour");
        assert!(
            !lobby.apply(HOST_PLAYER, LobbyCommand::Map("canyon_pass")),
            "too small"
        );
        for id in 3..9 {
            host_room.disconnect(&mut lobby, peer(id), true);
        }
        assert_eq!(lobby.humans(), 8, "their seats wait during a match");
        host_room.tidy(&mut lobby, &HashSet::new());
        lobby.seats.swap(1, 6);
        assert!(lobby.apply(HOST_PLAYER, LobbyCommand::Map("canyon_pass")));
        assert_eq!((lobby.seats.len(), lobby.humans()), (2, 2));
    }

    #[test]
    fn pressing_on_goes_through_everybody_who_can_sit_there_and_back() {
        for is_online in [false, true] {
            let mut lobby = Lobby::skirmish();
            let mut seen = vec![lobby.seats[1].occupant.clone()];
            loop {
                let next = lobby.next_occupant(1, is_online);
                let before = lobby.clone();
                lobby.change(next);
                let back = lobby.reversed(next, is_online);
                let mut again = lobby.clone();
                again.change(back);
                assert_eq!(again.seats[1].occupant, before.seats[1].occupant);
                if lobby.seats[1].occupant == seen[0] {
                    break;
                }
                seen.push(lobby.seats[1].occupant.clone());
            }
            assert_eq!(seen.len(), if is_online { 6 } else { 5 });
        }
    }

    #[test]
    fn a_skirmish_needs_an_enemy() {
        let mut lobby = Lobby::skirmish();
        let settings = lobby.skirmish_settings().unwrap();
        assert_eq!(
            settings.visible_player,
            VisiblePlayer::per_player(Team::Player(0))
        );
        assert_eq!(
            settings.ai_difficulties.difficulty(Team::Player(1)),
            AiDifficulty::Easy
        );
        lobby.change(LobbyCommand::Alliance {
            seat: 1,
            alliance: 0,
        });
        assert_eq!(lobby.skirmish_settings(), None);
    }

    #[test]
    fn a_player_who_comes_back_gets_the_same_seat() {
        let (mut lobby, mut host_room, guest) = room();
        assert_eq!(host_room.disconnect(&mut lobby, peer(2), true), Some(guest));
        let again = host_room.admit(&mut lobby, peer(3), "key".into(), "Guest".into(), true);
        assert_eq!(again, Ok(guest));
        assert_eq!(host_room.player_at(peer(3)), Some(guest));
        assert_eq!(host_room.player_at(peer(2)), None);
        let new = host_room.admit(&mut lobby, peer(4), "other".into(), "New".into(), true);
        assert_eq!(new, Err(Rejection::Running));
    }

    #[test]
    fn every_player_sees_the_match_from_their_own_team() {
        let (mut lobby, _, guest) = room();
        lobby.apply(
            HOST_PLAYER,
            LobbyCommand::Computer {
                seat: 3,
                difficulty: Some(AiDifficulty::Hard),
            },
        );
        let running = OnlineMatch::of(&lobby);
        let settings = running.settings_for(guest).unwrap();
        assert_eq!(
            settings.visible_player,
            VisiblePlayer::per_player(Team::Player(1))
        );
        assert_eq!(settings.player_spawn_slots, [0, 1, 3]);
        assert_eq!(
            settings.ai_difficulties.difficulty(Team::Player(2)),
            AiDifficulty::Hard
        );
        assert!(running.is_human(Team::Player(1)) && !running.is_human(Team::Player(2)));
        assert_eq!(running.settings_for(9), None);
        let sent = postcard::to_allocvec(&running).unwrap();
        assert_eq!(postcard::from_bytes::<OnlineMatch>(&sent).unwrap(), running);
    }
}
