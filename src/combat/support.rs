//! What helps or hinders bodies without shooting at them: stasis, haste, shields, repair and
//! healing.

use super::*;

/// Hit points a building regains per second while its owner pays for repairs.
const STRUCTURE_REPAIR_PER_SECOND: f32 = 45.0;
/// Full repair costs this share of the price.
const STRUCTURE_MANUAL_REPAIR_COST_RATIO: f32 = 0.5;
/// Shields of a projector are renewed this often and last a little longer.
const PROJECTOR_BEAT_SECONDS: f32 = 0.2;

/// Struck by an electromagnetic pulse: nothing works. Orders stay and go on afterwards.
#[derive(Component)]
pub(crate) struct EmpDisabled {
    pub(crate) remaining: f32,
}

/// Moves and turns faster for a while.
#[derive(Component)]
pub(crate) struct ChronoRelay {
    pub(crate) remaining: f32,
    pub(crate) speed_multiplier: f32,
}

/// Takes only a share of all damage for a while.
#[derive(Component)]
pub(crate) struct SupportShield {
    pub(crate) remaining: f32,
    pub(crate) damage_scale: f32,
}

/// Shields friends around it.
#[derive(Component)]
pub(crate) struct ShieldProjector {
    radius: f32,
    damage_scale: f32,
    next: f32,
}

/// Repairs vehicles or heals soldiers of friends around it. Hit points per second.
#[derive(Component)]
pub(crate) struct CareAura {
    repairs: f32,
    heals: f32,
    /// From outline to outline.
    reach: f32,
}

/// The owner has paid for this many hit points.
#[derive(Component)]
pub(crate) struct ManualStructureRepair {
    pub(crate) points_remaining: f32,
}

pub(crate) fn queue_apply_emp_disabled(commands: &mut Commands, entity: Entity, duration: f32) {
    commands.queue(move |world: &mut World| {
        let Ok(mut entity) = world.get_entity_mut(entity) else {
            return;
        };
        let before = entity.get::<EmpDisabled>().map_or(0.0, |emp| emp.remaining);
        entity.insert(EmpDisabled {
            remaining: before.max(duration),
        });
    });
}

pub(crate) fn queue_apply_chrono_relay(
    commands: &mut Commands,
    entity: Entity,
    duration: f32,
    speed_multiplier: f32,
) {
    commands.queue(move |world: &mut World| {
        let Ok(mut entity) = world.get_entity_mut(entity) else {
            return;
        };
        let before = entity.get::<ChronoRelay>();
        let relay = ChronoRelay {
            remaining: before.map_or(duration, |relay| relay.remaining.max(duration)),
            speed_multiplier: before.map_or(speed_multiplier, |relay| {
                relay.speed_multiplier.max(speed_multiplier)
            }),
        };
        entity.insert(relay);
    });
}

pub(crate) fn queue_apply_support_shield(
    commands: &mut Commands,
    entity: Entity,
    duration: f32,
    damage_scale: f32,
) {
    commands.queue(move |world: &mut World| {
        let Ok(mut entity) = world.get_entity_mut(entity) else {
            return;
        };
        // The stronger shield counts, and a weak one does not prolong it.
        if entity
            .get::<SupportShield>()
            .is_some_and(|shield| shield.damage_scale < damage_scale)
        {
            return;
        }
        entity.insert(SupportShield {
            remaining: duration,
            damage_scale,
        });
    });
}

/// Gives a new body what its definition says about helping others.
pub(crate) fn attach_support_effects(
    commands: &mut Commands,
    entity: Entity,
    def: &registry::EntityDef,
) {
    let mut entity = commands.entity(entity);
    if def.support_shield_radius > 0.0 {
        entity.try_insert(ShieldProjector {
            radius: def.support_shield_radius,
            damage_scale: def.support_shield_damage_multiplier,
            next: 0.0,
        });
    }
    if def.aura_radius > 0.0 {
        entity.try_insert(CareAura {
            repairs: def.repair_rate,
            heals: def.healing_rate,
            reach: def.aura_radius,
        });
    }
    if def.income_interval > 0.0 {
        entity.try_insert(IncomeSource {
            ore: def.resource_income_ore,
            crystal: def.resource_income_crystal,
            interval: def.income_interval,
            remaining: def.income_interval,
        });
    }
    if def.garrison_capacity > 0 {
        entity.try_insert(Garrison {
            capacity: def.garrison_capacity,
            damage_per_unit: def.garrison_attack_damage_per_unit,
            count: 0,
        });
    }
}

