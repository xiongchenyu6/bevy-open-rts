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
    /// Which teams are still in it.
    pub(crate) alive: Vec<bool>,
    /// One for each team.
    pub(crate) tallies: Vec<Tally>,
}

/// What a player has done in a match, for the table at its end.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub(crate) struct Tally {
    pub(crate) units_made: u32,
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

    pub(crate) fn is_running(&self) -> bool {
        matches!(self.phase, MatchPhase::Running)
    }

    pub(crate) fn finish_if_not_set(&mut self, reason: MatchPhase, reason_text: &'static str) {
        if !self.is_running() {
            return;
        }
        self.phase = reason;
        self.result_reason = reason_text;
    }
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
            alive: Vec::new(),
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
    mut virtual_time: ResMut<Time<Virtual>>,
) {
    *match_speed = MatchSpeed::default();
    pause.0 = false;
    virtual_time.set_relative_speed(MatchSpeedPreset::Normal.scale());
}

pub(crate) fn advance_match_restart(mut next_state: ResMut<NextState<AppScreen>>) {
    next_state.set(AppScreen::InMatch);
}

pub(crate) fn update_match_clock(mut match_state: ResMut<MatchState>, time: Res<Time>) {
    if match_state.is_running() {
        match_state.clock += time.delta_secs();
    }
}

/// Ends the match when one side has nothing left to go on with.
///
/// Alone against computers it ends for the player as soon as their side is out. With other people
/// it goes on until no two enemies are left.
pub(crate) fn evaluate_match_end(
    mut match_state: ResMut<MatchState>,
    mut match_flow: ResMut<MatchFlow>,
    relations: Res<TeamRelations>,
    session: Option<Res<OnlineSession>>,
    visible_player: Option<Res<VisiblePlayer>>,
    settings: Res<MatchSetupSettings>,
    mission: Option<Res<ActiveMission>>,
    structures: Query<(&Structure, &Team, &Health)>,
    units: Query<(&Unit, &Team, &Health)>,
) {
    let structures = structures
        .iter()
        .filter(|(.., health)| health.current > 0.0);
    let units = units.iter().filter(|(.., health)| health.current > 0.0);
    let headquarters = structures
        .clone()
        .filter(|(structure, ..)| structure.id == "CommandCenter")
        .map(|(_, team, _)| *team);
    // Workers can build a new command center as long as anything stands, unless it is all about
    // the first one. Nobody has to look for the last truck.
    let has_building = |team: Team| structures.clone().any(|(_, owner, _)| *owner == team);
    let workers = units
        .clone()
        .filter(|(unit, ..)| unit.id == "Worker")
        .filter(|_| settings.victory_condition == VictoryCondition::Annihilation)
        .map(|(_, team, _)| *team)
        .filter(|team| has_building(*team));
    let mut alive = vec![false; settings.active_teams.len()];
    for index in headquarters.chain(workers).filter_map(Team::economy_index) {
        if let Some(alive) = alive.get_mut(index) {
            *alive = true;
        }
    }
    let teams = alive.iter().enumerate().filter(|(_, alive)| **alive);
    let teams = teams
        .map(|(index, _)| Team::Player(index))
        .collect::<Vec<_>>();
    match_state.alive = alive;

    let player = controlled_player_team(visible_player.as_deref());
    let mission = mission.as_ref().and_then(|mission| mission.def());
    let is_side_alive = |player: Team| teams.iter().any(|team| relations.are_allied(player, *team));
    let phase = match player {
        Some(player) if !is_online_match(session.as_deref()) => {
            let is_enemy_alive = match mission.map(|mission| mission.victory) {
                // Only the clock ends it.
                Some(MissionVictory::SurviveFor(_)) => true,
                Some(MissionVictory::DestroyAllEnemies) => {
                    let fighters = units.filter(|(unit, ..)| unit.id != "Worker");
                    let everybody = structures
                        .map(|item| item.1)
                        .chain(fighters.map(|item| item.1));
                    everybody
                        .into_iter()
                        .any(|team| relations.are_enemies(player, *team))
                }
                _ => teams
                    .iter()
                    .any(|team| relations.are_enemies(player, *team)),
            };
            match (is_side_alive(player), is_enemy_alive) {
                (false, _) => MatchPhase::HumanDefeat,
                (true, false) => MatchPhase::HumanVictory,
                (true, true) => return,
            }
        }
        _ => {
            let fight_on = teams.iter().any(|team| {
                teams
                    .iter()
                    .any(|other| relations.are_enemies(*team, *other))
            });
            match player {
                _ if fight_on => return,
                None => MatchPhase::MatchFinished,
                Some(player) if is_side_alive(player) => MatchPhase::HumanVictory,
                Some(_) => MatchPhase::HumanDefeat,
            }
        }
    };
    let reason = match phase {
        MatchPhase::HumanVictory => victory_reason(mission),
        MatchPhase::HumanDefeat => t("你的基地已被摧毁", "Your base has been destroyed"),
        _ => t("战斗结束", "The battle is over"),
    };
    finalize_match(&mut match_state, &mut match_flow, phase, reason);
}

