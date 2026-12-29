//! Supply crates: whoever gets there first has what is in them.

use crate::*;

const PICKUP_RADIUS_M: f32 = 0.85;
const HELP_RADIUS_M: f32 = 4.5;
const CRATE_ORE: i32 = 600;
const CRATE_CRYSTAL: i32 = 60;
/// Share of the full health.
const CRATE_REPAIR: f32 = 0.5;

#[derive(Clone, Copy)]
pub(crate) struct SupplyCrateSpec {
    pub(crate) effect: SupplyCrateEffect,
    pub(crate) position: (f32, f32),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub(crate) enum SupplyCrateEffect {
    Resources,
    Repair,
    Veterancy,
}

impl SupplyCrateEffect {
    pub(crate) fn label(self) -> &'static str {
        match self {
            Self::Resources => t("资源补给", "Resource crate"),
            Self::Repair => t("维修补给", "Repair crate"),
            Self::Veterancy => t("老兵补给", "Veterancy crate"),
        }
    }
}

#[derive(Component, Clone, Copy)]
pub(crate) struct SupplyCrate {
    pub(crate) effect: SupplyCrateEffect,
}

pub(crate) fn setup_supply_crates(
    commands: &mut Commands,
    next_id: &mut NextSpawnId,
    map: &SkirmishMapDef,
) {
    for spec in map.supply_crates {
        let place = map_local_to_world(map, spec.position);
        spawn_supply_crate(commands, next_id, spec.effect, place);
    }
}

pub(crate) fn spawn_supply_crate(
    commands: &mut Commands,
    next_id: &mut NextSpawnId,
    effect: SupplyCrateEffect,
    position: Vec3,
) -> Entity {
    commands
        .spawn((
            Name::new(effect.label()),
            Transform::from_translation(position),
            SupplyCrate { effect },
            Team::Neutral,
            Footprint::disc(PICKUP_RADIUS_M),
            next_id.take(),
            VisibilityState { visible: false },
            MatchScopedEntity,
        ))
        .id()
}

type FinderItem<'a> = (
    Entity,
    &'a Team,
    &'a Transform,
    &'a Footprint,
    &'a Unit,
    &'a mut Health,
    Option<&'a mut Weapon>,
    &'a mut VisionRadius,
    &'a mut Veterancy,
);

pub(crate) fn collect_supply_crates(
    mut commands: Commands,
    mut economies: ResMut<Economies>,
    relations: Res<TeamRelations>,
    factions: Res<PlayerFactions>,
    mut news: MessageWriter<News>,
    crates: Query<(Entity, &Transform, &SupplyCrate)>,
    mut units: Query<FinderItem<'_>>,
) {
    for (crate_entity, place, supply_crate) in &crates {
        let gap =
            |transform: &Transform, body: &Footprint| body.plot(transform).gap(place.translation);
        let finder = units
            .iter()
            .filter(|(_, team, transform, body, unit, health, ..)| {
                team.economy_index().is_some()
                    && health.current > 0.0
                    && unit.speed > 0.0
                    && gap(transform, body) <= PICKUP_RADIUS_M
            })
            .min_by(|a, b| gap(a.2, a.3).total_cmp(&gap(b.2, b.3)))
            .map(|(_, team, ..)| *team);
        let Some(team) = finder else {
            continue;
        };
        if supply_crate.effect == SupplyCrateEffect::Resources {
            let economy = economies.get_mut(team);
            economy.ore += CRATE_ORE;
            economy.crystal += CRATE_CRYSTAL;
        } else {
            for (_, owner, transform, body, unit, mut health, weapon, mut sight, mut veterancy) in
                &mut units
            {
                if !relations.are_allied(team, *owner)
                    || health.current <= 0.0
                    || gap(transform, body) > HELP_RADIUS_M
                {
                    continue;
                }
                if supply_crate.effect == SupplyCrateEffect::Repair {
                    health.current = (health.current + health.max * CRATE_REPAIR).min(health.max);
                } else if let Some(def) = registry::entity(unit.id)
                    .filter(|def| def.weapon.is_some() && veterancy.rank < VETERANCY_MAX_RANK)
                {
                    veterancy.rank += 1;
                    veterancy.experience_points = kills_for_rank(veterancy.rank);
                    let weapon = weapon.map(|weapon| weapon.into_inner());
                    let faction = factions.faction(*owner);
                    apply_rank(
                        def,
                        faction,
                        veterancy.rank,
                        &mut health,
                        weapon,
                        &mut sight,
                    );
                }
            }
        }
        news.write(News::at(
            team,
            Happening::CrateFound(supply_crate.effect),
            place.translation,
        ));
        commands.entity(crate_entity).try_despawn();
    }
}
