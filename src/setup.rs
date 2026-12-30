//! How a match is set up: who plays, on which map, with what, and the start of it.

use crate::*;

pub(crate) const DEFAULT_LOBBY_CONTROLLERS: [SkirmishPlayerController; MAX_SKIRMISH_LOBBY_SLOTS] = [
    SkirmishPlayerController::Human,
    SkirmishPlayerController::Ai(AiDifficulty::Easy),
    SkirmishPlayerController::None,
    SkirmishPlayerController::None,
    SkirmishPlayerController::None,
    SkirmishPlayerController::None,
    SkirmishPlayerController::None,
    SkirmishPlayerController::None,
];

pub(crate) const DEFAULT_LOBBY_FACTIONS: [SkirmishFaction; MAX_SKIRMISH_LOBBY_SLOTS] = [
    SkirmishFaction::Alliance,
    SkirmishFaction::Demon,
    SkirmishFaction::Chaos,
    SkirmishFaction::Alliance,
    SkirmishFaction::Demon,
    SkirmishFaction::Chaos,
    SkirmishFaction::Alliance,
    SkirmishFaction::Demon,
];

#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct SpawnSpec {
    pub(crate) id: &'static str,
    pub(crate) offset: (f32, f32),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub(crate) struct StartingResources {
    pub(crate) ore: i32,
    pub(crate) crystal: i32,
}

pub(crate) fn default_active_teams() -> Vec<bool> {
    DEFAULT_LOBBY_CONTROLLERS
        .into_iter()
        .map(SkirmishPlayerController::is_active)
        .collect()
}

pub(crate) fn default_player_factions() -> Vec<SkirmishFaction> {
    DEFAULT_LOBBY_FACTIONS.to_vec()
}

pub(crate) fn default_player_color_slots() -> Vec<usize> {
    (0..MAX_SKIRMISH_LOBBY_SLOTS).collect()
}

pub(crate) fn default_player_controllers() -> Vec<SkirmishPlayerController> {
    DEFAULT_LOBBY_CONTROLLERS.to_vec()
}

pub(crate) fn default_player_spawn_slots() -> Vec<usize> {
    (0..MAX_SKIRMISH_LOBBY_SLOTS).collect()
}

#[derive(Resource, Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub(crate) struct MatchSetupSettings {
    #[serde(deserialize_with = "known_map")]
    pub(crate) map_id: Id,
    pub(crate) starting_resources: StartingResources,
    pub(crate) visible_player: VisiblePlayer,
    pub(crate) ai_difficulties: AiDifficultySettings,
    pub(crate) team_relations: TeamRelations,
    pub(crate) startup_loadout: StartupLoadoutMode,
    pub(crate) victory_condition: VictoryCondition,
    pub(crate) active_teams: Vec<bool>,
    pub(crate) player_factions: Vec<SkirmishFaction>,
    pub(crate) player_color_slots: Vec<usize>,
    pub(crate) player_controllers: Vec<SkirmishPlayerController>,
    pub(crate) player_spawn_slots: Vec<usize>,
}

impl Default for MatchSetupSettings {
    fn default() -> Self {
        Self {
            map_id: SKIRMISH_MAPS[0].id,
            victory_condition: VictoryCondition::default(),
            starting_resources: STARTING_RESOURCES[STANDARD_STARTING_RESOURCES],
            visible_player: VisiblePlayer::default(),
            ai_difficulties: skirmish_ai_difficulties_from_controllers(
                &default_player_controllers(),
            ),
            team_relations: TeamRelations::default(),
            startup_loadout: StartupLoadoutMode::Headquarters,
            active_teams: default_active_teams(),
            player_factions: default_player_factions(),
            player_color_slots: default_player_color_slots(),
            player_controllers: default_player_controllers(),
            player_spawn_slots: default_player_spawn_slots(),
        }
    }
}

/// Reads the id of a map of this version of the game.
pub(crate) fn known_map<'de, D: serde::Deserializer<'de>>(from: D) -> Result<Id, D::Error> {
    let id = String::deserialize(from)?;
    let map = skirmish_map(&id);
    map.map(|map| map.id)
        .ok_or_else(|| serde::de::Error::custom(format!("unknown map {id}")))
}

