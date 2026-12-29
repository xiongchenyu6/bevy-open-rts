//! Orders: what they are, how a unit gets one, and what waits behind it.

use crate::*;

mod carry_out;
mod point;
pub(crate) use carry_out::*;
pub(crate) use point::*;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub(crate) enum RallyMode {
    Move,
    AttackMove,
}

/// Where units go that a building has produced.
#[derive(Component, Clone, Copy)]
pub(crate) struct RallyPoint {
    pub(crate) target: Option<Vec3>,
    pub(crate) target_unit: Option<Entity>,
    pub(crate) mode: RallyMode,
}

#[derive(Component, Clone, Copy)]
pub(crate) struct FollowOrder {
    pub(crate) target: Entity,
    pub(crate) allow_enemy: bool,
}

#[derive(Component, Clone, Copy)]
pub(crate) struct CaptureOrder {
    pub(crate) target: Entity,
    pub(crate) elapsed: f32,
}

#[derive(Component, Clone, Copy)]
pub(crate) struct GarrisonOrder {
    pub(crate) target: Entity,
}

#[derive(Component, Clone, Copy)]
pub(crate) struct AttackMoveOrder {
    pub(crate) destination: Vec3,
}

#[derive(Component, Clone, Copy)]
pub(crate) struct PatrolOrder {
    pub(crate) origin: Vec3,
    pub(crate) destination: Vec3,
    pub(crate) moving_to_destination: bool,
}

/// Stays where it is and shoots only at what comes into reach.
#[derive(Component, Clone, Copy)]
pub(crate) struct HoldPosition {
    pub(crate) enabled: bool,
}

