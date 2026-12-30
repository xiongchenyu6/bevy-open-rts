//! The state of a match: its clock and speed, who is still in it, and how it ends.

use crate::*;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) enum MatchSpeedPreset {
    Slow,
    #[default]
    Normal,
    Fast,
    Faster,
    Max,
}

impl MatchSpeedPreset {
    const ALL: [Self; 5] = [
        Self::Slow,
        Self::Normal,
        Self::Fast,
        Self::Faster,
        Self::Max,
    ];

    pub(crate) fn label(self) -> &'static str {
        match self {
            Self::Slow => "0.75x",
            Self::Normal => "1x",
            Self::Fast => "1.25x",
            Self::Faster => "1.5x",
            Self::Max => "2x",
        }
    }

    pub(crate) fn scale(self) -> f32 {
        match self {
            Self::Slow => 0.75,
            Self::Normal => 1.0,
            Self::Fast => 1.25,
            Self::Faster => 1.5,
            Self::Max => 2.0,
        }
    }

    pub(crate) fn faster(self) -> Self {
        Self::ALL[(self as usize + 1) % Self::ALL.len()]
    }

    pub(crate) fn slower(self) -> Self {
        Self::ALL[(self as usize + Self::ALL.len() - 1) % Self::ALL.len()]
    }
}

#[derive(Resource, Default, Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct MatchSpeed {
    pub(crate) preset: MatchSpeedPreset,
}

#[derive(Resource)]
pub(crate) struct MatchState {
    pub(crate) phase: MatchPhase,
    pub(crate) result_reason: &'static str,
    /// Seconds since the match began.
    pub(crate) clock: f32,
    /// What has become of each team.
    pub(crate) fates: Vec<Fate>,
    /// Teams in the match that have no command center. Their enemies see all their buildings.
    pub(crate) exposed: Vec<bool>,
    /// Set as soon as the match is decided.
    pub(crate) ending: Option<Ending>,
    /// One for each team.
    pub(crate) tallies: Vec<Tally>,
}

/// What has become of a team.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub(crate) enum Fate {
    #[default]
    Fights,
    /// It has lost what [`VictoryCondition`] says that a side has to keep.
    Beaten,
    Surrendered,
    /// The player of an online match is gone.
    Left,
}

/// The last scene of a match that is decided: the battle goes on for a moment, and everybody sees
/// how it ends before the table comes.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Ending {
    pub(crate) phase: MatchPhase,
    pub(crate) reason: &'static str,
    left: f32,
}

pub(crate) const LAST_SCENE_SECONDS: f32 = 5.0;

/// What a player has done in a match, for the table at its end.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub(crate) struct Tally {
    pub(crate) units_made: u32,
    /// Units that nobody has trained: they were there from the start or came to help.
    pub(crate) units_sent: u32,
    pub(crate) units_lost: u32,
    pub(crate) units_destroyed: u32,
    pub(crate) buildings_made: u32,
    pub(crate) buildings_lost: u32,
    pub(crate) buildings_destroyed: u32,
    pub(crate) ore_gathered: i32,
    pub(crate) crystal_gathered: i32,
}

impl MatchState {
    /// The tally of a team. Neutral things have none.
    pub(crate) fn tally_mut(&mut self, team: Team) -> Option<&mut Tally> {
        let index = team.economy_index()?;
        if self.tallies.len() <= index {
            self.tallies.resize(index + 1, Tally::default());
        }
        self.tallies.get_mut(index)
    }

    /// So many units have joined a team without having been trained.
    pub(crate) fn welcome(&mut self, team: Team, count: usize) {
        if let Some(tally) = self.tally_mut(team) {
            tally.units_sent += count as u32;
        }
    }

    pub(crate) fn is_running(&self) -> bool {
        matches!(self.phase, MatchPhase::Running)
    }

    /// How it has ended or is about to end.
    pub(crate) fn outcome(&self) -> MatchPhase {
        self.ending.map_or(self.phase, |ending| ending.phase)
    }

    /// Whether a team is still in the match. Neutral things always are.
    pub(crate) fn is_in(&self, team: Team) -> bool {
        self.fate(team) == Fate::Fights
    }

    pub(crate) fn fate(&self, team: Team) -> Fate {
        let index = team.economy_index();
        let fate = index.and_then(|index| self.fates.get(index));
        fate.copied().unwrap_or_default()
    }