impl MatchSetupSettings {
    /// Whether everything in it fits together. For settings that come from outside.
    pub(crate) fn is_sound(&self) -> bool {
        let count = self.active_teams.len();
        let map = SelectedSkirmishMap { id: self.map_id }.definition();
        let players = self.visible_player.team.economy_index();
        (1..=MAX_SKIRMISH_LOBBY_SLOTS).contains(&count)
            && players.is_some_and(|player| player < count)
            && self.player_factions.len() == count
            && self.player_controllers.len() == count
            && self.player_spawn_slots.len() == count
            && self
                .player_spawn_slots
                .iter()
                .all(|slot| *slot < map.spawn_points.len())
            && self
                .player_color_slots
                .iter()
                .all(|slot| *slot < PLAYER_COLOR_PALETTE.len())
            && self
                .team_relations
                .allied
                .iter()
                .all(|row| row.len() <= count)
    }

    pub(crate) fn team_active(&self, team: Team) -> bool {
        team.economy_index()
            .and_then(|index| self.active_teams.get(index).copied())
            .unwrap_or(false)
    }

    pub(crate) fn player_faction(&self, team: Team) -> SkirmishFaction {
        team.economy_index()
            .and_then(|index| self.player_factions.get(index).copied())
            .unwrap_or_else(|| SkirmishFaction::from_team(team))
    }

    pub(crate) fn player_spawn_slot(&self, team: Team) -> usize {
        team.economy_index()
            .and_then(|index| self.player_spawn_slots.get(index).copied())
            .unwrap_or_else(|| team.economy_index().unwrap_or(0))
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub(crate) enum SkirmishPlayerController {
    None,
    Human,
    Ai(AiDifficulty),
}

impl SkirmishPlayerController {
    pub(crate) fn is_active(self) -> bool {
        self != Self::None
    }

    pub(crate) fn ai_difficulty(self) -> Option<AiDifficulty> {
        match self {
            Self::Ai(difficulty) => Some(difficulty),
            Self::None | Self::Human => None,
        }
    }
}

pub(crate) fn skirmish_team_relations_from_team_ids(
    active_teams: &[bool],
    team_ids: &[usize],
) -> TeamRelations {
    let mut relations = TeamRelations::default();
    relations.ensure_player_count(active_teams.len());
    for left_index in 0..active_teams.len() {
        if !active_teams[left_index] {
            continue;
        }
        let left = Team::Player(left_index);
        for right_index in 0..active_teams.len() {
            let right = Team::Player(right_index);
            if !active_teams[right_index] || left == right {
                continue;
            }
            relations.set_allied(
                left,
                right,
                team_ids.get(left_index).copied().unwrap_or(0)
                    == team_ids.get(right_index).copied().unwrap_or(0),
            );
        }
    }
    relations
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub(crate) enum VictoryCondition {
    /// A side lives as long as one of its buildings stands.
    #[default]
    Annihilation,
    /// Whoever has no command center any more is out.
    Headquarters,
}

impl VictoryCondition {
    pub(crate) const ALL: [Self; 2] = [Self::Annihilation, Self::Headquarters];

    pub(crate) fn label(self) -> &'static str {
        match self {
            Self::Annihilation => t("歼灭", "Annihilation"),
            Self::Headquarters => t("斩首", "Headquarters"),
        }
    }

    /// Whether a side that has these buildings stays in the match.
    pub(crate) fn keeps_in(self, mut own: impl Iterator<Item = Id>) -> bool {
        match self {
            Self::Annihilation => own.any(is_base_building),
            Self::Headquarters => own.any(|id| id == "CommandCenter"),
        }
    }

    /// What to do, in one line.
    pub(crate) fn goal(self) -> &'static str {
        match self {
            Self::Annihilation => t("摧毁所有敌方建筑", "Destroy every enemy building"),
            Self::Headquarters => t("摧毁敌方指挥中心", "Destroy the enemy command center"),
        }
    }

    /// The rule as the players read it.
    pub(crate) fn explanation(self) -> &'static str {
        match self {
            Self::Annihilation => t(
                "摧毁敌方所有建筑。失去指挥中心的一方，其余建筑会显示在对手的地图上。无力再战的电脑会投降。",
                "Destroy every enemy building. Once a side loses its command center, the rest of its \
                 base is revealed on your map. Computer players surrender when they cannot win.",
            ),
            Self::Headquarters => t(
                "摧毁敌方指挥中心，其余一切随之毁灭。",
                "Destroy the enemy command center. Everything else falls with it.",
            ),
        }
    }
}

