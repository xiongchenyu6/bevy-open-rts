//! The campaign: missions on top of a normal match.
//!
//! A mission is an entry of [`CAMPAIGN_MISSIONS`]: a map, two sides, what it takes to win, and
//! what happens when. Everything else is the match as it always is.

use crate::*;

/// The same in Chinese and in English.
type Words = (&'static str, &'static str);

#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) enum MissionVictory {
    Annihilation,
    Headquarters,
    /// Hold out for so many seconds.
    SurviveFor(f32),
}

impl MissionVictory {
    /// The rule of the match below the mission.
    fn condition(self) -> VictoryCondition {
        match self {
            Self::Headquarters => VictoryCondition::Headquarters,
            Self::Annihilation | Self::SurviveFor(_) => VictoryCondition::Annihilation,
        }
    }
}

#[derive(Clone, Copy)]
pub(crate) enum MissionAction {
    Say(Words),
    /// A group appears. With a goal it goes there and fights on its way.
    Group {
        team: usize,
        units: &'static [(Id, usize)],
        at: (f32, f32),
        to: Option<(f32, f32)>,
    },
    /// Ore and crystal for the player.
    Supplies(i32, i32),
}

#[derive(Clone, Copy)]
pub(crate) struct MissionTrigger {
    pub(crate) at_sec: f32,
    pub(crate) action: MissionAction,
}

const fn say(at_sec: f32, zh: &'static str, en: &'static str) -> MissionTrigger {
    MissionTrigger {
        at_sec,
        action: MissionAction::Say((zh, en)),
    }
}

const fn supplies(at_sec: f32, ore: i32, crystal: i32) -> MissionTrigger {
    MissionTrigger {
        at_sec,
        action: MissionAction::Supplies(ore, crystal),
    }
}

/// An attack of the enemy.
const fn wave(
    at_sec: f32,
    units: &'static [(Id, usize)],
    at: (f32, f32),
    to: (f32, f32),
) -> MissionTrigger {
    MissionTrigger {
        at_sec,
        action: MissionAction::Group {
            team: 1,
            units,
            at,
            to: Some(to),
        },
    }
}

/// Help for the player.
const fn help(at_sec: f32, units: &'static [(Id, usize)], at: (f32, f32)) -> MissionTrigger {
    MissionTrigger {
        at_sec,
        action: MissionAction::Group {
            team: 0,
            units,
            at,
            to: None,
        },
    }
}

#[derive(Clone, Copy)]
pub(crate) struct MissionDef {
    /// Names the mission in progress and in saved games, wherever it stands in the list.
    pub(crate) id: Id,
    name: Words,
    briefing: Words,
    pub(crate) map_id: Id,
    /// Where the player and the enemy start.
    pub(crate) spawn_slots: [usize; 2],
    pub(crate) player_faction: SkirmishFaction,
    pub(crate) enemy_faction: SkirmishFaction,
    pub(crate) enemy_difficulty: AiDifficulty,
    pub(crate) starting_resources: StartingResources,
    pub(crate) victory: MissionVictory,
    pub(crate) triggers: &'static [MissionTrigger],
    /// The picture of the briefing, in the assets.
    pub(crate) art: &'static str,
}

impl MissionDef {
    pub(crate) fn name(&self) -> &'static str {
        t(self.name.0, self.name.1)
    }

    pub(crate) fn briefing(&self) -> &'static str {
        t(self.briefing.0, self.briefing.1)
    }

    /// What to do, in one line.
    pub(crate) fn objective(&self) -> &'static str {
        match self.victory {
            MissionVictory::SurviveFor(_) => t("守住基地", "Hold your base"),
            victory => victory.condition().goal(),
        }
    }
}

