//! What sets the factions apart beyond their units.
//!
//! - Alliance: guns hit harder and reach further, troops learn twice as fast, and buildings mend
//!   themselves out of combat.
//! - Demon: units are cheaper and come faster, mend themselves out of combat, and fight harder
//!   when badly hurt.
//! - Chaos: every unit has a shield that takes damage first and fills up again out of combat.

use crate::*;

/// Capacity of a shield and what comes back per second, as shares.
const CHAOS_SHIELD_PER_HEALTH: f32 = 0.3;
const CHAOS_SHIELD_RECHARGE_PER_SECOND: f32 = 0.12;
/// Shares of the full health per second.
const DEMON_REGENERATION_PER_SECOND: f32 = 0.01;
const ALLIANCE_REPAIR_PER_SECOND: f32 = 0.004;
const DEMON_FURY_HEALTH_RATIO: f32 = 0.4;
pub(crate) const DEMON_FURY_DAMAGE_MULTIPLIER: f32 = 1.2;
pub(crate) const DEMON_FURY_COOLDOWN_MULTIPLIER: f32 = 0.8;
const DEMON_UNIT_COST_SCALE: f32 = 0.87;
const DEMON_PRODUCTION_SPEED_MULTIPLIER: f32 = 1.2;
const ALLIANCE_XP_PER_KILL: u32 = 2;
const ALLIANCE_DAMAGE_MULTIPLIER: f32 = 1.2;
const ALLIANCE_RANGE_BONUS_M: f32 = 0.6;
/// Seconds after the last hit until shields and wounds begin to recover.
const RECOVERY_DELAY_SECONDS: f32 = 4.5;

/// The shield of a Chaos unit, in hit points.
#[derive(Component, Clone, Copy)]
pub(crate) struct FactionShield {
    pub(crate) current: f32,
    pub(crate) max: f32,
}

/// Has been hit a moment ago: nothing recovers yet.
#[derive(Component, Clone, Copy)]
pub(crate) struct RecentDamage {
    pub(crate) remaining: f32,
    /// Who did it last.
    pub(crate) by: Option<Entity>,
}

impl RecentDamage {
    pub(crate) fn new(by: Option<Entity>) -> Self {
        Self {
            remaining: RECOVERY_DELAY_SECONDS,
            by,
        }
    }
}

/// The unit with which a faction answers something best.
pub(crate) fn answer_to(armour: registry::Armour, faction: SkirmishFaction) -> Option<Id> {
    use registry::Armour::{Air, Heavy, Infantry, Light, Structure};
    let production = faction_def(faction)?.production.iter();
    let units = production.flat_map(|building| building.products);
    let units = units.filter_map(|id| registry::entity(id));
    let mut armed = units.filter_map(|def| Some((def, def.weapon?)));
    let found = match armour {
        Infantry => return Some("LightRifleInfantry"),
        Light | Heavy => return Some("RocketInfantry"),
        Air => armed.find(|(def, weapon)| {
            def.domain == registry::MoveDomain::Terrain && !weapon.can_attack_ground
        }),
        Structure => armed.max_by(|a, b| a.1.range.total_cmp(&b.1.range)),
    };
    found.map(|(def, _)| def.id)
}

impl FactionShield {
    /// The full shield of a Chaos unit with this much health.
    pub(crate) fn full(health: f32) -> Self {
        let max = (health * CHAOS_SHIELD_PER_HEALTH).ceil();
        Self { current: max, max }
    }
}

/// Drains `damage` from the shield first; returns the damage left over for
/// health after the shield absorbed its share.
pub(crate) fn drain_faction_shield(shield: &mut FactionShield, damage: f32) -> f32 {
    if shield.current <= 0.0 || damage <= 0.0 {
        return damage;
    }
    let absorbed = shield.current.min(damage);
    shield.current -= absorbed;
    damage - absorbed
}

