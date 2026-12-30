//! The first battle of a new player: one small task after the other, until a base stands and an
//! army marches. What has to be pressed next has a ring around it.

use super::*;

/// Soldiers that make a first army. Two are there from the start.
const FIRST_ARMY: usize = 5;
/// Metres that the view has to move to be noticed.
const LOOK_M: f32 = 7.0;
/// The last words stay for this long.
const LAST_SECONDS: f32 = 14.0;

/// What wins the battle. The steps lead there.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Aim {
    /// Time wins it. Who marches out only loses the army.
    Hold,
    Destroy(VictoryCondition),
}

/// So many units, among them tanks and vehicles against aircraft.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Company {
    units: usize,
    tanks: usize,
    flak: usize,
}

impl Aim {
    fn of(mission: &ActiveMission, settings: &MatchSetupSettings) -> Self {
        if mission.is_about_time() {
            Self::Hold
        } else {
            Self::Destroy(settings.victory_condition)
        }
    }

    fn steps(self) -> &'static [Step] {
        use Step::*;
        match self {
            Self::Hold => &[
                Look, Worker, Power, Refinery, Barracks, Soldiers, March, Turret, Works, Company,
                Win,
            ],
            Self::Destroy(_) => &[
                Look, Worker, Power, Refinery, Barracks, Soldiers, March, Works, Company, Win,
            ],
        }
    }

    /// What it takes to beat the last wave, or a base.
    fn company(self) -> Company {
        match self {
            Self::Hold => Company {
                units: 12,
                tanks: 3,
                flak: 0,
            },
            Self::Destroy(_) => Company {
                units: 16,
                tanks: 4,
                flak: 2,
            },
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Step {
    Look,
    Worker,
    Power,
    Refinery,
    Barracks,
    Soldiers,
    March,
    Turret,
    Works,
    Company,
    Win,
}

impl Step {
    /// The building that this step is about.
    fn building(self) -> Option<registry::Id> {
        match self {
            Self::Power => Some("PowerReactor"),
            Self::Refinery => Some("Refinery"),
            Self::Barracks => Some("Barracks"),
            Self::Turret => Some("AntiGroundTurret"),
            Self::Works => Some("VehicleFactory"),
            _ => None,
        }
    }

    fn is_done(self, scene: &Scene) -> bool {
        match self {
            Self::Look => scene.has_looked || scene.is_resumed,
            Self::Worker => scene.has_worker_in_hand || scene.buildings.len() > 1,
            Self::Power | Self::Refinery | Self::Barracks | Self::Turret | Self::Works => self
                .building()
                .is_some_and(|id| scene.buildings.contains(&id)),
            Self::Soldiers => scene.fighters >= FIRST_ARMY,
            Self::March => scene.has_marched || scene.is_resumed,
            Self::Company => scene.company() == scene.wanted.units,
            Self::Win => scene.has_read,
        }
    }

    fn title(self, aim: Aim, faction: Option<SkirmishFaction>) -> String {
        let build = |id| format!("{}{}", t("建造", "Build the "), entity_name(id, faction));
        match self {
            Self::Look => t("观察战场", "Look around").into(),
            Self::Worker => t("选择工程车", "Select a worker").into(),
            Self::Power => build("PowerReactor"),
            Self::Refinery => build("Refinery"),
            Self::Barracks => build("Barracks"),
            Self::Soldiers => t("训练三名士兵", "Train three soldiers").into(),
            Self::March if aim == Aim::Hold => t("进入阵地", "Take up position").into(),
            Self::March => t("出发", "Send them out").into(),
            Self::Turret => build("AntiGroundTurret"),
            Self::Works => build("VehicleFactory"),
            Self::Company if aim == Aim::Hold => t("加强防守", "Strengthen the defense").into(),
            Self::Company => t("组建十六个单位的部队", "Raise a force of sixteen").into(),
            Self::Win => match aim {
                Aim::Hold => t("守住基地", "Hold your base").into(),
                Aim::Destroy(rule) => rule.goal().into(),
            },
        }
    }

    fn text(self, aim: Aim, is_finger: bool, faction: Option<SkirmishFaction>) -> String {
        let told = match (self, is_finger) {
            (Self::March, false) if aim == Aim::Hold => t(
                "按 F2 选择全部部队，右键点击基地前方敌人会来的方向。",
                "Press F2 to select the whole army, then right-click in front of your base, on the side where the enemy will come.",
            ),
            (Self::March, true) if aim == Aim::Hold => t(
                "用上方的按钮选择全部部队，再点击基地前方敌人会来的方向。",
                "Select the whole army with the button at the top, then tap in front of your base, on the side where the enemy will come.",
            ),
            (Self::Works, _) if aim == Aim::Hold => t(
                "坦克能挡住步兵挡不住的敌人。缺电时再建一座发电站。",
                "Tanks stop what infantry cannot. If power runs low, add another power plant.",
            ),
            (Self::Company, _) if aim == Aim::Hold => t(
                "十二个单位，其中三辆坦克：最后一波敌人会带着装甲部队来。",
                "Twelve units, three of them tanks: the last wave comes with armor.",
            ),
            (Self::Win, _) if aim == Aim::Hold => t(
                "时间一到，基地还在，你就赢了。不需要进攻，让部队留在基地。",
                "When the time is up and your base still stands, you have won. There is no need to attack: keep your units at the base.",
            ),
            (Self::Turret, _) => t(
                "打开右下角的防御页，把炮塔放在敌人会来的方向。它需要电力。",
                "Open Defenses at the lower right and place it on the side where the enemy will come. It needs power.",
            ),
            (Self::Look, false) => t(
                "把指针推向屏幕边缘或按方向键。滚轮缩放。",
                "Move the pointer to the edge of the screen or use the arrow keys. Zoom with the wheel.",
            ),
            (Self::Look, true) => t(
                "用一根手指拖动战场，两指缩放。",
                "Drag the ground with one finger. Pinch to zoom.",
            ),
            (Self::Worker, _) => t(
                "工程车采矿，也负责建造。点选一辆，或使用上方的按钮。",
                "Workers gather ore and put up buildings. Select one, or use the button at the top.",
            ),
            (Self::Power, _) => t(
                "打开右下角的建筑页，选择它，再放在轮廓显示为蓝色的地方。",
                "Open Buildings at the lower right, choose it, and place it where the outline is blue.",
            ),
            (Self::Refinery, _) => t(
                "尽量靠近矿脉。它自带一辆工程车。",
                "Place it close to the ore to keep trips short. It comes with a worker of its own.",
            ),
            (Self::Barracks, _) => t("这里训练步兵。", "This is where infantry is trained."),
            (Self::Soldiers, _) => t(
                "选择完工的兵营，用右下角的按钮训练士兵。",
                "Select the finished barracks, then train them with the buttons at the lower right.",
            ),
            (Self::March, false) => t(
                "按 F2 选择全部部队，右键点击目的地。",
                "Press F2 to select the whole army, then right-click where they should go.",
            ),
            (Self::March, true) => t(
                "用上方的按钮选择全部部队，再点击目的地。",
                "Select the whole army with the button at the top, then tap where they should go.",
            ),
            (Self::Works, _) => t(
                "步兵攻不下基地，坦克可以。缺电时再建一座发电站。",
                "Infantry alone cannot take a base. Tanks can. If power runs low, add another power plant.",
            ),
            (Self::Company, _) => {
                let flak = flak_name(faction);
                let text = t(
                    "至少四辆坦克，以及两辆对付飞机的{}。兵力太少的进攻会全军覆没。",
                    "At least four tanks, plus two {}s against aircraft. A smaller force will not survive the enemy base.",
                );
                return text.replace("{}", flak);
            }
            (Self::Win, false) => t(
                "按 F2 选择全部部队，再按 Q，然后在小地图上点击敌方基地。部队会攻击途中的一切。",
                "Press F2, then Q, and click the far end of the minimap. They fight everything on the way.",
            ),
            (Self::Win, true) => t(
                "选择全部部队，点击攻击移动，再点击小地图的另一端。部队会攻击途中的一切。",
                "Select the army, tap Attack-move, then the far end of the minimap. They fight everything on the way.",
            ),
        };
        told.into()
    }

    /// What has to be pressed, the most direct way first.
    fn way(self, lacking: Option<Id>) -> Vec<HudAct> {
        let page = if self == Self::Turret {
            card::Page::Defences
        } else {
            card::Page::Buildings
        };
        match self {
            Self::Power | Self::Refinery | Self::Barracks | Self::Turret | Self::Works => self
                .building()
                .map(HudAct::Build)
                .into_iter()
                .chain([HudAct::Turn(page)])
                .collect(),
            Self::Worker => vec![HudAct::IdleWorker],
            Self::Soldiers => vec![HudAct::Train("LightRifleInfantry")],
            Self::March => vec![HudAct::Army],
            Self::Company => vec![HudAct::Train(lacking.unwrap_or("RocketInfantry"))],
            _ => Vec::new(),
        }
    }
}

/// What the faction calls its vehicle against aircraft.
fn flak_name(faction: Option<SkirmishFaction>) -> &'static str {
    let flak = faction.and_then(|faction| answer_to(registry::Armour::Air, faction));
    entity_name(flak.unwrap_or("FlakHoverTank"), faction)
}

/// What has happened so far, as far as the steps go by it.
struct Scene {
    wanted: Company,
    /// The battle was going on before: it comes out of a save.
    is_resumed: bool,
    has_looked: bool,
    has_worker_in_hand: bool,
    buildings: Vec<registry::Id>,
    fighters: usize,
    tanks: usize,
    flak: usize,
    /// The vehicle against aircraft of the own faction.
    flak_id: Option<Id>,
    has_marched: bool,
    has_read: bool,
}

impl Scene {
    fn of(wanted: Company) -> Self {
        Self {
            wanted,
            is_resumed: false,
            has_looked: false,
            has_worker_in_hand: false,
            buildings: Vec::new(),
            fighters: 0,
            tanks: 0,
            flak: 0,
            flak_id: None,
            has_marched: false,
            has_read: false,
        }
    }

    /// How much of the company stands. Others do not make up for a kind that is lacking.
    fn company(&self) -> usize {
        let Company { units, tanks, flak } = self.wanted;
        let flak = self.flak_id.map_or(0, |_| flak.saturating_sub(self.flak));
        let lacking = tanks.saturating_sub(self.tanks) + flak;
        self.fighters.min(units - lacking)
    }

    /// The vehicle that the company needs next.
    fn lacking(&self) -> Option<Id> {
        if self.tanks < self.wanted.tanks {
            Some("Tank")
        } else {
            self.flak_id.filter(|_| self.flak < self.wanted.flak)
        }
    }
}

#[derive(Resource, Default)]
pub(super) struct Guide {
    step: usize,
    /// Where the view was when the battle came up, and whether it had been going on before.
    start: Option<(Vec3, bool)>,
    seconds: f32,
    lacking: Option<Id>,
    company: usize,
}

/// The step as it is shown.
#[derive(Clone, Debug, PartialEq)]
pub(super) struct Task {
    aim: Aim,
    step: Step,
    /// How much of the company stands.
    company: Option<usize>,
    is_finger: bool,
    faction: Option<SkirmishFaction>,
}

type ThingItem<'a> = (
    &'a Team,
    Option<&'a Unit>,
    Option<&'a Structure>,
    Has<Weapon>,
    Has<Selected>,
);