pub(crate) const CAMPAIGN_MISSIONS: &[MissionDef] = &[
    MissionDef {
        id: "hold_the_line",
        name: ("站稳脚跟", "Hold the Line"),
        briefing: (
            "敌军将分波穿过峡谷进攻。建立防线，坚守基地 6 分钟，等待援军。",
            "The enemy will come through the canyon in waves. Dig in and hold the base for six \
             minutes until relief arrives.",
        ),
        map_id: "canyon_pass",
        spawn_slots: [0, 1],
        player_faction: SkirmishFaction::Alliance,
        enemy_faction: SkirmishFaction::Demon,
        enemy_difficulty: AiDifficulty::Beginner,
        starting_resources: StartingResources::new(6000, 600),
        victory: MissionVictory::SurviveFor(360.0),
        triggers: &[
            say(
                5.0,
                "指挥部：敌军正在集结，构筑防线！",
                "Command: they're massing out there. Dig in!",
            ),
            wave(
                90.0,
                &[("LightRifleInfantry", 4)],
                (12.0, -19.0),
                (-39.0, 18.0),
            ),
            supplies(150.0, 1500, 200),
            wave(
                170.0,
                &[("LightRifleInfantry", 4), ("RocketInfantry", 2)],
                (30.0, 12.0),
                (-39.0, 18.0),
            ),
            wave(
                250.0,
                &[("FlameAssaultBuggy", 3), ("LightRifleInfantry", 4)],
                (12.0, -19.0),
                (-39.0, 18.0),
            ),
            say(
                310.0,
                "指挥部：装甲部队正在逼近！",
                "Command: enemy armor inbound!",
            ),
            wave(
                320.0,
                &[("Tank", 3), ("GrenadierTrooper", 4)],
                (38.0, 8.0),
                (-39.0, 18.0),
            ),
        ],
        art: "campaign/mission_01.jpg",
    },
    MissionDef {
        id: "strike_the_outpost",
        name: ("摧毁前哨", "Strike the Outpost"),
        briefing: (
            "摧毁敌方指挥中心即告胜利。敌军守备薄弱，趁其立足未稳出击。",
            "Destroy the enemy command center. Its garrison is still thin, so strike before they dig in.",
        ),
        map_id: "crossfire",
        spawn_slots: [0, 1],
        player_faction: SkirmishFaction::Alliance,
        enemy_faction: SkirmishFaction::Chaos,
        enemy_difficulty: AiDifficulty::Easy,
        starting_resources: StartingResources::new(6000, 600),
        victory: MissionVictory::Headquarters,
        triggers: &[
            say(
                5.0,
                "指挥部：侦察显示敌方指挥中心防御薄弱，速战速决！",
                "Command: their base is lightly defended. Hit them fast!",
            ),
            say(
                148.0,
                "指挥部：两辆坦克已抵达。",
                "Command: two tanks have arrived to support you.",
            ),
            help(150.0, &[("Tank", 2)], (-27.0, -27.0)),
        ],
        art: "campaign/mission_02.jpg",
    },
    MissionDef {
        id: "canyon_siege",
        name: ("峡谷合围", "Canyon Siege"),
        briefing: (
            "突破环形谷地中的包围。控制中央矿区，摧毁所有敌方建筑。",
            "Break the siege of Ring Valley. Seize the ore fields in the center, then destroy every \
             enemy building.",
        ),
        map_id: "ring_valley",
        spawn_slots: [0, 1],
        player_faction: SkirmishFaction::Alliance,
        enemy_faction: SkirmishFaction::Demon,
        enemy_difficulty: AiDifficulty::Normal,
        starting_resources: StartingResources::new(6000, 600),
        victory: MissionVictory::Annihilation,
        triggers: &[
            say(
                5.0,
                "指挥部：控制中央矿区者控制战局。",
                "Command: whoever holds the center holds the valley.",
            ),
            say(
                240.0,
                "指挥部：增援已抵达西侧入口！",
                "Command: reinforcements have arrived at the west entrance!",
            ),
            help(241.0, &[("Tank", 3), ("RocketInfantry", 4)], (-42.0, -12.0)),
        ],
        art: "campaign/mission_03.jpg",
    },
    MissionDef {
        id: "highland_bastion_stand",
        name: ("高地堡垒", "Highland Bastion"),
        briefing: (
            "敌军将分波强攻高地。据守 7 分钟，补给会在中途抵达。",
            "The enemy will storm the highlands in waves. Hold out for seven minutes. A supply \
             drop is on its way.",
        ),
        map_id: "highland_bastion",
        spawn_slots: [0, 1],
        player_faction: SkirmishFaction::Alliance,
        enemy_faction: SkirmishFaction::Demon,
        enemy_difficulty: AiDifficulty::Easy,
        starting_resources: StartingResources::new(5000, 500),
        victory: MissionVictory::SurviveFor(420.0),
        triggers: &[
            say(
                5.0,
                "指挥部：河上只有三处浅滩，把守住它们！",
                "Command: the river can only be crossed at three fords. Guard them!",
            ),
            wave(
                80.0,
                &[("LightRifleInfantry", 5)],
                (10.0, 0.0),
                (-34.0, 1.0),
            ),
            wave(
                160.0,
                &[("GrenadierTrooper", 4), ("FlameAssaultBuggy", 2)],
                (10.0, -24.0),
                (-34.0, 1.0),
            ),
            say(
                200.0,
                "指挥部：补给已送达。",
                "Command: supplies delivered.",
            ),
            supplies(200.0, 2000, 400),
            wave(
                250.0,
                &[("Tank", 3), ("RocketInfantry", 4)],
                (15.0, 19.0),
                (-34.0, 1.0),
            ),
            wave(
                340.0,
                &[("HammerSiegeTank", 2), ("Tank", 3), ("GrenadierTrooper", 4)],
                (10.0, 0.0),
                (-34.0, 1.0),
            ),
        ],
        art: "campaign/mission_04.jpg",
    },
    MissionDef {
        id: "twin_front",
        name: ("两线鏖战", "Twin Front"),
        briefing: (
            "敌军主力盘踞对角，两翼另有伏兵。摧毁所有敌方建筑。",
            "Their main force holds the far corner, with more troops hidden on both flanks. \
             Destroy every enemy building.",
        ),
        map_id: "four_corners",
        spawn_slots: [0, 2],
        player_faction: SkirmishFaction::Alliance,
        enemy_faction: SkirmishFaction::Chaos,
        enemy_difficulty: AiDifficulty::Normal,
        starting_resources: StartingResources::new(6000, 800),
        victory: MissionVictory::Annihilation,
        triggers: &[
            say(5.0, "指挥部：提防两翼突袭！", "Command: watch both flanks!"),
            wave(
                110.0,
                &[("LightRifleInfantry", 4), ("MirageScoutTank", 2)],
                (-37.0, 37.0),
                (-37.0, -37.0),
            ),
            say(
                225.0,
                "指挥部：东北角装甲集群正在逼近！",
                "Command: enemy armor closing in from the northeast!",
            ),
            wave(
                230.0,
                &[("Tank", 3), ("MirageScoutTank", 2)],
                (37.0, -37.0),
                (-37.0, -37.0),
            ),
            say(
                330.0,
                "指挥部：友军装甲连抵达战场，转守为攻！",
                "Command: friendly armor has arrived. Go on the offensive!",
            ),
            help(331.0, &[("Tank", 4), ("RocketInfantry", 4)], (-32.0, -27.0)),
        ],
        art: "campaign/mission_05.jpg",
    },
    MissionDef {
        id: "thunder_decapitation",
        name: ("雷霆斩首", "Thunderbolt"),
        briefing: (
            "补给线被切断。以现有储备直取敌方指挥中心，后勤纵队正在赶来。",
            "Your supply line has been cut. Take out their command center with what you have. A \
             supply column is fighting its way through to you.",
        ),
        map_id: "tech_divide",
        spawn_slots: [0, 1],
        player_faction: SkirmishFaction::Alliance,
        enemy_faction: SkirmishFaction::Demon,
        enemy_difficulty: AiDifficulty::Hard,
        starting_resources: StartingResources::new(3000, 200),
        victory: MissionVictory::Headquarters,
        triggers: &[
            say(
                5.0,
                "指挥部：储备见底，摧毁敌指挥中心即告胜利。",
                "Command: we're running on fumes. Take out their command center and this is over.",
            ),
            say(
                120.0,
                "指挥部：后勤纵队突破封锁，物资已送达！",
                "Command: the supply column broke through!",
            ),
            supplies(121.0, 4000, 800),
            say(
                300.0,
                "指挥部：最后一批装甲增援已就位，发起总攻！",
                "Command: the last of our armor is in position. All-out attack!",
            ),
            help(
                301.0,
                &[("Tank", 4), ("RailgunTank", 1), ("RocketInfantry", 4)],
                (-46.0, -43.0),
            ),
        ],
        art: "campaign/mission_06.jpg",
    },
];

