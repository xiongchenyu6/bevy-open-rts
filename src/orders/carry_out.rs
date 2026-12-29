//! How units carry out orders that are more than going somewhere.

use super::*;

/// Edges closer than this count as touching: enough to work on something.
pub(crate) const CONTACT_MARGIN_M: f32 = 0.6;
/// Followers start again when the gap has become this much wider.
const FOLLOW_SLACK_M: f32 = 1.2;
/// A march or a leg of a patrol ends this close to its place.
pub(crate) const MARCH_REACHED_M: f32 = 2.0;

/// Walks up to something until its front is there. True when it is.
pub(crate) fn approach(
    commands: &mut Commands,
    entity: Entity,
    here: Plot,
    there: Plot,
    order: Option<&MoveOrder>,
) -> bool {
    let within = here.body.half_length() + CONTACT_MARGIN_M;
    if there.gap(here.at) <= within {
        if order.is_some() {
            commands.entity(entity).try_remove::<MoveOrder>();
        }
        let line = (there.at - here.at).xz().normalize_or_zero();
        if line != Vec2::ZERO {
            commands.entity(entity).try_insert(FaceTowards(line));
        }
        return true;
    }
    // It aims a little closer than it has to, so that it surely gets there.
    let way = MoveOrder::near(there, within - 0.3);
    if order.is_none_or(|order| !order.covers(&way, 0.4)) {
        commands.entity(entity).try_insert(way);
    }
    false
}

pub(crate) fn update_capture_orders(
    mut commands: Commands,
    time: Res<Time>,
    relations: Res<TeamRelations>,
    mut economies: ResMut<Economies>,
    mut news: MessageWriter<News>,
    mut capturers: Query<
        (
            Entity,
            &Team,
            &Transform,
            &Footprint,
            &Unit,
            &mut CaptureOrder,
            Option<&MoveOrder>,
        ),
        (Without<Structure>, Without<EmpDisabled>),
    >,
    mut structures: Query<(
        &Structure,
        &mut Team,
        &Transform,
        &Footprint,
        &Health,
        Option<&mut Garrison>,
    )>,
) {
    for (entity, team, transform, body, unit, mut order, walk) in &mut capturers {
        let target = structures
            .get_mut(order.target)
            .ok()
            .filter(|(_, owner, _, _, health, _)| {
                health.current > 0.0 && can_capture_structure_team(*team, **owner, &relations)
            });
        let Some((structure, mut owner, place, target_body, _, garrison)) = target else {
            commands
                .entity(entity)
                .try_remove::<(CaptureOrder, MoveOrder)>();
            continue;
        };
        let (here, there) = (body.plot(transform), target_body.plot(place));
        if !approach(&mut commands, entity, here, there, walk) {
            order.elapsed = 0.0;
            continue;
        }
        order.elapsed += time.delta_secs();
        if order.elapsed < capture_time_for_unit(unit) {
            continue;
        }
        let captured = Happening::Captured {
            building: structure.id,
            from: *owner,
        };
        news.write(News::at(*team, captured, place.translation));
        *owner = *team;
        if let Some(mut garrison) = garrison {
            garrison.count = 0;
        }
        if let Some(def) = registry::entity(structure.id) {
            let economy = economies.get_mut(*team);
            economy.ore += def.capture_bonus_ore;
            economy.crystal += def.capture_bonus_crystal;
        }
        commands.entity(entity).try_despawn();
    }
}

pub(crate) fn update_garrison_orders(
    mut commands: Commands,
    relations: Res<TeamRelations>,
    units: Query<
        (
            Entity,
            &Team,
            &Transform,
            &Footprint,
            &Unit,
            &GarrisonOrder,
            Option<&MoveOrder>,
        ),
        Without<EmpDisabled>,
    >,
    mut bunkers: Query<(
        &Structure,
        &Team,
        &Transform,
        &Footprint,
        &Health,
        &mut Garrison,
        Option<&UnderConstruction>,
    )>,
) {
    for (entity, team, transform, body, unit, order, walk) in &units {
        let bunker = bunkers.get_mut(order.target).ok().filter(
            |(structure, owner, _, _, health, garrison, construction)| {
                can_unit_garrison(unit)
                    && can_garrison_structure_target(
                        *team,
                        structure,
                        **owner,
                        health,
                        garrison,
                        *construction,
                        &relations,
                    )
            },
        );
        let Some((_, _, place, bunker_body, _, mut garrison, _)) = bunker else {
            commands
                .entity(entity)
                .try_remove::<(GarrisonOrder, MoveOrder)>();
            continue;
        };
        let (here, there) = (body.plot(transform), bunker_body.plot(place));
        if approach(&mut commands, entity, here, there, walk) {
            garrison.count += 1;
            commands.entity(entity).try_despawn();
        }
    }
}