impl Guide {
    /// The step to show. There is none while the battle waits for the player to begin.
    fn step(&self, aim: Aim, preferences: &Preferences, pause: TacticalPause) -> Option<Step> {
        let is_wanted = preferences.first_steps && pause != TacticalPause::BeforeTheStart;
        aim.steps().get(self.step).copied().filter(|_| is_wanted)
    }
}

fn begin(mut guide: ResMut<Guide>) {
    *guide = Guide::default();
}

#[allow(clippy::too_many_arguments)]
fn go_on(
    time: Res<Time<Real>>,
    visible: Res<VisiblePlayer>,
    camera: Res<RtsCamera>,
    flow: Res<MatchFlow>,
    battle: Res<MatchState>,
    pause: Res<TacticalPause>,
    mission: Res<ActiveMission>,
    settings: Res<MatchSetupSettings>,
    factions: Res<PlayerFactions>,
    mut orders: MessageReader<OrderGiven>,
    mut guide: ResMut<Guide>,
    mut preferences: ResMut<Preferences>,
    things: Query<ThingItem>,
) {
    let has_ordered = orders.read().any(|order| order.mark != OrderMark::Work);
    let aim = Aim::of(&mission, &settings);
    let Some(step) = guide.step(aim, &preferences, *pause) else {
        return;
    };
    if !flow.is_active() {
        return;
    }
    guide.seconds += time.delta_secs();
    let focus = camera.goal.focus;
    let is_resumed = battle.clock > WORTH_KEEPING_SECONDS;
    let (start, is_resumed) = *guide.start.get_or_insert((focus, is_resumed));
    let faction = factions.faction(visible.team);
    let mut scene = Scene {
        is_resumed,
        has_looked: xz_distance(focus, start) > LOOK_M,
        has_read: guide.seconds > LAST_SECONDS,
        flak_id: faction.and_then(|faction| answer_to(registry::Armour::Air, faction)),
        ..Scene::of(aim.company())
    };
    for (_, unit, structure, is_armed, is_selected) in
        things.iter().filter(|(team, ..)| **team == visible.team)
    {
        scene
            .buildings
            .extend(structure.map(|structure| structure.id));
        scene.fighters += usize::from(unit.is_some() && is_armed);
        let id = unit.map(|unit| unit.id);
        scene.tanks += usize::from(id == Some("Tank"));
        scene.flak += usize::from(id.is_some() && id == scene.flak_id);
        scene.has_worker_in_hand |= is_selected && unit.is_some_and(can_unit_collect_resources);
        scene.has_marched |= has_ordered && is_selected && is_armed && unit.is_some();
    }
    let (lacking, company) = (scene.lacking(), scene.company());
    if (guide.lacking, guide.company) != (lacking, company) {
        (guide.lacking, guide.company) = (lacking, company);
    }
    if step.is_done(&scene) {
        guide.step += 1;
        guide.seconds = 0.0;
        if guide.step == aim.steps().len() {
            preferences.first_steps = false;
        }
    }
}

