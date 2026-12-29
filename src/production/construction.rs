//! Building sites: workers raise them, damage sets them back, and they can be given up.

use crate::*;

/// A site starts with this share of its health.
const FIRST_HEALTH: f32 = 0.08;
/// Every further worker adds this share of the pace of the first one.
const HELPER_PACE: f32 = 0.5;
const STRUCTURE_SELL_REFUND_RATIO: f32 = 0.5;
/// Workers who are done with a building take over a site this close that nobody works on.
const NEXT_SITE_M: f32 = 16.0;

#[derive(Component, Clone, Copy)]
pub(crate) struct UnderConstruction {
    /// Seconds of work of one worker.
    pub(crate) remaining: f32,
    pub(crate) total: f32,
    pub(crate) cost: registry::Cost,
}

impl UnderConstruction {
    /// Share of the work that is done.
    pub(crate) fn progress(self) -> f32 {
        (1.0 - self.remaining / self.total.max(0.01)).clamp(0.0, 1.0)
    }

    fn work(&mut self, health: &mut Health, seconds: f32) {
        let health_at = |progress: f32| health.max * FIRST_HEALTH.lerp(1.0, progress);
        let damage = (health_at(self.progress()) - health.current).max(0.0);
        self.remaining = (self.remaining - seconds).max(0.0);
        health.current = (health_at(self.progress()) - damage).clamp(0.0, health.max);
    }
}

#[derive(Component, Clone, Copy)]
pub(crate) struct ConstructOrder {
    pub(crate) target: Entity,
    /// What the worker gathered before.
    pub(crate) dug_for: Option<ResourceKind>,
}

#[derive(Component, Clone, Copy)]
pub(crate) struct RepairOrder {
    pub(crate) target: Entity,
}

pub(crate) fn structure_is_constructed(under_construction: Option<&UnderConstruction>) -> bool {
    under_construction.is_none()
}

pub(crate) fn can_unit_construct_structures(unit: &Unit) -> bool {
    unit.id == "Worker"
}

/// Puts up a site that waits for workers.
pub(crate) fn spawn_construction_site(
    commands: &mut Commands,
    next_id: &mut NextSpawnId,
    def: &registry::EntityDef,
    team: Team,
    faction: SkirmishFaction,
    place: Vec3,
    yaw: f32,
    visible_team: Team,
) -> Entity {
    let site = spawn_structure(
        commands,
        next_id,
        def.id,
        team,
        Some(faction),
        place,
        yaw,
        visible_team,
    );
    commands.entity(site).try_insert((
        UnderConstruction {
            remaining: def.build_seconds,
            total: def.build_seconds,
            cost: def.cost,
        },
        Health {
            current: def.health * FIRST_HEALTH,
            max: def.health,
        },
    ));
    site
}

/// Brings workers to their sites and lets them work there.
pub(crate) fn update_construct_orders(
    mut commands: Commands,
    time: Res<Time>,
    workers: Query<
        (
            Entity,
            &Team,
            &Transform,
            &Footprint,
            &ConstructOrder,
            Option<&MoveOrder>,
        ),
        (With<Unit>, Without<EmpDisabled>),
    >,
    mut sites: Query<
        (
            &Team,
            &Transform,
            &Footprint,
            &mut Health,
            &mut UnderConstruction,
        ),
        With<Structure>,
    >,
) {
    let mut at_work: Vec<(Entity, u32)> = Vec::new();
    for (entity, team, transform, body, order, walk) in &workers {
        let site = sites
            .get(order.target)
            .ok()
            .filter(|(owner, _, _, health, _)| *owner == team && health.current > 0.0);
        let Some((_, place, site_body, ..)) = site else {
            commands
                .entity(entity)
                .try_remove::<(ConstructOrder, MoveOrder)>();
            continue;
        };
        let (here, there) = (body.plot(transform), site_body.plot(place));
        if !approach(&mut commands, entity, here, there, walk) {
            continue;
        }
        match at_work.iter_mut().find(|(site, _)| *site == order.target) {
            Some((_, count)) => *count += 1,
            None => at_work.push((order.target, 1)),
        }
    }
    for (site, count) in at_work {
        if let Ok((_, _, _, mut health, mut construction)) = sites.get_mut(site) {
            let pace = 1.0 + HELPER_PACE * (count - 1) as f32;
            construction.work(&mut health, time.delta_secs() * pace);
        }
    }
}