/// The mission that is being played, in [`CAMPAIGN_MISSIONS`].
#[derive(Resource, Default)]
pub(crate) struct ActiveMission(pub(crate) Option<usize>);

impl ActiveMission {
    pub(crate) fn def(&self) -> Option<&'static MissionDef> {
        self.0.and_then(mission_by_index)
    }

    /// Whether only the clock ends this battle.
    pub(crate) fn is_about_time(&self) -> bool {
        let mission = self.def();
        mission.is_some_and(|mission| matches!(mission.victory, MissionVictory::SurviveFor(_)))
    }
}

/// Which triggers have happened.
#[derive(Resource, Default)]
pub(crate) struct MissionTriggerState {
    pub(crate) fired: Vec<bool>,
}

pub(crate) fn reset_mission_triggers(mut state: ResMut<MissionTriggerState>) {
    *state = MissionTriggerState::default();
}

/// Places in missions are metres from the centre of the map, x to the east and y to the south.
fn battlefield_point(point: (f32, f32)) -> Vec3 {
    Vec3::new(point.0, 0.0, point.1)
}

pub(crate) fn mission_by_index(index: usize) -> Option<&'static MissionDef> {
    CAMPAIGN_MISSIONS.get(index)
}

/// The player is the first team, the enemy the second.
pub(crate) fn match_settings_for_mission(mission: &MissionDef) -> MatchSetupSettings {
    let controllers = vec![
        SkirmishPlayerController::Human,
        SkirmishPlayerController::Ai(mission.enemy_difficulty),
    ];
    let active_teams = vec![true, true];
    MatchSetupSettings {
        map_id: mission.map_id,
        starting_resources: mission.starting_resources,
        visible_player: VisiblePlayer::per_player(Team::Player(0)),
        ai_difficulties: skirmish_ai_difficulties_from_controllers(&controllers),
        team_relations: skirmish_team_relations_from_team_ids(&active_teams, &[0, 1]),
        startup_loadout: StartupLoadoutMode::Headquarters,
        victory_condition: mission.victory.condition(),
        active_teams,
        player_factions: vec![mission.player_faction, mission.enemy_faction],
        player_color_slots: vec![0, 1],
        player_controllers: controllers,
        player_spawn_slots: mission.spawn_slots.to_vec(),
    }
}