pub(crate) fn fallback_team_start_position_for_spawn_slot(
    map: &SkirmishMapDef,
    spawn_index: usize,
) -> Vec3 {
    const GOLDEN_ANGLE: f32 = 2.399_963_1;
    let bounds = MapBounds::from_map(map);
    let spawn_ring = spawn_index / map.spawn_points.len().max(1);
    let radius =
        (bounds.half_width.min(bounds.half_depth) * 0.58 - spawn_ring as f32 * 6.0).max(10.0);
    let angle = spawn_index as f32 * GOLDEN_ANGLE;
    bounds.clamp_ground_point(
        Vec3::new(angle.cos() * radius, 0.0, angle.sin() * radius),
        10.0,
    )
}

pub(crate) fn spawn_offset_to_ground_vec(spawn: &SpawnSpec) -> Vec3 {
    Vec3::new(spawn.offset.0, 0.0, spawn.offset.1)
}

impl StartingResources {
    pub(crate) const fn new(ore: i32, crystal: i32) -> Self {
        Self { ore, crystal }
    }

    pub(crate) fn label(self) -> &'static str {
        match self.ore {
            ..4000 => t("匮乏", "Low"),
            4000..8000 => t("标准", "Standard"),
            8000..15000 => t("充足", "High"),
            _ => t("富饶", "Very high"),
        }
    }
}

pub(crate) const STARTING_RESOURCES: [StartingResources; 4] = [
    StartingResources::new(2500, 250),
    StartingResources::new(5000, 500),
    StartingResources::new(10_000, 1000),
    StartingResources::new(20_000, 2000),
];

pub(crate) const STANDARD_STARTING_RESOURCES: usize = 1;

/// What stands on the ground when a match begins. The same for every faction.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub(crate) enum StartupLoadoutMode {
    /// A command center, two workers and a guard.
    Headquarters,
    /// A base that can build almost everything.
    FullBase,
}

/// Places are relative to the start of a team.
pub(crate) struct Startup {
    pub(crate) structures: &'static [SpawnSpec],
    pub(crate) units: &'static [SpawnSpec],
}

const fn place(id: &'static str, x: f32, z: f32) -> SpawnSpec {
    SpawnSpec { id, offset: (x, z) }
}

const FIRST_UNITS: &[SpawnSpec] = &[
    place("Worker", -4.3, 1.4),
    place("Worker", 4.6, 0.6),
    place("LightRifleInfantry", -1.3, 4.6),
    place("LightRifleInfantry", 2.9, 4.4),
];

const FULL_BASE: &[SpawnSpec] = &[
    place("CommandCenter", 0.0, 0.0),
    place("PowerReactor", -7.2, -4.2),
    place("PowerReactor", -7.4, 1.6),
    place("Refinery", 7.8, -2.4),
    place("Barracks", -0.6, -7.6),
    place("VehicleFactory", 7.8, 5.2),
    place("AircraftFactory", -7.2, 8.2),
    place("RadarUplink", 0.6, 8.0),
];

pub(crate) fn startup_for(loadout: StartupLoadoutMode) -> Startup {
    let structures = match loadout {
        StartupLoadoutMode::Headquarters => &FULL_BASE[..1],
        StartupLoadoutMode::FullBase => FULL_BASE,
    };
    Startup {
        structures,
        units: FIRST_UNITS,
    }
}

/// Where the camera looks when a match begins: at the command center and the ground before it.
pub(crate) fn start_camera_focus(base: Vec3) -> Vec3 {
    base + Vec3::new(0.0, 0.0, 1.5)
}