/// Opens buildings that are finished, and sends their workers on. A new refinery brings another
/// worker along.
#[allow(clippy::too_many_arguments)]
pub(crate) fn finish_construction(
    mut commands: Commands,
    grid: Res<NavGrid>,
    visible_player: Option<Res<VisiblePlayer>>,
    factions: Res<PlayerFactions>,
    mut next_id: ResMut<NextSpawnId>,
    mut match_state: ResMut<MatchState>,
    mut news: MessageWriter<News>,
    sites: Query<(
        Entity,
        &Structure,
        &Team,
        &Transform,
        &Footprint,
        &Health,
        &UnderConstruction,
    )>,
    builders: Query<(Entity, &Transform, &ConstructOrder, Has<OrderQueue>)>,
    resources: Query<ResourceItem<'_>>,
    harvesters: Query<&HarvestOrder>,
) {
    let player = visible_player_team(visible_player.as_deref());
    let dig = |here: Vec3, kind: Option<ResourceKind>| {
        let target = free_resource(here, kind, &resources, &harvesters)?;
        let state = HarvestState::MovingToResource;
        Some(UnitQueuedOrder::Harvest { target, state })
    };
    for (entity, structure, team, transform, body, health, construction) in &sites {
        if construction.remaining > 0.0 || health.current <= 0.0 {
            continue;
        }
        commands.entity(entity).try_remove::<UnderConstruction>();
        let faction = factions.slot_faction(*team);
        if structure.id == "Refinery"
            && let Some(def) = registry::entity("Worker")
        {
            let worker = Footprint::of(def);
            let out = gate_place(transform, body.half_length(), worker.half_length());
            let place = grid.free_place(out, Plot::disc(out, worker.half_width()), &[]);
            let worker = spawn_unit(
                &mut commands,
                &mut next_id,
                def.id,
                *team,
                Some(faction),
                place,
                0,
                player,
            );
            if let Some(order) = dig(place, None) {
                issue_unit_order(&mut commands, worker, order);
            }
        }
        // Whoever has no other orders raises the next building close by, or gathers.
        for (worker, place, done, has_orders) in &builders {
            if done.target != entity || has_orders {
                continue;
            }
            let here = place.translation;
            let is_abandoned = |site: Entity| builders.iter().all(|other| other.2.target != site);
            let next = sites
                .iter()
                .filter(|(site, _, owner, .., construction)| {
                    *owner == team && construction.remaining > 0.0 && is_abandoned(*site)
                })
                .map(|(site, _, _, place, ..)| (xz_distance(place.translation, here), site))
                .filter(|(far, _)| *far <= NEXT_SITE_M)
                .min_by(|a, b| a.0.total_cmp(&b.0));
            let order = match next {
                Some((_, site)) => Some(UnitQueuedOrder::Construct(site)),
                None => dig(here, done.dug_for).or_else(|| dig(here, None)),
            };
            if let Some(order) = order {
                issue_unit_order(&mut commands, worker, order);
            }
        }
        if let Some(tally) = match_state.tally_mut(*team) {
            tally.buildings_made += 1;
        }
        let ready = Happening::BuildingReady(structure.id);
        news.write(News::at(*team, ready, transform.translation));
    }
}

/// What the owner gets back for a building: everything for a site, half for a building, less when
/// it is damaged.
pub(crate) fn structure_refund(
    def: &registry::EntityDef,
    health: &Health,
    construction: Option<&UnderConstruction>,
) -> registry::Cost {
    if let Some(construction) = construction {
        return construction.cost;
    }
    let share = STRUCTURE_SELL_REFUND_RATIO * health.ratio();
    registry::Cost {
        ore: (def.cost.ore as f32 * share).ceil() as i32,
        crystal: (def.cost.crystal as f32 * share).ceil() as i32,
    }
}

/// Nobody stays inside a wall that has just been raised around them.
pub(crate) fn step_out_of_walls(
    mut commands: Commands,
    grid: Res<NavGrid>,
    mut seen: Local<u64>,
    idle: Query<
        (Entity, &Transform, &Footprint, &MovementDomain),
        (With<Unit>, Without<MoveOrder>, Without<LeavingGate>),
    >,
) {
    if *seen == grid.version {
        return;
    }
    *seen = grid.version;
    let mut taken = Vec::new();
    for (entity, transform, body, domain) in &idle {
        let here = transform.translation;
        if *domain == MovementDomain::Air || grid.fits(here, body.half_width() * 0.9) {
            continue;
        }
        let place = grid.free_place(here, body.plot(transform), &taken);
        taken.push(Plot {
            at: place,
            ..body.plot(transform)
        });
        commands.entity(entity).try_insert(MoveOrder::to(place));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_site_keeps_its_damage_while_it_grows() {
        let mut site = UnderConstruction {
            remaining: 10.0,
            total: 10.0,
            cost: registry::Cost::default(),
        };
        let mut health = Health {
            current: 80.0,
            max: 1000.0,
        };
        site.work(&mut health, 5.0);
        assert!((health.current - 540.0).abs() < 1.0);
        health.current -= 200.0;
        site.work(&mut health, 5.0);
        assert!((health.current - 800.0).abs() < 1.0);
        assert_eq!(site.progress(), 1.0);
    }

    #[test]
    fn a_site_is_paid_back_in_full_and_a_building_by_half() {
        let def = registry::entity("Barracks").unwrap();
        let half = Health {
            current: def.health * 0.5,
            max: def.health,
        };
        let site = UnderConstruction {
            remaining: 1.0,
            total: 2.0,
            cost: def.cost,
        };
        assert_eq!(structure_refund(def, &half, Some(&site)), def.cost);
        assert_eq!(
            structure_refund(def, &Health::new(def.health), None).ore,
            def.cost.ore / 2
        );
        assert_eq!(
            structure_refund(def, &half, None).ore,
            (def.cost.ore + 3) / 4
        );
    }
}