/// Lets happen what is due.
pub(crate) fn run_mission_triggers(
    mut commands: Commands,
    active: Res<ActiveMission>,
    mut match_state: ResMut<MatchState>,
    grid: Res<NavGrid>,
    factions: Res<PlayerFactions>,
    visible_player: Res<VisiblePlayer>,
    mut state: ResMut<MissionTriggerState>,
    mut next_id: ResMut<NextSpawnId>,
    mut economies: ResMut<Economies>,
    mut battle_log: ResMut<BattleLog>,
    mut cues: MessageWriter<Cue>,
) {
    let Some(mission) = active.def() else {
        return;
    };
    state.fired.resize(mission.triggers.len(), false);
    for (trigger, fired) in mission.triggers.iter().zip(&mut state.fired) {
        if *fired || match_state.clock < trigger.at_sec {
            continue;
        }
        *fired = true;
        match trigger.action {
            MissionAction::Say((zh, en)) => {
                battle_log.say(Tone::Plain, t(zh, en), None);
                cues.write(Cue::Sound(Sound::Message));
            }
            MissionAction::Group {
                team,
                units,
                at,
                to,
            } => {
                let place = battlefield_point(at);
                let units = units
                    .iter()
                    .flat_map(|(id, count)| std::iter::repeat_n(*id, *count));
                let team = Team::Player(team);
                let group = spawn_group(
                    &mut commands,
                    &mut next_id,
                    &grid,
                    place,
                    team,
                    factions.slot_faction(team),
                    visible_player.team,
                    &units.collect::<Vec<_>>(),
                );
                match_state.welcome(team, group.len());
                for unit in to.iter().flat_map(|_| &group) {
                    let goal = battlefield_point(to.unwrap_or(at));
                    issue_unit_order(&mut commands, *unit, UnitQueuedOrder::AttackMove(goal));
                }
                if team == visible_player.team {
                    let text = t("增援抵达", "Reinforcements have arrived");
                    battle_log.say(Tone::Good, text, Some(place));
                    cues.write(Cue::Sound(Sound::Ready));
                } else {
                    let text = t("敌军来袭", "Enemy wave incoming");
                    battle_log.say(Tone::Alarm, text, Some(place));
                    cues.write(Cue::Sound(Sound::Alert));
                }
            }
            MissionAction::Supplies(ore, crystal) => {
                let economy = economies.get_mut(visible_player.team);
                economy.ore += ore;
                economy.crystal += crystal;
                battle_log.say(Tone::Good, t("补给送达", "Supplies delivered"), None);
                cues.write(Cue::Sound(Sound::Crate));
            }
        }
    }
}