    /// Takes a team out of the match. What has happened to it first stays true.
    pub(crate) fn go_out(&mut self, team: Team, fate: Fate) {
        let Some(index) = team.economy_index().filter(|_| self.is_in(team)) else {
            return;
        };
        if self.fates.len() <= index {
            self.fates.resize(index + 1, Fate::Fights);
        }
        self.fates[index] = fate;
    }

    /// The match is decided. The first decision counts.
    pub(crate) fn decide(&mut self, phase: MatchPhase, reason: &'static str) {
        self.ending.get_or_insert(Ending {
            phase,
            reason,
            left: LAST_SCENE_SECONDS,
        });
    }

    pub(crate) fn is_exposed(&self, team: Team) -> bool {
        let index = team.economy_index();
        index.is_some_and(|index| self.exposed.get(index) == Some(&true))
    }

    pub(crate) fn finish_if_not_set(&mut self, reason: MatchPhase, reason_text: &'static str) {
        if !self.is_running() {
            return;
        }
        self.phase = reason;
        self.result_reason = reason_text;
    }
}

/// The player looks at the battlefield and no page lies over it.
pub(crate) fn battlefield_is_open(
    app_screen: Res<State<AppScreen>>,
    match_menu: Res<MatchMenuState>,
    match_flow: Res<MatchFlow>,
) -> bool {
    *app_screen.get() == AppScreen::InMatch
        && !match_menu.visible
        && !match_flow.is_behind_curtain()
}

pub(crate) fn match_in_progress(
    app_screen: Res<State<AppScreen>>,
    match_menu: Res<MatchMenuState>,
    match_state: Res<MatchState>,
    match_flow: Res<MatchFlow>,
) -> bool {
    *app_screen.get() == AppScreen::InMatch
        && !match_menu.visible
        && match_state.is_running()
        && match_flow.is_active()
}

pub(crate) fn finalize_match(
    match_state: &mut MatchState,
    match_flow: &mut MatchFlow,
    phase: MatchPhase,
    reason: &'static str,
) {
    match_state.finish_if_not_set(phase, reason);
    match_flow.active = false;
}

impl Default for MatchState {
    fn default() -> Self {
        Self {
            phase: MatchPhase::Running,
            result_reason: "",
            clock: 0.0,
            fates: Vec::new(),
            exposed: Vec::new(),
            ending: None,
            tallies: Vec::new(),
        }
    }
}

#[derive(Resource)]
pub(crate) struct MatchFlow {
    pub(crate) active: bool,
    /// Not everything can be drawn yet.
    pub(crate) is_covered: bool,
    /// Other players of an online match cannot see the battlefield yet.
    pub(crate) is_waiting: bool,
}

impl MatchFlow {
    pub(crate) fn is_active(&self) -> bool {
        self.active && !self.is_behind_curtain()
    }

    pub(crate) fn is_behind_curtain(&self) -> bool {
        self.is_covered || self.is_waiting
    }
}