fn victory_reason(mission: Option<&MissionDef>) -> &'static str {
    match mission.map(|mission| mission.victory) {
        Some(MissionVictory::DestroyAllEnemies) => {
            t("敌军已被全部消灭", "All enemy forces have been destroyed")
        }
        Some(_) => t(
            "敌方指挥中心已被摧毁",
            "The enemy command center has been destroyed",
        ),
        None => t("所有敌人已被击败", "All your enemies have been defeated"),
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

/// The menu over a match. The battle stands still while it is open.
#[derive(Resource, Default, Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct MatchMenuState {
    pub(crate) visible: bool,
}

/// The battle stands still, but orders are taken and carried out afterwards.
#[derive(Resource, Default)]
pub(crate) struct TacticalPause(pub(crate) bool);

pub(crate) fn tactical_pause_hotkey(
    keyboard: Res<ButtonInput<KeyCode>>,
    match_speed: Res<MatchSpeed>,
    mut pause: ResMut<TacticalPause>,
    mut virtual_time: ResMut<Time<Virtual>>,
) {
    if !keyboard.just_pressed(KeyCode::F10) && !keyboard.just_pressed(KeyCode::Pause) {
        return;
    }
    pause.0 = !pause.0;
    let speed = if pause.0 {
        0.0
    } else {
        match_speed.preset.scale()
    };
    virtual_time.set_relative_speed(speed);
}

/// Choosing a speed ends the pause.
pub(crate) fn clear_tactical_pause_on_speed_change(
    match_speed: Res<MatchSpeed>,
    mut pause: ResMut<TacticalPause>,
) {
    if match_speed.is_changed() && pause.0 {
        pause.0 = false;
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

    #[test]
    fn who_has_only_trucks_left_has_lost() {
        let factions = [SkirmishFaction::Alliance, SkirmishFaction::Demon];
        let mut battle = Battle::on_open_ground(factions);
        battle.unit("Worker", THEM, at(30.0, 30.0));
        let barracks = battle.building("Barracks", THEM, at(30.0, 40.0));
        let home = battle.all(THEM, "CommandCenter")[0];
        let raze = |battle: &mut Battle, building: Entity| {
            let world = battle.app.world_mut();
            world.get_mut::<Health>(building).unwrap().current = 0.0;
            battle.run(0.5);
        };
        raze(&mut battle, home);
        let is_running = battle.resource::<MatchState>().is_running();
        assert!(is_running, "the worker can build a new command center");
        raze(&mut battle, barracks);
        let phase = battle.resource::<MatchState>().phase;
        assert_eq!(phase, MatchPhase::HumanVictory);
    }
}