#[allow(clippy::too_many_arguments)]
pub(super) fn show(
    mut commands: Commands,
    guide: Res<Guide>,
    pause: Res<TacticalPause>,
    preferences: Res<Preferences>,
    input: Res<PointerInput>,
    visible: Res<VisiblePlayer>,
    mission: Res<ActiveMission>,
    settings: Res<MatchSetupSettings>,
    factions: Res<PlayerFactions>,
    regions: Query<(Entity, &Region, Option<&Shown<Option<Task>>>)>,
) {
    let Some((place, _, shown)) = regions.iter().find(|item| *item.1 == Region::Guide) else {
        return;
    };
    let aim = Aim::of(&mission, &settings);
    let step = guide.step(aim, &preferences, *pause);
    let task = step.map(|step| Task {
        aim,
        step,
        company: (step == Step::Company).then_some(guide.company),
        is_finger: input.is_finger,
        faction: factions.faction(visible.team),
    });
    redraw(&mut commands, place, shown, task, |parent, task| {
        let Some(task) = task else {
            return;
        };
        let card = Node {
            padding: UiRect::axes(px(12), px(8)),
            ..column(3.0)
        };
        let plate = Plate::new(PlateKind::Panel).lit(true).light(ink::GOLD);
        parent
            .spawn((card, plate, CoversBattlefield))
            .with_children(|card| {
                card.spawn(Node {
                    width: percent(100),
                    ..row(8.0)
                })
                .with_children(|head| {
                    let steps = task.aim.steps();
                    let index = steps.iter().position(|step| *step == task.step);
                    let count = format!("{}/{}", index.unwrap_or(0) + 1, steps.len());
                    head.spawn(words(count, Letters::Strong(14.0), ink::GOLD));
                    head.spawn(words(
                        task.step.title(task.aim, task.faction),
                        Letters::Strong(17.0),
                        ink::TEXT,
                    ));
                    if let Some(company) = task.company {
                        let count = format!("{company}/{}", task.aim.company().units);
                        head.spawn(words(count, Letters::Strong(17.0), ink::GOLD));
                    }
                    head.spawn(Node {
                        flex_grow: 1.0,
                        ..default()
                    });
                    let hint = Hint::new(t("跳过引导", "Skip the tutorial")).text(t(
                        "可在选项中重新开启。",
                        "You can turn it back on in the options.",
                    ));
                    Cell::new(HudAct::SkipSteps, Face::Sign(Glyph::Cancel), hint)
                        .draw(head, 24.0, None);
                });
                card.spawn(words(
                    task.step.text(task.aim, task.is_finger, task.faction),
                    Letters::Plain(14.0),
                    ink::TEXT,
                ));
            });
    });
}

