//! The pointer shows what a click would do.

use bevy::window::{CursorIcon, CustomCursor, CustomCursorImage};

use super::*;

/// Pixels of one pointer. `tools/art/cursors.py` draws them side by side in the order of [`Shape`].
const SIDE_PX: u32 = 40;

/// Where several orders come together, the pointer shows the last one of this list.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord)]
#[repr(u8)]
enum Shape {
    #[default]
    Arrow,
    /// Something to select or to press.
    Press,
    /// Nobody of those who are selected can go there.
    Closed,
    Move,
    /// Gather, repair, build, take over, go inside.
    Work,
    Attack,
}

impl Shape {
    fn of(order: &UnitQueuedOrder, unit: &Unit, is_passable: bool) -> Self {
        let flies =
            registry::entity(unit.id).is_some_and(|def| def.domain == registry::MoveDomain::Air);
        match order {
            UnitQueuedOrder::Attack(_) | UnitQueuedOrder::AttackMove(_) => Self::Attack,
            UnitQueuedOrder::Move(_) if !is_passable && !flies => Self::Closed,
            UnitQueuedOrder::Move(_)
            | UnitQueuedOrder::Patrol { .. }
            | UnitQueuedOrder::Follow(_)
            | UnitQueuedOrder::ForceFollow(_) => Self::Move,
            _ => Self::Work,
        }
    }

    fn icon(self, sheet: &Handle<Image>) -> CursorIcon {
        let x = self as u32 * SIDE_PX;
        let middle = SIDE_PX as u16 / 2;
        CursorIcon::Custom(CustomCursor::Image(CustomCursorImage {
            handle: sheet.clone(),
            rect: Some(URect::new(x, 0, x + SIDE_PX, SIDE_PX)),
            hotspot: match self {
                Self::Arrow | Self::Press => (5, 4),
                _ => (middle, middle),
            },
            ..default()
        }))
    }
}

#[derive(Resource)]
struct Pointers(Handle<Image>);

impl FromWorld for Pointers {
    fn from_world(world: &mut World) -> Self {
        Self(world.resource::<AssetServer>().load("ui/cursors.png"))
    }
}

/// What a click on the battlefield would mean.
#[derive(SystemParam)]
struct Meaning<'w, 's> {
    pointer: BattlePointer<'w, 's>,
    mode: Res<'w, CommandMode>,
    player: Res<'w, VisiblePlayer>,
    terrain: Res<'w, TerrainField>,
    targets: OrderTargets<'w, 's>,
    units: Query<'w, 's, (&'static Unit, &'static Team), With<Selected>>,
}

impl Meaning<'_, '_> {
    fn at(&self, at: Vec2) -> Shape {
        let Some(team) = controlled_player_team(Some(&*self.player)) else {
            return Shape::Arrow;
        };
        let mode = &self.mode;
        if mode.support_power.is_some() || mode.pending_structure_placement.is_some() {
            return Shape::Arrow;
        }
        if mode.attack_move {
            return Shape::Attack;
        }
        if mode.patrol || mode.rally_point {
            return Shape::Move;
        }
        let thing = self.targets.under(&self.pointer, at);
        let choices = self.targets.choices(team, thing);
        let Some(ground) = self.pointer.ground_at(at, &self.terrain) else {
            return Shape::Arrow;
        };
        let is_passable = self.terrain.ground_at(ground).is_passable();
        let context = UnitOrderContext {
            force_move: false,
            attack_move: false,
            patrol: false,
            origin: ground,
            destination: ground,
        };
        let units = self.units.iter().filter(|(_, owner)| **owner == team);
        let shapes = units.filter_map(|(unit, _)| {
            let order = desired_order_for_selected_unit(unit, choices, context)?;
            Some(Shape::of(&order, unit, is_passable))
        });
        shapes.max().unwrap_or(if choices.anything().is_some() {
            Shape::Press
        } else {
            Shape::Arrow
        })
    }
}

#[allow(clippy::too_many_arguments)]
fn shape_pointer(
    mut commands: Commands,
    pointers: Res<Pointers>,
    images: Res<Assets<Image>>,
    screen: Res<State<AppScreen>>,
    hand: Res<Hand>,
    meaning: Meaning,
    window: Single<Entity, With<PrimaryWindow>>,
    mut shown: Local<Option<Shape>>,
) {
    let input = &meaning.pointer.input;
    let Some(at) = input
        .at
        .filter(|_| !input.is_finger && images.contains(&pointers.0))
    else {
        return;
    };
    let shape = if hand.is_over_control() {
        Shape::Press
    } else if input.covered || *screen.get() != AppScreen::InMatch {
        Shape::Arrow
    } else {
        meaning.at(at)
    };
    if shown.replace(shape) != Some(shape) {
        commands.entity(*window).insert(shape.icon(&pointers.0));
    }
}

pub(crate) struct CursorPlugin;

impl Plugin for CursorPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<Pointers>()
            .add_systems(Update, shape_pointer);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn over(unit: &str, choices: OrderTargetChoices, is_passable: bool) -> Option<Shape> {
        let unit = Unit::of(registry::entity(unit).unwrap());
        let context = UnitOrderContext {
            force_move: false,
            attack_move: false,
            patrol: false,
            origin: Vec3::ZERO,
            destination: Vec3::ONE,
        };
        let order = desired_order_for_selected_unit(&unit, choices, context)?;
        Some(Shape::of(&order, &unit, is_passable))
    }

    #[test]
    fn the_pointer_shows_the_order_that_a_click_gives() {
        let thing = Some(Entity::PLACEHOLDER);
        let ground = OrderTargetChoices::default();
        let enemy = OrderTargetChoices {
            enemy_target: thing,
            ..ground
        };
        let ore = OrderTargetChoices {
            resource_target: thing,
            ..ground
        };
        assert_eq!(over("Tank", ground, true), Some(Shape::Move));
        assert_eq!(over("Tank", ground, false), Some(Shape::Closed));
        assert_eq!(over("Helicopter", ground, false), Some(Shape::Move));
        assert_eq!(over("Tank", enemy, true), Some(Shape::Attack));
        assert_eq!(over("Worker", ore, true), Some(Shape::Work));
    }
}
