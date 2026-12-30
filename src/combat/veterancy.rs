//! Units that destroy enemies become better at it.

use super::*;

pub(crate) const VETERANCY_MAX_RANK: u8 = 2;
const DAMAGE_BY_RANK: [f32; 3] = [1.0, 1.2, 1.4];
const HEALTH_BY_RANK: [f32; 3] = [1.0, 1.2, 1.45];
const RANGE_BONUS_BY_RANK: [f32; 3] = [0.0, 0.4, 0.8];
const SIGHT_BONUS_BY_RANK: [f32; 3] = [0.0, 1.0, 2.0];
const KILLS_BY_RANK: [u32; 3] = [0, 3, 7];
/// Share of the hit points that the highest rank regains per second.
const ELITE_REGENERATION: f32 = 0.012;

#[derive(Component, Clone, Copy)]
pub(crate) struct Veterancy {
    pub(crate) rank: u8,
    pub(crate) experience_points: u32,
}

/// Puts a unit on a rank and keeps its share of hit points.
pub(crate) fn apply_rank(
    def: &registry::EntityDef,
    faction: Option<SkirmishFaction>,
    rank: u8,
    health: &mut Health,
    weapon: Option<&mut Weapon>,
    sight: &mut VisionRadius,
) {
    let rank = rank.min(VETERANCY_MAX_RANK) as usize;
    let share = health.ratio();
    health.max = (def.health * HEALTH_BY_RANK[rank]).round();
    health.current = health.max * share;
    if let (Some(weapon), Some(base)) = (weapon, def.weapon) {
        let (harder, further) = faction_gun(faction);
        weapon.damage = base.damage * harder * DAMAGE_BY_RANK[rank];
        weapon.range = base.range + further + RANGE_BONUS_BY_RANK[rank];
    }
    sight.0 = unit_vision_radius(def) + SIGHT_BONUS_BY_RANK[rank];
}

pub(crate) fn kills_for_rank(rank: u8) -> u32 {
    KILLS_BY_RANK[rank.min(VETERANCY_MAX_RANK) as usize]
}

pub(crate) fn rank_for_experience_points(points: u32) -> u8 {
    KILLS_BY_RANK
        .iter()
        .rposition(|kills| points >= *kills)
        .unwrap_or(0) as u8
}

type Learner = (
    &'static Team,
    &'static Transform,
    &'static Unit,
    &'static mut Health,
    Option<&'static mut Weapon>,
    &'static mut VisionRadius,
    &'static mut Veterancy,
);

/// Credits kills and promotes.
pub(crate) fn apply_kill_credits(
    mut kill_credits: ResMut<KillCredits>,
    mut match_state: ResMut<MatchState>,
    mut news: MessageWriter<News>,
    player_factions: Res<PlayerFactions>,
    mut units: Query<Learner>,
) {
    for kill in std::mem::take(&mut kill_credits.0) {
        if let Some(tally) = match_state.tally_mut(kill.by).filter(|_| kill.is_counted) {
            tally.units_destroyed += u32::from(!kill.was_building);
            tally.buildings_destroyed += u32::from(kill.was_building);
        }
        let Some(entity) = kill.unit else {
            continue;
        };
        let Ok((team, transform, unit, mut health, mut weapon, mut sight, mut veterancy)) =
            units.get_mut(entity)
        else {
            continue;
        };
        if health.current <= 0.0 {
            continue;
        }
        let faction = player_factions.faction(*team);
        veterancy.experience_points += faction_xp_per_kill(faction);
        let rank = rank_for_experience_points(veterancy.experience_points);
        let Some(def) = registry::entity(unit.id).filter(|_| rank > veterancy.rank) else {
            continue;
        };
        veterancy.rank = rank;
        apply_rank(
            def,
            faction,
            rank,
            &mut health,
            weapon.as_deref_mut(),
            &mut sight,
        );
        let promotion = Happening::Promoted {
            unit: unit.id,
            rank,
        };
        news.write(News::at(*team, promotion, transform.translation));
    }
}

pub(crate) fn update_veterancy_regeneration(
    time: Res<Time>,
    mut units: Query<(&Veterancy, &mut Health, Has<EmpDisabled>), With<Unit>>,
) {
    for (veterancy, mut health, disabled) in &mut units {
        if veterancy.rank == VETERANCY_MAX_RANK
            && !disabled
            && health.current > 0.0
            && health.current < health.max
        {
            let points = health.max * ELITE_REGENERATION * time.delta_secs();
            health.current = (health.current + points).min(health.max);
        }
    }
}

pub(crate) fn veterancy_rank_label(rank: u8) -> &'static str {
    match rank {
        0 => t("新兵", "Rookie"),
        1 => t("老兵", "Veteran"),
        _ => t("精英", "Elite"),
    }
}