/// The ring around what has to be pressed.
#[derive(Component)]
pub(super) struct Ring;

#[allow(clippy::too_many_arguments)]
fn move_ring(
    mut commands: Commands,
    time: Res<Time<Real>>,
    guide: Res<Guide>,
    pause: Res<TacticalPause>,
    mission: Res<ActiveMission>,
    settings: Res<MatchSetupSettings>,
    preferences: Res<Preferences>,
    menu: Res<MatchMenuState>,
    controls: Query<(&Control, &ComputedNode, &UiGlobalTransform)>,
    mut rings: Query<(&mut Node, &mut BorderColor, &mut Visibility), With<Ring>>,
) {
    let Ok((mut node, mut border, mut visibility)) = rings.single_mut() else {
        commands.spawn((
            Name::new("Ring"),
            Ring,
            Node {
                position_type: PositionType::Absolute,
                border: UiRect::all(px(3)),
                border_radius: BorderRadius::all(px(7)),
                ..default()
            },
            BorderColor::all(ink::GOLD),
            GlobalZIndex(5),
            Visibility::Hidden,
            MatchScopedEntity,
        ));
        return;
    };
    let step = guide
        .step(Aim::of(&mission, &settings), &preferences, *pause)
        .filter(|_| !menu.visible);
    let way = step.map(|step| step.way(guide.lacking));
    let way = way.unwrap_or_default();
    let wanted = way.into_iter().find_map(|act| {
        controls
            .iter()
            .find(|(control, ..)| control.act == act.into() && control.is_on)
    });
    let Some((_, body, place)) = wanted else {
        visibility.set_if_neq(Visibility::Hidden);
        return;
    };
    let beat = 0.5 + 0.5 * (time.elapsed_secs() * 5.0).sin();
    let size = body.size * body.inverse_scale_factor + 6.0 + 7.0 * beat;
    let corner = place.translation * body.inverse_scale_factor - size * 0.5;
    (node.left, node.top) = (px(corner.x), px(corner.y));
    (node.width, node.height) = (px(size.x), px(size.y));
    *border = BorderColor::all(ink::GOLD.with_alpha(1.0 - 0.55 * beat));
    visibility.set_if_neq(Visibility::Visible);
}