pub(crate) fn update_follow_orders(
    mut commands: Commands,
    relations: Res<TeamRelations>,
    followers: Query<
        (
            Entity,
            &Team,
            &Transform,
            &Footprint,
            &FollowOrder,
            Option<&MoveOrder>,
        ),
        Without<EmpDisabled>,
    >,
    targets: Query<(&Team, &Transform, &Footprint, Option<&Health>)>,
) {
    for (entity, team, transform, body, follow, walk) in &followers {
        let target = targets
            .get(follow.target)
            .ok()
            .filter(|(other, _, _, health)| {
                (follow.allow_enemy || relations.are_allied(*team, **other))
                    && health.is_none_or(|health| health.current > 0.0)
            });
        let Some((_, place, target_body, _)) = target else {
            commands
                .entity(entity)
                .try_remove::<(FollowOrder, MoveOrder)>();
            continue;
        };
        let (here, there) = (body.plot(transform), target_body.plot(place));
        let gap = there.gap(here.at) - body.half_length();
        if walk.is_some() || gap > CONTACT_MARGIN_M + FOLLOW_SLACK_M {
            approach(&mut commands, entity, here, there, walk);
        }
    }
}

pub(crate) fn update_repair_orders(
    mut commands: Commands,
    time: Res<Time>,
    relations: Res<TeamRelations>,
    repairers: Query<
        (
            Entity,
            &Team,
            &Transform,
            &Footprint,
            &Unit,
            &RepairOrder,
            Option<&MoveOrder>,
        ),
        Without<EmpDisabled>,
    >,
    mut healths: Query<&mut Health>,
    targets: Query<(
        &Team,
        &Transform,
        &Footprint,
        Option<&Unit>,
        Option<&Structure>,
        Option<&UnderConstruction>,
    )>,
) {
    for (entity, team, transform, body, unit, order, walk) in &repairers {
        let work = targets
            .get(order.target)
            .ok()
            .zip(healths.get_mut(order.target).ok())
            .zip(repair_capability(unit))
            .filter(
                |(((owner, _, _, unit, structure, construction), health), _)| {
                    order.target != entity
                        && relations.are_allied(*team, **owner)
                        && can_repair_order_target(*unit, *structure, *construction, health)
                },
            );
        let Some((((_, place, target_body, ..), mut health), capability)) = work else {
            commands
                .entity(entity)
                .try_remove::<(RepairOrder, MoveOrder)>();
            continue;
        };
        let (here, there) = (body.plot(transform), target_body.plot(place));
        if approach(&mut commands, entity, here, there, walk) {
            health.current = (health.current + capability.rate * time.delta_secs()).min(health.max);
        }
    }
}

type MarcherItem<'a> = (
    Entity,
    &'a Transform,
    &'a Team,
    &'a MovementDomain,
    Option<&'a Weapon>,
    &'a VisionRadius,
    Option<&'a AttackMoveOrder>,
    Option<&'a mut PatrolOrder>,
    Option<&'a MoveOrder>,
);

/// Units on a march or a patrol fight whom they meet and then go on.
pub(crate) fn update_attack_move_and_patrol_orders(
    mut commands: Commands,
    lookout: Lookout,
    mut units: Query<
        MarcherItem<'_>,
        (
            Or<(With<AttackMoveOrder>, With<PatrolOrder>)>,
            Without<AttackOrder>,
            Without<EmpDisabled>,
        ),
    >,
) {
    if units.is_empty() {
        return;
    }
    let targets = lookout.look();
    for (entity, transform, team, domain, weapon, sight, march, patrol, walk) in &mut units {
        let here = transform.translation;
        let enemy = weapon.and_then(|weapon| {
            let gunner = Gunner {
                team: *team,
                at: here,
                weapon,
                is_in_air: *domain == MovementDomain::Air,
            };
            targets.pick(&gunner, sight.0.max(weapon.range))
        });
        if let Some(enemy) = enemy {
            commands
                .entity(entity)
                .try_insert(AttackOrder::picked(enemy.entity, here))
                .try_remove::<MoveOrder>();
            continue;
        }
        let place = match (patrol, march) {
            (Some(mut patrol), _) => {
                // Short legs keep a way to go between their two ends.
                let leg = xz_distance(patrol.origin, patrol.destination);
                let reached = ((leg - MARCH_REACHED_M) * 0.5).clamp(0.3, MARCH_REACHED_M);
                let end = |patrol: &PatrolOrder| {
                    if patrol.moving_to_destination {
                        patrol.destination
                    } else {
                        patrol.origin
                    }
                };
                if xz_distance(here, end(&patrol)) <= reached {
                    patrol.moving_to_destination = !patrol.moving_to_destination;
                }
                end(&patrol)
            }
            (None, Some(march)) => {
                if walk.is_none() && xz_distance(here, march.destination) <= MARCH_REACHED_M {
                    commands.entity(entity).try_remove::<AttackMoveOrder>();
                    continue;
                }
                march.destination
            }
            (None, None) => continue,
        };
        if walk.is_none_or(|walk| walk.target.at != place) {
            commands.entity(entity).try_insert(MoveOrder::to(place));
        }
    }
}