/// Holding out long enough wins.
pub(crate) fn check_mission_victory(
    active: Res<ActiveMission>,
    mut match_state: ResMut<MatchState>,
) {
    let mission = active.def().filter(|_| match_state.is_running());
    let left = mission.and_then(|mission| mission_survive_remaining(mission, &match_state));
    if left == Some(0.0) {
        match_state.decide(MatchPhase::HumanVictory, t("坚守成功", "You held the line"));
    }
}

/// Seconds that the player still has to hold out.
pub(crate) fn mission_survive_remaining(
    mission: &MissionDef,
    match_state: &MatchState,
) -> Option<f32> {
    match mission.victory {
        MissionVictory::SurviveFor(seconds) => Some((seconds - match_state.clock).max(0.0)),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testing::*;

    fn start(index: usize) -> Battle {
        let mut battle = Battle::start(match_settings_for_mission(&CAMPAIGN_MISSIONS[index]));
        battle.app.world_mut().resource_mut::<ActiveMission>().0 = Some(index);
        battle
    }

    fn set_clock(battle: &mut Battle, seconds: f32) {
        battle.app.world_mut().resource_mut::<MatchState>().clock = seconds;
        battle.run(0.2);
    }

    fn outcome(battle: &Battle) -> MatchPhase {
        battle.resource::<MatchState>().outcome()
    }

    fn remove(battle: &mut Battle, team: Team, is_gone: impl Fn(Option<&Unit>) -> bool) {
        let world = battle.app.world_mut();
        let mut bodies = world.query_filtered::<(Entity, &Team, Option<&Unit>), With<Health>>();
        let gone = bodies
            .iter(world)
            .filter(|(_, owner, unit)| **owner == team && is_gone(*unit));
        for entity in gone.map(|item| item.0).collect::<Vec<_>>() {
            world.despawn(entity);
        }
        battle.run(0.1);
    }

    fn groups(mission: &MissionDef) -> impl Iterator<Item = (usize, &[(Id, usize)], Vec3, Vec3)> {
        mission
            .triggers
            .iter()
            .filter_map(|trigger| match trigger.action {
                MissionAction::Group {
                    team,
                    units,
                    at,
                    to,
                } => Some((
                    team,
                    units,
                    battlefield_point(at),
                    battlefield_point(to.unwrap_or(at)),
                )),
                _ => None,
            })
    }

    #[test]
    fn every_mission_names_things_that_exist() {
        for mission in CAMPAIGN_MISSIONS {
            assert!(
                match_settings_for_mission(mission).is_sound(),
                "{}",
                mission.id
            );
            assert!(skirmish_map(mission.map_id).is_some(), "{}", mission.id);
            for (_, units, ..) in groups(mission) {
                for (id, _) in units {
                    assert!(registry::entity(id).is_some(), "{}: {id}", mission.id);
                }
            }
        }
    }

    #[test]
    fn every_group_can_get_to_where_it_is_sent() {
        for mission in CAMPAIGN_MISSIONS {
            let map = skirmish_map(mission.map_id).unwrap();
            let field = TerrainField::of(map);
            let mut grid = NavGrid::default();
            grid.rebuild(MapBounds::from_map(map), &field, &[]);
            let home = team_start_position_for_spawn_slot(map, mission.spawn_slots[0]);
            for (team, units, at, to) in groups(mission) {
                assert!(field.ground_at(at).is_passable(), "{}: {at}", mission.id);
                for (id, _) in units {
                    let radius = registry::entity(id).unwrap().radius;
                    let room = grid.room_at(at.xz());
                    assert!(
                        grid.connects(at, home, radius),
                        "{}: {id} from {at}, where the next wall is {room} m away",
                        mission.id
                    );
                    assert!(
                        team == 0 || grid.connects(at, to, radius),
                        "{}: {to}",
                        mission.id
                    );
                }
            }
        }
    }

    #[test]
    fn a_wave_comes_when_it_is_due_and_marches_to_the_base() {
        let mut battle = start(0);
        set_clock(&mut battle, 89.0);
        let before = battle.all(THEM, "LightRifleInfantry").len();
        set_clock(&mut battle, 91.0);
        let wave = battle.all(THEM, "LightRifleInfantry");
        assert_eq!(wave.len(), before + 4);
        let goal = battlefield_point((-39.0, 18.0));
        let marching = wave
            .iter()
            .filter(|unit| battle.get::<AttackMoveOrder>(**unit).is_some())
            .copied()
            .collect::<Vec<_>>();
        assert_eq!(marching.len(), 4);
        let far = xz_distance(battle.place(marching[0]), goal);
        battle.run(8.0);
        assert!(xz_distance(battle.place(marching[0]), goal) < far - 10.0);
    }

    /// Otherwise a side has lost more units than it had in the table at the end.
    #[test]
    fn every_unit_of_a_mission_is_counted_when_it_comes() {
        for (index, mission) in CAMPAIGN_MISSIONS.iter().enumerate() {
            let mut battle = start(index);
            for trigger in mission.triggers {
                set_clock(&mut battle, trigger.at_sec);
            }
            battle.run(10.0);
            let world = battle.app.world_mut();
            let mut units = world.query_filtered::<&Team, With<Unit>>();
            for team in [US, THEM] {
                let there = units.iter(world).filter(|owner| **owner == team).count() as u32;
                let mut state = world.resource_mut::<MatchState>();
                let tally = *state.tally_mut(team).unwrap();
                assert_eq!(
                    tally.units_made + tally.units_sent,
                    there + tally.units_lost,
                    "{}, {team:?}: {tally:?}",
                    mission.id
                );
            }
        }
    }

    #[test]
    fn holding_out_wins_only_when_the_time_is_up() {
        let mut battle = start(0);
        remove(&mut battle, THEM, |_| true);
        set_clock(&mut battle, 359.0);
        assert_eq!(outcome(&battle), MatchPhase::Running);
        set_clock(&mut battle, 360.0);
        assert_eq!(outcome(&battle), MatchPhase::HumanVictory);
    }

    #[test]
    fn a_lost_base_ends_every_mission() {
        for index in 0..CAMPAIGN_MISSIONS.len() {
            let mut battle = start(index);
            remove(&mut battle, US, |_| true);
            assert_eq!(
                outcome(&battle),
                MatchPhase::HumanDefeat,
                "{}",
                CAMPAIGN_MISSIONS[index].id
            );
        }
    }

    #[test]
    fn where_everything_has_to_fall_the_last_building_counts() {
        let mut battle = start(2);
        battle.building("Barracks", THEM, at(0.0, 0.0));
        let home = battle.all(THEM, "CommandCenter")[0];
        battle.app.world_mut().despawn(home);
        battle.run(0.1);
        assert_eq!(outcome(&battle), MatchPhase::Running);
        remove(&mut battle, THEM, |unit| unit.is_none());
        assert_eq!(outcome(&battle), MatchPhase::HumanVictory);
    }

    #[test]
    fn where_the_headquarters_counts_nothing_else_does() {
        let mut battle = start(1);
        let home = battle.all(THEM, "CommandCenter")[0];
        battle.app.world_mut().despawn(home);
        battle.run(0.1);
        assert_eq!(outcome(&battle), MatchPhase::HumanVictory);
    }
}