/// Demon fury: below 40% health a demon unit hits harder and faster.
pub(crate) fn demon_fury_active(
    faction: Option<SkirmishFaction>,
    is_unit: bool,
    health_ratio: Option<f32>,
) -> bool {
    faction == Some(SkirmishFaction::Demon)
        && is_unit
        && health_ratio.is_some_and(|ratio| ratio > 0.0 && ratio < DEMON_FURY_HEALTH_RATIO)
}

/// Price of a unit for a faction, in steps of five.
pub(crate) fn faction_unit_cost(
    faction: Option<SkirmishFaction>,
    cost: registry::Cost,
) -> registry::Cost {
    if faction != Some(SkirmishFaction::Demon) {
        return cost;
    }
    let cheaper = |price: i32| (price as f32 * DEMON_UNIT_COST_SCALE / 5.0).round() as i32 * 5;
    registry::Cost {
        ore: cheaper(cost.ore),
        crystal: cheaper(cost.crystal),
    }
}

/// How fast a faction produces units.
pub(crate) fn faction_production_speed(faction: Option<SkirmishFaction>) -> f32 {
    if faction == Some(SkirmishFaction::Demon) {
        DEMON_PRODUCTION_SPEED_MULTIPLIER
    } else {
        1.0
    }
}

/// What a faction makes of a unit's gun: a factor for the damage, and metres of range on top.
pub(crate) fn faction_gun(faction: Option<SkirmishFaction>) -> (f32, f32) {
    if faction == Some(SkirmishFaction::Alliance) {
        (ALLIANCE_DAMAGE_MULTIPLIER, ALLIANCE_RANGE_BONUS_M)
    } else {
        (1.0, 0.0)
    }
}

/// Experience for one kill.
pub(crate) fn faction_xp_per_kill(faction: Option<SkirmishFaction>) -> u32 {
    if faction == Some(SkirmishFaction::Alliance) {
        ALLIANCE_XP_PER_KILL
    } else {
        1
    }
}

pub(crate) fn tick_recent_damage(
    mut commands: Commands,
    time: Res<Time>,
    mut damaged: Query<(Entity, &mut RecentDamage)>,
) {
    let dt = time.delta_secs();
    for (entity, mut recent) in &mut damaged {
        recent.remaining -= dt;
        if recent.remaining <= 0.0 {
            commands.entity(entity).try_remove::<RecentDamage>();
        }
    }
}

pub(crate) fn recharge_faction_shields(
    time: Res<Time>,
    mut shields: Query<(&mut FactionShield, &Health, Has<RecentDamage>)>,
) {
    let dt = time.delta_secs();
    for (mut shield, health, recently_hit) in &mut shields {
        if recently_hit || health.current <= 0.0 || shield.current >= shield.max {
            continue;
        }
        shield.current =
            (shield.current + CHAOS_SHIELD_RECHARGE_PER_SECOND * shield.max * dt).min(shield.max);
    }
}

pub(crate) fn demon_unit_regeneration(
    time: Res<Time>,
    player_factions: Res<PlayerFactions>,
    mut units: Query<(&Team, &mut Health, Has<RecentDamage>), With<Unit>>,
) {
    let dt = time.delta_secs();
    for (team, mut health, recently_hit) in &mut units {
        if recently_hit
            || health.current <= 0.0
            || health.current >= health.max
            || player_factions.faction(*team) != Some(SkirmishFaction::Demon)
        {
            continue;
        }
        health.current =
            (health.current + DEMON_REGENERATION_PER_SECOND * health.max * dt).min(health.max);
    }
}

pub(crate) fn alliance_structure_field_repair(
    time: Res<Time>,
    player_factions: Res<PlayerFactions>,
    mut structures: Query<
        (&Team, &mut Health, Has<RecentDamage>),
        (With<Structure>, Without<UnderConstruction>, Without<Unit>),
    >,
) {
    let dt = time.delta_secs();
    for (team, mut health, recently_hit) in &mut structures {
        if recently_hit
            || health.current <= 0.0
            || health.current >= health.max
            || player_factions.faction(*team) != Some(SkirmishFaction::Alliance)
        {
            continue;
        }
        health.current =
            (health.current + ALLIANCE_REPAIR_PER_SECOND * health.max * dt).min(health.max);
    }
}
