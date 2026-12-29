//! The first battle of a new player: one small task after the other, until a base stands and an
//! army marches. What has to be pressed next has a ring around it.

use super::*;

/// Soldiers that make a first army. Two are there from the start.
const FIRST_ARMY: usize = 5;
/// Metres that the view has to move to be noticed.
const LOOK_M: f32 = 7.0;
/// The last words stay for this long.
const LAST_SECONDS: f32 = 14.0;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Step {
    Look,
    Worker,
    Power,
    Refinery,
    Barracks,
    Soldiers,
    March,
    Win,
}

impl Step {
    const ALL: [Self; 8] = [
        Self::Look,
        Self::Worker,
        Self::Power,
        Self::Refinery,
        Self::Barracks,
        Self::Soldiers,
        Self::March,
        Self::Win,
    ];

    /// The building that this step is about.
    fn building(self) -> Option<registry::Id> {
        match self {
            Self::Power => Some("PowerReactor"),
            Self::Refinery => Some("Refinery"),
            Self::Barracks => Some("Barracks"),
            _ => None,
        }
    }

    fn is_done(self, scene: &Scene) -> bool {
        match self {
            Self::Look => scene.has_looked,
            Self::Worker => scene.has_worker_in_hand || scene.buildings.len() > 1,
            Self::Power | Self::Refinery | Self::Barracks => self
                .building()
                .is_some_and(|id| scene.buildings.contains(&id)),
            Self::Soldiers => scene.fighters >= FIRST_ARMY,
            Self::March => scene.has_marched,
            Self::Win => scene.has_read,
        }
    }

    fn title(self, faction: Option<SkirmishFaction>) -> String {
        let build = |id| format!("{} {}", t("建造", "Build the"), entity_name(id, faction));
        match self {
            Self::Look => t("观察战场", "Look around").into(),
            Self::Worker => t("选择工程车", "Select a worker").into(),
            Self::Power => build("PowerReactor"),
            Self::Refinery => build("Refinery"),
            Self::Barracks => build("Barracks"),
            Self::Soldiers => t("训练三名士兵", "Train three soldiers").into(),
            Self::March => t("出发", "March").into(),
            Self::Win => t("摧毁敌人", "Destroy the enemy").into(),
        }
    }

    fn text(self, is_finger: bool) -> &'static str {
        match (self, is_finger) {
            (Self::Look, false) => t(
                "把指针推向屏幕边缘或按方向键。滚轮缩放。",
                "Push the pointer against the edge of the screen or use the arrow keys. The wheel brings you closer.",
            ),
            (Self::Look, true) => t(
                "用一根手指拖动战场,两指缩放。",
                "Drag the ground with one finger. Two fingers bring you closer.",
            ),
            (Self::Worker, _) => t(
                "工程车采矿,也负责建造。点选一辆,或使用上方的按钮。",
                "Workers gather ore, and they build. Click one, or use the button at the top.",
            ),
            (Self::Power, _) => t(
                "在命令面板打开建筑页,选择它,再选一块绿色的地面。",
                "Open the buildings on the command card, choose it, and pick a place where its outline is green.",
            ),
            (Self::Refinery, _) => t(
                "尽量靠近矿脉。它自带一辆工程车。",
                "Close to the ore, so that the ways are short. It comes with a worker of its own.",
            ),
            (Self::Barracks, _) => t("这里训练步兵。", "It trains infantry."),
            (Self::Soldiers, _) => t(
                "选择完工的兵营,在命令面板训练士兵。",
                "Select the finished barracks and train them on the command card.",
            ),
            (Self::March, false) => t(
                "按 F2 选择全部部队,右键点击目的地。",
                "F2 selects the whole army. Then press the right button where it shall go.",
            ),
            (Self::March, true) => t(
                "用上方的按钮选择全部部队,再点击目的地。",
                "Select the whole army with the button at the top, then touch the place where it shall go.",
            ),
            (Self::Win, _) => t(
                "载具工厂提供坦克,火箭兵克制坦克。小地图上的红点是敌人。",
                "Tanks come from the vehicle works, rockets stop those of the enemy. Find the other base and take it down.",
            ),
        }
    }

    /// What has to be pressed, the most direct way first.
    fn way(self) -> Vec<HudAct> {
        match self {
            Self::Power | Self::Refinery | Self::Barracks => self
                .building()
                .map(HudAct::Build)
                .into_iter()
                .chain([HudAct::Turn(card::Page::Buildings)])
                .collect(),
            Self::Worker => vec![HudAct::IdleWorker],
            Self::Soldiers => vec![HudAct::Train("LightRifleInfantry")],
            Self::March => vec![HudAct::Army],
            _ => Vec::new(),
        }
    }
}

/// What has happened so far, as far as the steps go by it.
#[derive(Default)]
struct Scene {
    has_looked: bool,
    has_worker_in_hand: bool,
    buildings: Vec<registry::Id>,
    fighters: usize,
    has_marched: bool,
    has_read: bool,
}

#[derive(Resource, Default)]
pub(super) struct Guide {
    step: usize,
    /// Where the view was when the battle began.
    view: Option<Vec3>,
    seconds: f32,
}