impl Default for MatchFlow {
    fn default() -> Self {
        Self {
            active: true,
            is_covered: false,
            is_waiting: false,
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Default, Debug)]
pub(crate) enum MatchPhase {
    #[default]
    Running,
    HumanDefeat,
    HumanVictory,
    MatchFinished,
}

pub(crate) fn cleanup_match_scoped_entities(
    mut commands: Commands,
    entities: Query<Entity, With<MatchScopedEntity>>,
) {
    for entity in &entities {
        commands.entity(entity).try_despawn();
    }
}

pub(crate) fn stop_match_flow_on_exit(
    mut match_flow: ResMut<MatchFlow>,
    mut menu: ResMut<MatchMenuState>,
) {
    match_flow.active = false;
    menu.visible = false;
}

pub(crate) fn reset_match_speed_on_exit(
    mut match_speed: ResMut<MatchSpeed>,
    mut pause: ResMut<TacticalPause>,
) {
    *match_speed = MatchSpeed::default();
    *pause = TacticalPause::Off;
}

pub(crate) fn advance_match_restart(mut next_state: ResMut<NextState<AppScreen>>) {
    next_state.set(AppScreen::InMatch);
}

pub(crate) fn update_match_clock(mut match_state: ResMut<MatchState>, time: Res<Time>) {
    if match_state.is_running() {
        match_state.clock += time.delta_secs();
    }
}

/// Takes sides out of the match, and ends it when nobody is left to fight against.
///
/// There is one rule, and [`VictoryCondition::explanation`] tells it to the players. Alone against
/// computers it is over for the player as soon as their side is out. With other people it goes on
/// until no two enemies are left.
#[allow(clippy::too_many_arguments)]
pub(crate) fn evaluate_match_end(
    time: Res<Time>,
    mut match_state: ResMut<MatchState>,
    mut match_flow: ResMut<MatchFlow>,
    relations: Res<TeamRelations>,
    session: Option<Res<OnlineSession>>,
    visible_player: Option<Res<VisiblePlayer>>,
    settings: Res<MatchSetupSettings>,
    mission: Option<Res<ActiveMission>>,
    structures: Query<(&Structure, &Team, &Health)>,
) {
    if let Some(ending) = &mut match_state.ending {
        ending.left -= time.delta_secs();
        if ending.left <= 0.0 {
            let Ending { phase, reason, .. } = *ending;
            finalize_match(&mut match_state, &mut match_flow, phase, reason);
        }
        return;
    }
    let player = controlled_player_team(visible_player.as_deref());
    // Where the player has to hold out, the enemy keeps coming whatever happens to the base.
    let is_about_time = mission.is_some_and(|mission| mission.is_about_time());
    let keeps_coming =
        |team| is_about_time && player.is_some_and(|player| relations.are_enemies(player, team));
    let count = settings.active_teams.len();
    match_state.fates.resize(count, Fate::Fights);
    match_state.exposed.resize(count, false);
    for team in player_teams(count) {
        let own = || {
            structures
                .iter()
                .filter(move |(_, owner, health)| **owner == team && health.current > 0.0)
                .map(|(structure, ..)| structure.id)
        };
        let has_headquarters = own().any(|id| id == "CommandCenter");
        if !settings.victory_condition.keeps_in(own()) && !keeps_coming(team) {
            match_state.go_out(team, Fate::Beaten);
        }
        match_state.exposed[team.index()] = match_state.is_in(team) && !has_headquarters;
    }
    let teams = player_teams(count)
        .filter(|team| match_state.is_in(*team))
        .collect::<Vec<_>>();

    let is_side_in = |player: Team| teams.iter().any(|team| relations.are_allied(player, *team));
    let has_enemies = |player: Team| {
        teams
            .iter()
            .any(|team| relations.are_enemies(player, *team))
    };
    let phase = match player {
        Some(player) if !is_online_match(session.as_deref()) => {
            match (is_side_in(player), has_enemies(player)) {
                (false, _) => MatchPhase::HumanDefeat,
                (true, false) => MatchPhase::HumanVictory,
                (true, true) => return,
            }
        }
        _ => match player {
            _ if teams.iter().any(|team| has_enemies(*team)) => return,
            None => MatchPhase::MatchFinished,
            Some(player) if is_side_in(player) => MatchPhase::HumanVictory,
            Some(_) => MatchPhase::HumanDefeat,
        },
    };
    let fates = |is_asked: &dyn Fn(Team) -> bool| {
        let fates = player_teams(count).filter(|team| is_asked(*team));
        fates.map(|team| match_state.fate(team)).collect::<Vec<_>>()
    };
    let reason = match (phase, player) {
        (MatchPhase::HumanVictory, Some(player)) => {
            let enemies = fates(&|team| relations.are_enemies(player, team));
            victory_reason(settings.victory_condition, &enemies)
        }
        (MatchPhase::HumanDefeat, Some(player)) => {
            defeat_reason(settings.victory_condition, match_state.fate(player))
        }
        _ => t("战斗结束", "The battle is over"),
    };
    match_state.decide(phase, reason);
}

/// Buildings that a side has raised itself. Captured ones do not keep it in the match.
pub(crate) fn is_base_building(id: Id) -> bool {
    registry::entity(id).is_some_and(|def| def.cost.ore > 0)
}

fn victory_reason(condition: VictoryCondition, enemies: &[Fate]) -> &'static str {
    if enemies.contains(&Fate::Surrendered) {
        return t("敌人已投降", "The enemy has surrendered");
    }
    if enemies.contains(&Fate::Left) {
        return t("对手已离开", "Your opponent has left");
    }
    match condition {
        VictoryCondition::Annihilation => t(
            "敌方所有建筑已被摧毁",
            "Every enemy building has been destroyed",
        ),
        VictoryCondition::Headquarters => t(
            "敌方指挥中心已被摧毁",
            "The enemy command center has been destroyed",
        ),
    }
}