/// Something a unit can be told to do. In saved games and on the network targets go by their
/// [`StableId`].
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub(crate) enum UnitQueuedOrder<Target = Entity> {
    Move(#[serde(with = "as_numbers")] Vec3),
    Attack(Target),
    Capture(Target),
    Garrison(Target),
    Harvest {
        target: Target,
        state: HarvestState,
    },
    Repair(Target),
    Construct(Target),
    Follow(Target),
    /// Follows even an enemy, without shooting.
    ForceFollow(Target),
    AttackMove(#[serde(with = "as_numbers")] Vec3),
    Patrol {
        #[serde(with = "as_numbers")]
        origin: Vec3,
        #[serde(with = "as_numbers")]
        destination: Vec3,
    },
}

impl<Target: Copy> UnitQueuedOrder<Target> {
    /// The same order with other names for its target. None if the target has no name.
    pub(crate) fn with_targets<Other>(
        &self,
        name: impl Fn(Target) -> Option<Other>,
    ) -> Option<UnitQueuedOrder<Other>> {
        Some(match *self {
            Self::Move(to) => UnitQueuedOrder::Move(to),
            Self::Attack(target) => UnitQueuedOrder::Attack(name(target)?),
            Self::Capture(target) => UnitQueuedOrder::Capture(name(target)?),
            Self::Garrison(target) => UnitQueuedOrder::Garrison(name(target)?),
            Self::Harvest { target, state } => UnitQueuedOrder::Harvest {
                target: name(target)?,
                state,
            },
            Self::Repair(target) => UnitQueuedOrder::Repair(name(target)?),
            Self::Construct(target) => UnitQueuedOrder::Construct(name(target)?),
            Self::Follow(target) => UnitQueuedOrder::Follow(name(target)?),
            Self::ForceFollow(target) => UnitQueuedOrder::ForceFollow(name(target)?),
            Self::AttackMove(to) => UnitQueuedOrder::AttackMove(to),
            Self::Patrol {
                origin,
                destination,
            } => UnitQueuedOrder::Patrol {
                origin,
                destination,
            },
        })
    }

    pub(crate) fn is_finite(&self) -> bool {
        match self {
            Self::Move(to) | Self::AttackMove(to) => to.is_finite(),
            Self::Patrol {
                origin,
                destination,
            } => origin.is_finite() && destination.is_finite(),
            _ => true,
        }
    }
}

/// Orders that wait for the present one to be finished.
#[derive(Component)]
pub(crate) struct OrderQueue {
    pub(crate) orders: VecDeque<UnitQueuedOrder>,
}

/// Everything a unit can have been told to do.
pub(crate) type AnyOrder = (
    MoveOrder,
    FollowOrder,
    AttackOrder,
    CaptureOrder,
    GarrisonOrder,
    HarvestOrder,
    RepairOrder,
    ConstructOrder,
    AttackMoveOrder,
    PatrolOrder,
);

pub(crate) type ActiveUnitOrderFilter = Or<(
    With<MoveOrder>,
    With<FollowOrder>,
    With<AttackOrder>,
    With<CaptureOrder>,
    With<GarrisonOrder>,
    With<HarvestOrder>,
    With<RepairOrder>,
    With<ConstructOrder>,
    With<AttackMoveOrder>,
    With<PatrolOrder>,
)>;

pub(crate) type IdleUnitOrderFilter = (
    Without<MoveOrder>,
    Without<FollowOrder>,
    Without<AttackOrder>,
    WorkerIdleFilter,
);

/// Nothing to do except perhaps shooting back.
type WorkerIdleFilter = (
    Without<CaptureOrder>,
    Without<GarrisonOrder>,
    Without<HarvestOrder>,
    Without<RepairOrder>,
    Without<ConstructOrder>,
    Without<AttackMoveOrder>,
    Without<PatrolOrder>,
);

/// Gives units that are done with their order the next one.
pub(crate) fn progress_queued_orders(
    mut commands: Commands,
    mut units: Query<
        (
            Entity,
            Option<&AttackOrder>,
            &mut OrderQueue,
            Has<EmpDisabled>,
        ),
        (
            With<Unit>,
            Without<MoveOrder>,
            Without<FollowOrder>,
            WorkerIdleFilter,
        ),
    >,
) {
    for (entity, attack, mut queue, disabled) in &mut units {
        let fights_on_command = attack.is_some_and(|attack| attack.post.is_none());
        if disabled || fights_on_command {
            continue;
        }
        if let Some(order) = queue.orders.pop_front() {
            issue_unit_order(&mut commands, entity, order);
        }
        if queue.orders.is_empty() {
            commands.entity(entity).try_remove::<OrderQueue>();
        }
    }
}

/// Replaces what the unit is doing. What waits behind it stays.
pub(crate) fn issue_unit_order(commands: &mut Commands, entity: Entity, order: UnitQueuedOrder) {
    commands.queue(move |world: &mut World| {
        if let Ok(mut actor) = world.get_entity_mut(entity) {
            apply_unit_order(&mut actor, order);
        }
    });
}

pub(crate) fn apply_unit_order(
    actor: &mut bevy::ecs::world::EntityWorldMut<'_>,
    order: UnitQueuedOrder,
) {
    actor.remove::<AnyOrder>();
    match order {
        UnitQueuedOrder::Move(target) => actor.insert(MoveOrder::to(target)),
        UnitQueuedOrder::Attack(target) => actor.insert(AttackOrder::commanded(target)),
        UnitQueuedOrder::Capture(target) => actor.insert(CaptureOrder {
            target,
            elapsed: 0.0,
        }),
        UnitQueuedOrder::Garrison(target) => actor.insert(GarrisonOrder { target }),
        UnitQueuedOrder::Harvest { target, state } => actor.insert(HarvestOrder {
            resource: Some(target),
            state,
            collect_remaining: 0.0,
            last_kind: None,
        }),
        UnitQueuedOrder::Repair(target) => actor.insert(RepairOrder { target }),
        UnitQueuedOrder::Construct(target) => actor.insert(ConstructOrder { target }),
        UnitQueuedOrder::Follow(target) => actor.insert(FollowOrder {
            target,
            allow_enemy: false,
        }),
        UnitQueuedOrder::ForceFollow(target) => actor.insert(FollowOrder {
            target,
            allow_enemy: true,
        }),
        UnitQueuedOrder::AttackMove(destination) => actor.insert(AttackMoveOrder { destination }),
        UnitQueuedOrder::Patrol {
            origin,
            destination,
        } => actor.insert(PatrolOrder {
            origin,
            destination,
            moving_to_destination: true,
        }),
    };
}

/// Gives an order at once, or behind the others with `queue_mode`.
pub(crate) fn issue_or_queue_unit_order(
    commands: &mut Commands,
    entity: Entity,
    order: UnitQueuedOrder,
    queue_mode: bool,
) {
    commands.queue(move |world: &mut World| {
        let Ok(mut actor) = world.get_entity_mut(entity) else {
            return;
        };
        if !actor.contains::<Unit>() || actor.get::<Health>().is_none_or(|hp| hp.current <= 0.0) {
            return;
        }
        let is_busy = actor.contains::<MoveOrder>()
            || actor.contains::<FollowOrder>()
            || actor
                .get::<AttackOrder>()
                .is_some_and(|attack| attack.post.is_none())
            || actor.contains::<CaptureOrder>()
            || actor.contains::<GarrisonOrder>()
            || actor.contains::<HarvestOrder>()
            || actor.contains::<RepairOrder>()
            || actor.contains::<ConstructOrder>()
            || actor.contains::<AttackMoveOrder>()
            || actor.contains::<PatrolOrder>()
            || actor.contains::<OrderQueue>();
        if !queue_mode || !is_busy {
            apply_unit_order(&mut actor, order);
            actor.remove::<OrderQueue>();
        } else if let Some(mut queue) = actor.get_mut::<OrderQueue>() {
            queue.orders.push_back(order);
        } else {
            actor.insert(OrderQueue {
                orders: VecDeque::from([order]),
            });
        }
    });
}

/// Forgets everything the unit was told.
pub(crate) fn clear_orders(commands: &mut Commands, entity: Entity) {
    commands
        .entity(entity)
        .try_remove::<(AnyOrder, OrderQueue)>();
}

pub(crate) fn apply_rally_point_command_in_bounds(
    rally_point: &mut RallyPoint,
    point: Vec3,
    rally_unit_target: Option<(Entity, Vec3)>,
    mode: RallyMode,
    bounds: MapBounds,
) -> bool {
    let target = match rally_unit_target {
        Some((_, position)) => Some(position),
        None => validated_terrain_target_in_bounds(point, bounds),
    };
    if target.is_none() {
        return false;
    }
    *rally_point = RallyPoint {
        target,
        target_unit: rally_unit_target.map(|(entity, _)| entity),
        mode,
    };
    true
}

/// Keeps rally points on what they were set on, and drops them when it is gone.
pub(crate) fn update_rally_point_targets(
    mut rally_points: Query<&mut RallyPoint>,
    targets: Query<(&Transform, Option<&Health>, Option<&ResourceNode>)>,
) {
    for mut rally_point in &mut rally_points {
        let Some(target) = rally_point.target_unit else {
            continue;
        };
        let place = targets
            .get(target)
            .ok()
            .filter(|(_, health, resource)| {
                health.is_none_or(|health| health.current > 0.0)
                    && resource.is_none_or(|resource| resource.amount > 0)
            })
            .map(|(transform, ..)| transform.translation);
        rally_point.target = place;
        rally_point.target_unit = place.and(Some(target));
    }
}

pub(crate) fn can_unit_garrison(unit: &Unit) -> bool {
    is_infantry_unit(unit)
}

pub(crate) fn can_unit_capture(unit: &Unit) -> bool {
    capture_time_for_unit(unit) > 0.0
}

pub(crate) fn capture_time_for_unit(unit: &Unit) -> f32 {
    registry::entity(unit.id).map_or(0.0, |def| def.capture_time)
}

fn is_armed(unit: &Unit) -> bool {
    registry::entity(unit.id).is_some_and(|def| def.weapon.is_some())
}

/// Armed and able to move: can hold its position, guard, march and patrol.
pub(crate) fn can_unit_guard_area(unit: &Unit) -> bool {
    unit.speed > 0.0 && is_armed(unit)
}

/// Turns holding on for everybody, or off when all of them hold already.
pub(crate) fn toggle_hold_position<'a>(
    commands: &mut Commands,
    units: impl IntoIterator<Item = (Entity, &'a Unit, &'a HoldPosition)>,
) -> bool {
    let units = units
        .into_iter()
        .filter(|(_, unit, _)| can_unit_guard_area(unit))
        .collect::<Vec<_>>();
    let enabled = !units.iter().all(|(_, _, hold)| hold.enabled);
    for (entity, ..) in &units {
        if enabled {
            clear_orders(commands, *entity);
        }
        commands
            .entity(*entity)
            .try_insert(HoldPosition { enabled });
    }
    !units.is_empty()
}

/// Lets units stand down.
pub(crate) fn stop_units(commands: &mut Commands, units: impl IntoIterator<Item = Entity>) -> bool {
    let mut any = false;
    for entity in units {
        clear_orders(commands, entity);
        commands
            .entity(entity)
            .try_insert(HoldPosition { enabled: false });
        any = true;
    }
    any
}

/// How far units go when they scatter.
const SCATTER_DISTANCE: f32 = 4.0;

/// Sends units apart, away from their middle.
pub(crate) fn scatter_units(
    commands: &mut Commands,
    units: &[(Entity, Vec3)],
    bounds: MapBounds,
) -> bool {
    let places = units.iter().map(|(_, place)| *place).collect::<Vec<_>>();
    for ((entity, _), target) in units.iter().zip(scatter_target_positions(&places)) {
        let target = bounds.clamp_ground_point(target, 0.5);
        issue_or_queue_unit_order(commands, *entity, UnitQueuedOrder::Move(target), false);
        commands
            .entity(*entity)
            .try_insert(HoldPosition { enabled: false });
    }
    !units.is_empty()
}

pub(crate) fn scatter_target_positions(positions: &[Vec3]) -> Vec<Vec3> {
    let count = positions.len().max(1) as f32;
    let middle = positions.iter().copied().sum::<Vec3>() / count;
    positions
        .iter()
        .enumerate()
        .map(|(i, position)| {
            let turn = Vec2::from_angle(i as f32 / count * core::f32::consts::TAU);
            let away = (*position - middle)
                .with_y(0.0)
                .normalize_or(Vec3::new(turn.x, 0.0, turn.y));
            *position + away * SCATTER_DISTANCE
        })
        .collect()
}

/// The places a unit is going to, one after the other.
pub(crate) fn order_path(
    move_order: Option<&MoveOrder>,
    march: Option<&AttackMoveOrder>,
    patrol: Option<&PatrolOrder>,
    queue: Option<&OrderQueue>,
) -> Vec<Vec3> {
    let now = match (patrol, march) {
        (Some(patrol), _) if patrol.moving_to_destination => Some(patrol.destination),
        (Some(patrol), _) => Some(patrol.origin),
        (_, Some(march)) => Some(march.destination),
        _ => move_order.map(|order| order.target.at),
    };
    let queued = queue
        .into_iter()
        .flat_map(|queue| &queue.orders)
        .filter_map(|order| match order {
            UnitQueuedOrder::Move(place)
            | UnitQueuedOrder::AttackMove(place)
            | UnitQueuedOrder::Patrol {
                destination: place, ..
            } => Some(*place),
            _ => None,
        });
    now.into_iter().chain(queued).collect()
}

#[cfg(test)]
mod tests;