/// The step as it is shown.
#[derive(Clone, Debug, PartialEq)]
pub(super) struct Task {
    step: Step,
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

fn begin(mut guide: ResMut<Guide>) {
    *guide = Guide::default();
}

#[allow(clippy::too_many_arguments)]
fn go_on(
    time: Res<Time<Real>>,
    visible: Res<VisiblePlayer>,
    camera: Res<RtsCamera>,
    flow: Res<MatchFlow>,
    mut orders: MessageReader<OrderGiven>,
    mut guide: ResMut<Guide>,
    mut preferences: ResMut<Preferences>,
    things: Query<ThingItem>,
) {
    let has_ordered = orders.read().any(|order| order.mark != OrderMark::Work);
    let Some(step) = Step::ALL.get(guide.step) else {
        return;
    };
    if !preferences.first_steps || !flow.is_active() {
        return;
    }
    guide.seconds += time.delta_secs();
    let focus = camera.goal.focus;
    let start = *guide.view.get_or_insert(focus);
    let mut scene = Scene {
        has_looked: xz_distance(focus, start) > LOOK_M,
        has_read: guide.seconds > LAST_SECONDS,
        ..default()
    };
    for (_, unit, structure, is_armed, is_selected) in
        things.iter().filter(|(team, ..)| **team == visible.team)
    {
        scene
            .buildings
            .extend(structure.map(|structure| structure.id));
        scene.fighters += usize::from(unit.is_some() && is_armed);
        scene.has_worker_in_hand |= is_selected && unit.is_some_and(can_unit_collect_resources);
        scene.has_marched |= has_ordered && is_selected && is_armed && unit.is_some();
    }
    if step.is_done(&scene) {
        guide.step += 1;
        guide.seconds = 0.0;
        if guide.step == Step::ALL.len() {
            preferences.first_steps = false;
        }
    }
}

pub(super) fn show(
    mut commands: Commands,
    guide: Res<Guide>,
    preferences: Res<Preferences>,
    input: Res<PointerInput>,
    visible: Res<VisiblePlayer>,
    factions: Res<PlayerFactions>,
    regions: Query<(Entity, &Region, Option<&Shown<Option<Task>>>)>,
) {
    let Some((place, _, shown)) = regions.iter().find(|item| *item.1 == Region::Guide) else {
        return;
    };
    let step = Step::ALL
        .get(guide.step)
        .filter(|_| preferences.first_steps);
    let task = step.map(|step| Task {
        step: *step,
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
                    let index = Step::ALL
                        .iter()
                        .position(|step| *step == task.step)
                        .unwrap_or(0);
                    let count = format!("{}/{}", index + 1, Step::ALL.len());
                    head.spawn(words(count, Letters::Strong(14.0), ink::GOLD));
                    head.spawn(words(
                        task.step.title(task.faction),
                        Letters::Strong(17.0),
                        ink::TEXT,
                    ));
                    head.spawn(Node {
                        flex_grow: 1.0,
                        ..default()
                    });
                    let hint = Hint::new(t("跳过引导", "Skip the first steps"))
                        .text(t("可在选项中重新开启。", "The options bring them back."));
                    Cell::new(HudAct::SkipSteps, Face::Sign(Glyph::Cancel), hint)
                        .draw(head, 24.0, None);
                });
                card.spawn(words(
                    task.step.text(task.is_finger),
                    Letters::Plain(14.0),
                    ink::TEXT,
                ));
            });
    });
}

/// The ring around what has to be pressed.
#[derive(Component)]
pub(super) struct Ring;

fn move_ring(
    mut commands: Commands,
    time: Res<Time<Real>>,
    guide: Res<Guide>,
    preferences: Res<Preferences>,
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
    let step = Step::ALL
        .get(guide.step)
        .filter(|_| preferences.first_steps);
    let way = step.map(|step| step.way()).unwrap_or_default();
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

    #[test]
    fn the_steps_follow_what_the_player_has() {
        let mut scene = Scene {
            has_looked: true,
            ..default()
        };
        let next = |scene: &Scene| Step::ALL.into_iter().find(|step| !step.is_done(scene));
        assert_eq!(next(&scene), Some(Step::Worker));
        scene.buildings = vec!["CommandCenter", "PowerReactor"];
        assert_eq!(next(&scene), Some(Step::Refinery));
        scene.buildings.extend(["Refinery", "Barracks"]);
        scene.fighters = 2;
        assert_eq!(next(&scene), Some(Step::Soldiers));
        scene.fighters = FIRST_ARMY;
        scene.has_marched = true;
        assert_eq!(next(&scene), Some(Step::Win));
    }

    /// The names in the steps are those of the registry.
    #[test]
    fn every_step_speaks_of_things_that_exist() {
        for step in Step::ALL {
            for act in step.way() {
                if let HudAct::Build(id) | HudAct::Train(id) = act {
                    for faction in SkirmishFaction::ALL {
                        assert!(registry::appearance(id, Some(faction)).is_some(), "{id}");
                    }
                }
            }
        }
    }
}