fn defeat_reason(condition: VictoryCondition, own: Fate) -> &'static str {
    match (own, condition) {
        (Fate::Surrendered, _) => t("你已投降", "You have surrendered"),
        (_, VictoryCondition::Headquarters) => t(
            "你的指挥中心已被摧毁",
            "Your command center has been destroyed",
        ),
        _ => t("你的基地已被摧毁", "Your base has been destroyed"),
    }
}

/// Belongs to a side that is out of the match and blows up in so many seconds.
#[derive(Component)]
pub(crate) struct Doomed(f32);

/// The last of these explosions comes so many seconds after the first.
const DOOM_SECONDS: f32 = 2.8;

/// Whoever is out of the match leaves nothing behind.
pub(crate) fn blow_up_the_beaten(
    mut commands: Commands,
    time: Res<Time>,
    match_state: Res<MatchState>,
    mut queue: ResMut<BuildQueue>,
    mut bodies: Query<(Entity, &Team, &StableId, &mut Health, Option<&mut Doomed>)>,
) {
    if match_state.fates.iter().all(|fate| *fate == Fate::Fights) {
        return;
    }
    queue.0.retain(|job| match_state.is_in(job.team));
    for (entity, team, id, mut health, doomed) in &mut bodies {
        if match_state.is_in(*team) || health.current <= 0.0 {
            continue;
        }
        let Some(mut doomed) = doomed else {
            let share = hash01(id.0 as i32, 7, 0xd0);
            commands
                .entity(entity)
                .try_insert(Doomed(0.3 + share * DOOM_SECONDS));
            continue;
        };
        doomed.0 -= time.delta_secs();
        if doomed.0 <= 0.0 {
            health.current = 0.0;
        }
    }
}

/// Whether a team sees the enemy on its minimap.
pub(crate) fn radar_state(
    team: Team,
    economies: &Economies,
    structures: &Query<(&Structure, &Team, &Health, Option<&UnderConstruction>)>,
) -> RadarState {
    let has_radar = structures
        .iter()
        .any(|(structure, owner, health, construction)| {
            *owner == team
                && structure.id == "RadarUplink"
                && health.current > 0.0
                && structure_is_constructed(construction)
        });
    if !has_radar {
        RadarState::MissingRadar
    } else if economies.get(team).low_power() {
        RadarState::LowPower
    } else {
        RadarState::Online
    }
}

/// A page lies over the battle: its menu, or the table once the battle is over. The battle stands
/// still meanwhile.
#[derive(Resource, Default, Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct MatchMenuState {
    pub(crate) visible: bool,
}

/// The battle stands still, but orders are taken and carried out afterwards.
#[derive(Resource, Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) enum TacticalPause {
    #[default]
    Off,
    On,
    /// The player has to begin. The battle came up after a long wait or out of a save, when nobody
    /// may have been looking.
    BeforeTheStart,
}

impl TacticalPause {
    pub(crate) fn is_on(self) -> bool {
        self != Self::Off
    }

    pub(crate) fn toggle(&mut self) {
        *self = if self.is_on() { Self::Off } else { Self::On };
    }
}

/// The clock of an online match belongs to everybody.
pub(crate) fn tactical_pause_hotkey(
    keyboard: Res<ButtonInput<KeyCode>>,
    session: Option<Res<OnlineSession>>,
    mut pause: ResMut<TacticalPause>,
) {
    let begins = *pause == TacticalPause::BeforeTheStart && keyboard.just_pressed(KeyCode::Enter);
    let is_pressed = begins || keyboard.any_just_pressed([KeyCode::F10, KeyCode::Pause]);
    if is_pressed && !is_online_match(session.as_deref()) {
        pause.toggle();
    }
}