/// Lets stasis, haste and shields run out.
pub(crate) fn expire_support_effects(
    mut commands: Commands,
    time: Res<Time>,
    mut disabled: Query<(Entity, &mut EmpDisabled)>,
    mut hasty: Query<(Entity, &mut ChronoRelay)>,
    mut shielded: Query<(Entity, &mut SupportShield)>,
) {
    let dt = time.delta_secs();
    for (entity, mut effect) in &mut disabled {
        effect.remaining -= dt;
        if effect.remaining <= 0.0 {
            commands.entity(entity).try_remove::<EmpDisabled>();
        }
    }
    for (entity, mut effect) in &mut hasty {
        effect.remaining -= dt;
        if effect.remaining <= 0.0 {
            commands.entity(entity).try_remove::<ChronoRelay>();
        }
    }
    for (entity, mut effect) in &mut shielded {
        effect.remaining -= dt;
        if effect.remaining <= 0.0 {
            commands.entity(entity).try_remove::<SupportShield>();
        }
    }
}

pub(crate) fn project_shields(
    mut commands: Commands,
    time: Res<Time>,
    relations: Res<TeamRelations>,
    mut projectors: Query<(
        &Team,
        &Transform,
        &Health,
        &mut ShieldProjector,
        Option<&EmpDisabled>,
    )>,
    friends: Query<(Entity, &Team, &Transform, &Footprint, &Health), With<Unit>>,
) {
    for (team, transform, health, mut projector, emp) in &mut projectors {
        projector.next -= time.delta_secs();
        if projector.next > 0.0 || health.current <= 0.0 || emp.is_some() {
            continue;
        }
        projector.next = PROJECTOR_BEAT_SECONDS;
        for (friend, other, place, body, health) in &friends {
            let gap = body.plot(place).gap(transform.translation);
            if health.current > 0.0
                && gap <= projector.radius
                && relations.are_allied(*team, *other)
            {
                let duration = PROJECTOR_BEAT_SECONDS * 2.5;
                queue_apply_support_shield(&mut commands, friend, duration, projector.damage_scale);
            }
        }
    }
}

/// Repairs and heals everybody next to a source, at the rate of the best one.
pub(crate) fn care_for_friends(
    time: Res<Time>,
    economies: Res<Economies>,
    relations: Res<TeamRelations>,
    sources: Query<
        (
            Entity,
            &Team,
            &Transform,
            &Footprint,
            &CareAura,
            Option<&Structure>,
            Option<&EmpDisabled>,
        ),
        Without<UnderConstruction>,
    >,
    mut patients: Query<(
        Entity,
        &Team,
        &Transform,
        &Footprint,
        &MovementDomain,
        &Unit,
        &mut Health,
    )>,
) {
    let sources = sources
        .iter()
        .filter(|(_, team, _, _, _, structure, emp)| {
            emp.is_none() && !powered_repair_offline(team, *structure, &economies)
        })
        .collect::<Vec<_>>();
    for (entity, team, transform, body, domain, unit, mut health) in &mut patients {
        if health.current <= 0.0 || health.current >= health.max {
            continue;
        }
        let mut rate = 0.0f32;
        for (source, owner, place, source_body, aura, ..) in &sources {
            let gap = source_body.plot(place).room_to(&body.plot(transform));
            if *source == entity || gap > aura.reach || !relations.are_allied(**owner, *team) {
                continue;
            }
            rate = rate.max(if is_infantry_unit(unit) {
                aura.heals
            } else if *domain == MovementDomain::Terrain {
                aura.repairs
            } else {
                0.0
            });
        }
        if rate > 0.0 {
            health.current = (health.current + rate * time.delta_secs()).min(health.max);
        }
    }
}

/// What a mobile repairer can do on order.
#[derive(Clone, Copy)]
pub(crate) struct RepairCapability {
    pub(crate) rate: f32,
}

pub(crate) fn repair_capability(unit: &Unit) -> Option<RepairCapability> {
    let def = registry::entity(unit.id)?;
    (def.repair_rate > 0.0).then_some(RepairCapability {
        rate: def.repair_rate,
    })
}

pub(crate) fn structure_repair_cost(def: &registry::EntityDef, health: &Health) -> registry::Cost {
    let share = (1.0 - health.ratio()) * STRUCTURE_MANUAL_REPAIR_COST_RATIO;
    registry::Cost {
        ore: (def.cost.ore as f32 * share).ceil() as i32,
        crystal: (def.cost.crystal as f32 * share).ceil() as i32,
    }
}

pub(crate) fn update_manual_structure_repairs(
    mut commands: Commands,
    time: Res<Time>,
    mut structures: Query<(Entity, &mut Health, &mut ManualStructureRepair), With<Structure>>,
) {
    for (entity, mut health, mut repair) in &mut structures {
        let points = (STRUCTURE_REPAIR_PER_SECOND * time.delta_secs())
            .min(repair.points_remaining)
            .min(health.max - health.current);
        if health.current <= 0.0 || points <= 0.0 {
            commands
                .entity(entity)
                .try_remove::<ManualStructureRepair>();
            continue;
        }
        health.current += points;
        repair.points_remaining -= points;
    }
}