pub(crate) fn apply_match_setup_settings(
    setup_settings: Res<MatchSetupSettings>,
    mut selected_map: ResMut<SelectedSkirmishMap>,
    mut economies: ResMut<Economies>,
    mut visible_player: ResMut<VisiblePlayer>,
    mut ai_difficulties: ResMut<AiDifficultySettings>,
    mut team_relations: ResMut<TeamRelations>,
    mut active_teams: ResMut<ActiveTeams>,
    mut player_factions: ResMut<PlayerFactions>,
    mut player_color_slots: ResMut<PlayerColorSlots>,
) {
    selected_map.id = setup_settings.map_id;
    for team in player_teams(setup_settings.active_teams.len()) {
        let _ = economies.get_mut(team);
    }
    economies.apply_starting_resources(setup_settings.starting_resources);
    *visible_player = setup_settings.visible_player;
    *ai_difficulties = setup_settings.ai_difficulties.clone();
    *team_relations = setup_settings.team_relations.clone();
    team_relations.ensure_player_count(setup_settings.active_teams.len());
    *active_teams = ActiveTeams(setup_settings.active_teams.clone());
    *player_factions = PlayerFactions(setup_settings.player_factions.clone());
    *player_color_slots = PlayerColorSlots(setup_settings.player_color_slots.clone());
}

/// Puts everything on the ground.
pub(crate) fn setup(
    mut commands: Commands,
    mut next_id: ResMut<NextSpawnId>,
    mut match_state: ResMut<MatchState>,
    selected_map: Res<SelectedSkirmishMap>,
    setup_settings: Res<MatchSetupSettings>,
) {
    let map = selected_map.definition();
    let bounds = MapBounds::from_map(map);
    let terrain = TerrainField::of(map);
    let visible_team = setup_settings.visible_player.team;
    for team in player_teams(setup_settings.active_teams.len())
        .filter(|team| setup_settings.team_active(*team))
    {
        let base = team_start_position_for_spawn_slot(map, setup_settings.player_spawn_slot(team));
        setup_team(
            &mut commands,
            &mut next_id,
            &terrain,
            bounds,
            team,
            setup_settings.player_faction(team),
            visible_team,
            base,
            setup_settings.startup_loadout,
        );
        let army = startup_for(setup_settings.startup_loadout).units;
        match_state.welcome(team, army.len());
    }
    setup_resource_nodes(&mut commands, &mut next_id, map);
    setup_supply_crates(&mut commands, &mut next_id, map);
    for spawn in map.neutral_tech {
        spawn_structure(
            &mut commands,
            &mut next_id,
            spawn.id,
            Team::Neutral,
            None,
            map_local_to_world(map, spawn.position),
            GATE_YAW,
            visible_team,
        );
    }
    commands.insert_resource(bounds);
    commands.insert_resource(terrain);
    commands.insert_resource(FogOfWar::default());
}

/// Nothing of the last match may reach into the next one.
pub(crate) fn begin_match_from_setup(
    mut commands: Commands,
    mut match_flow: ResMut<MatchFlow>,
    mut camera_state: ResMut<RtsCamera>,
    selected_map: Res<SelectedSkirmishMap>,
    setup_settings: Res<MatchSetupSettings>,
) {
    match_flow.active = true;
    let slot = setup_settings.player_spawn_slot(setup_settings.visible_player.team);
    let base = team_start_position_for_spawn_slot(selected_map.definition(), slot);
    *camera_state = RtsCamera::focused_on(start_camera_focus(base));
    commands.insert_resource(NextSpawnId::default());
    commands.insert_resource(MatchState::default());
    commands.insert_resource(BuildQueue::default());
    commands.insert_resource(SupportCooldowns::default());
    commands.insert_resource(Shots::default());
    commands.insert_resource(KillCredits::default());
    commands.insert_resource(CommandMode::default());
    commands.insert_resource(UnitGroups::default());
    commands.insert_resource(TabSubgroupState::default());
    commands.insert_resource(CameraBookmarks::default());
    commands.insert_resource(MatchMenuState::default());
    commands.insert_resource(BattleLog::default());
}