/// Time passes in the battle at the speed that the player has chosen, and not at all while it is
/// paused.
pub(crate) fn set_pace(
    speed: Res<MatchSpeed>,
    pause: Res<TacticalPause>,
    mut time: ResMut<Time<Virtual>>,
) {
    let pace = if pause.is_on() {
        0.0
    } else {
        speed.preset.scale()
    };
    if time.relative_speed() != pace {
        time.set_relative_speed(pace);
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum RadarState {
    Online,
    MissingRadar,
    LowPower,
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testing::*;

    fn raze(battle: &mut Battle, building: Entity) {
        let world = battle.app.world_mut();
        world.get_mut::<Health>(building).unwrap().current = 0.0;
        battle.run(0.2);
    }

    fn outcome(battle: &Battle) -> MatchPhase {
        battle.resource::<MatchState>().outcome()
    }

    #[test]
    fn a_side_is_out_when_its_last_building_falls_and_not_before() {
        let mut battle =
            Battle::on_open_ground([SkirmishFaction::Alliance, SkirmishFaction::Demon]);
        let truck = battle.unit("Worker", THEM, at(30.0, 30.0));
        let tank = battle.unit("Tank", THEM, at(36.0, 30.0));
        let barracks = battle.building("Barracks", THEM, at(30.0, 40.0));
        battle.building("TechOilDerrick", THEM, at(20.0, 40.0));
        let home = battle.all(THEM, "CommandCenter")[0];
        raze(&mut battle, home);
        assert_eq!(
            outcome(&battle),
            MatchPhase::Running,
            "barracks still stand"
        );
        raze(&mut battle, barracks);
        assert_eq!(outcome(&battle), MatchPhase::HumanVictory);
        assert!(
            battle.resource::<MatchState>().is_running(),
            "the last scene"
        );
        assert!(battle.is_alive(tank));
        battle.run(LAST_SCENE_SECONDS);
        assert!(!battle.resource::<MatchState>().is_running());
        assert!(!battle.is_alive(tank) && !battle.is_alive(truck));
        assert_eq!(battle.all(THEM, "TechOilDerrick").len(), 0);
        let reason = battle.resource::<MatchState>().result_reason;
        assert_eq!(reason, "Every enemy building has been destroyed");
    }

    #[test]
    fn whoever_has_lost_the_command_center_is_seen_by_everybody() {
        let mut battle =
            Battle::on_open_ground([SkirmishFaction::Alliance, SkirmishFaction::Demon]);
        let barracks = battle.building("Barracks", THEM, at(30.0, -40.0));
        let tank = battle.unit("Tank", THEM, at(20.0, -40.0));
        let is_seen =
            |battle: &Battle, thing: Entity| battle.get::<VisibilityState>(thing).unwrap().visible;
        battle.run(0.2);
        assert!(!is_seen(&battle, barracks));
        let home = battle.all(THEM, "CommandCenter")[0];
        raze(&mut battle, home);
        assert!(is_seen(&battle, barracks) && !is_seen(&battle, tank));
    }

    #[test]
    fn nobody_stops_the_clock_of_an_online_match() {
        let mut battle =
            Battle::on_open_ground([SkirmishFaction::Alliance, SkirmishFaction::Demon]);
        battle.press(KeyCode::F10);
        let clock = battle.resource::<MatchState>().clock;
        battle.run(1.0);
        assert_eq!(battle.resource::<MatchState>().clock, clock);
        battle.press(KeyCode::F10);
        battle.run(1.0);
        assert!(battle.resource::<MatchState>().clock > clock + 0.9);

        let world = battle.app.world_mut();
        let mut session = world.resource_mut::<OnlineSession>();
        (session.phase, session.is_host) = (OnlinePhase::InMatch, true);
        battle.press(KeyCode::F10);
        assert!(!battle.resource::<TacticalPause>().is_on());
    }

    #[test]
    fn whoever_surrenders_loses_everything() {
        let mut battle =
            Battle::on_open_ground([SkirmishFaction::Alliance, SkirmishFaction::Demon]);
        battle.unit("Tank", THEM, at(20.0, -40.0));
        battle.tell(THEM, PlayerCommand::Surrender);
        assert_eq!(outcome(&battle), MatchPhase::HumanVictory);
        battle.run(LAST_SCENE_SECONDS + 0.2);
        let state = battle.resource::<MatchState>();
        assert_eq!(state.result_reason, "The enemy has surrendered");
        assert!(
            battle.all(THEM, "CommandCenter").is_empty() && battle.all(THEM, "Tank").is_empty()
        );
    }
}