pub(super) struct GuidePlugin;

impl Plugin for GuidePlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<Guide>()
            .add_systems(OnEnter(AppScreen::InMatch), begin)
            .add_systems(
                Update,
                go_on
                    .after(SimulationPhase::PostCombat)
                    .run_if(in_state(AppScreen::InMatch)),
            )
            .add_systems(
                PostUpdate,
                move_ring
                    .after(bevy::ui::UiSystems::Layout)
                    .run_if(in_state(AppScreen::InMatch)),
            );
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const RAID: Aim = Aim::Destroy(VictoryCondition::Annihilation);

    #[test]
    fn the_steps_follow_what_the_player_has() {
        let mut scene = Scene {
            has_looked: true,
            ..Scene::of(RAID.company())
        };
        let next = |scene: &Scene| {
            RAID.steps()
                .iter()
                .find(|step| !step.is_done(scene))
                .copied()
        };
        assert_eq!(next(&scene), Some(Step::Worker));
        scene.buildings = vec!["CommandCenter", "PowerReactor"];
        assert_eq!(next(&scene), Some(Step::Refinery));
        scene.buildings.extend(["Refinery", "Barracks"]);
        scene.fighters = 2;
        assert_eq!(next(&scene), Some(Step::Soldiers));
        scene.fighters = FIRST_ARMY;
        scene.has_marched = true;
        assert_eq!(next(&scene), Some(Step::Works));
        scene.buildings.push("VehicleFactory");
        let Company { units, tanks, flak } = RAID.company();
        scene.fighters = units;
        scene.flak_id = Some("FlakHoverTank");
        assert_eq!(scene.lacking(), Some("Tank"));
        scene.tanks = tanks;
        assert_eq!(scene.lacking(), Some("FlakHoverTank"));
        scene.fighters = 3 * units;
        assert_eq!(scene.company(), units - flak);
        assert_eq!(next(&scene), Some(Step::Company));
        scene.flak = flak;
        assert_eq!(next(&scene), Some(Step::Win));
    }

    /// Who comes back to a battle does not look around and march for the guide once more.
    #[test]
    fn a_battle_out_of_a_save_begins_with_what_is_lacking() {
        let scene = Scene {
            is_resumed: true,
            buildings: vec!["CommandCenter", "PowerReactor", "Refinery", "Barracks"],
            fighters: FIRST_ARMY,
            ..Scene::of(Aim::Hold.company())
        };
        let next = Aim::Hold.steps().iter().find(|step| !step.is_done(&scene));
        assert_eq!(next, Some(&Step::Turret));
    }

    /// The last step of every mission is what wins it, and nobody is sent to the enemy where
    /// holding out wins.
    #[test]
    fn the_steps_of_every_mission_lead_to_what_wins_it() {
        for (index, mission) in CAMPAIGN_MISSIONS.iter().enumerate() {
            let settings = match_settings_for_mission(mission);
            let aim = Aim::of(&ActiveMission(Some(index)), &settings);
            let faction = Some(mission.player_faction);
            let last = aim.steps().last().unwrap();
            assert_eq!(
                last.title(aim, faction),
                mission.objective(),
                "{}",
                mission.id
            );
            let is_about_time = matches!(mission.victory, MissionVictory::SurviveFor(_));
            for is_finger in [false, true] {
                let attacks = aim.steps().iter().any(|step| {
                    let text = step.text(aim, is_finger, faction);
                    text.contains("far end") || text.contains("take a base")
                });
                assert_ne!(attacks, is_about_time, "{}", mission.id);
            }
        }
    }

    /// The names in the steps are those of the registry.
    #[test]
    fn every_step_speaks_of_things_that_exist() {
        for step in Aim::Hold.steps() {
            for act in step.way(None) {
                if let HudAct::Build(id) | HudAct::Train(id) = act {
                    for faction in SkirmishFaction::ALL {
                        assert!(registry::appearance(id, Some(faction)).is_some(), "{id}");
                    }
                }
            }
        }
    }
}
