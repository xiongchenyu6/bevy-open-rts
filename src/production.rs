//! Training: what waits in which building, and how a finished unit gets out of it.

use crate::*;

mod construction;
mod placement;
pub(crate) use construction::*;
pub(crate) use placement::*;

/// Jobs that fit into the queue of one building.
pub(crate) const PRODUCTION_QUEUE_LIMIT: usize = 5;
/// Free ground in front of a gate: enough for the widest vehicle.
pub(crate) const GATE_ROOM_M: f32 = 1.3;

/// One unit in training.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct BuildJob {
    pub(crate) team: Team,
    pub(crate) product: &'static str,
    pub(crate) producer: Entity,
    /// Seconds of work left.
    pub(crate) remaining: f32,
    /// What was paid. A cancelled job gives back exactly this.
    pub(crate) cost: registry::Cost,
}

impl BuildJob {
    /// Share of the work that is done.
    pub(crate) fn progress(&self) -> f32 {
        let total = registry::entity(self.product).map_or(1.0, |def| def.build_seconds);
        (1.0 - self.remaining / total.max(0.01)).clamp(0.0, 1.0)
    }
}

/// All jobs of all teams. Those of one building are done one after the other.
#[derive(Resource, Default)]
pub(crate) struct BuildQueue(pub(crate) Vec<BuildJob>);

impl BuildQueue {
    pub(crate) fn of(&self, producer: Entity) -> impl Iterator<Item = &BuildJob> {
        self.0.iter().filter(move |job| job.producer == producer)
    }

    pub(crate) fn length(&self, producer: Entity) -> usize {
        self.of(producer).count()
    }

    /// Pays for units and lines them up where they are ready first.
    pub(crate) fn enqueue(
        &mut self,
        team: Team,
        faction: SkirmishFaction,
        def: &registry::EntityDef,
        producers: &[Entity],
        count: usize,
        economies: &mut Economies,
    ) -> Result<(), Refusal> {
        let cost = faction_unit_cost(Some(faction), def.cost);
        for i in 0..count {
            let shortest = producers
                .iter()
                .map(|producer| (self.length(*producer), *producer))
                .min_by_key(|(length, _)| *length)
                .filter(|(length, _)| *length < PRODUCTION_QUEUE_LIMIT);
            let refusal = match shortest {
                None => Refusal::QueueFull,
                Some(_) if !economies.get_mut(team).spend(cost) => {
                    Refusal::of_missing(economies.get(team), cost)
                }
                Some((_, producer)) => {
                    self.0.push(BuildJob {
                        team,
                        product: def.id,
                        producer,
                        remaining: def.build_seconds,
                        cost,
                    });
                    continue;
                }
            };
            return if i == 0 { Err(refusal) } else { Ok(()) };
        }
        Ok(())
    }

    /// Takes one job out of the queue of a building and gives its price back.
    pub(crate) fn cancel(
        &mut self,
        producer: Entity,
        index: usize,
        economies: &mut Economies,
    ) -> bool {
        let found = self
            .0
            .iter()
            .enumerate()
            .filter(|(_, job)| job.producer == producer)
            .nth(index)
            .map(|(at, _)| at);
        let Some(at) = found else {
            return false;
        };
        let job = self.0.remove(at);
        economies.get_mut(job.team).refund(job.cost);
        true
    }

    pub(crate) fn cancel_all(&mut self, producer: Entity, economies: &mut Economies) {
        while self.cancel(producer, 0, economies) {}
    }
}

/// Whether units come out of this building.
pub(crate) fn is_producer(id: &str) -> bool {
    registry::FACTION_DEFS
        .iter()
        .any(|faction| faction.production_for(id).is_some())
}

/// The place in front of a gate where a body of half this length is out of the building, whose
/// front is `front` away from its middle.
pub(crate) fn gate_place(building: &Transform, front: f32, body: f32) -> Vec3 {
    let out = heading_of(building.rotation);
    building.translation + Vec3::new(out.x, 0.0, out.y) * (front + body + 0.35)
}

pub(crate) fn production_speed(economy: &TeamEconomy, faction: SkirmishFaction) -> f32 {
    let power = if economy.low_power() {
        LOW_POWER_PRODUCTION_SPEED_MULTIPLIER
    } else {
        1.0
    };
    power * faction_production_speed(Some(faction))
}

/// Works on the first job of every building and sends out who is ready.
#[allow(clippy::too_many_arguments)]
pub(crate) fn process_build_queue(
    mut commands: Commands,
    time: Res<Time>,
    grid: Res<NavGrid>,
    bounds: Res<MapBounds>,
    visible_player: Option<Res<VisiblePlayer>>,
    factions: Res<PlayerFactions>,
    (mut queue, mut economies): (ResMut<BuildQueue>, ResMut<Economies>),
    mut next_id: ResMut<NextSpawnId>,
    mut match_state: ResMut<MatchState>,
    mut news: MessageWriter<News>,
    producers: Query<
        (
            &Structure,
            &Team,
            &Transform,
            &Footprint,
            &Health,
            Option<&RallyPoint>,
        ),
        Without<UnderConstruction>,
    >,
    leaving: Query<&Transform, With<LeavingGate>>,
    units: Query<(&Transform, &Footprint, &MovementDomain, Option<&MoveOrder>), With<Unit>>,
    targets: OrderTargets,
    resources: Query<ResourceItem<'_>>,
) {
    let player = visible_player_team(visible_player.as_deref());
    let mut busy = Vec::new();
    let mut i = 0;
    while let Some(job) = queue.0.get(i).copied() {
        let producer =
            producers
                .get(job.producer)
                .ok()
                .filter(|(structure, team, .., health, _)| {
                    **team == job.team
                        && health.current > 0.0
                        && faction_def(factions.slot_faction(job.team))
                            .is_some_and(|faction| faction.can_produce(structure.id, job.product))
                });
        let (Some((_, _, place, body, _, rally)), Some(def)) =
            (producer, registry::entity(job.product))
        else {
            queue.0.remove(i);
            economies.get_mut(job.team).refund(job.cost);
            continue;
        };
        i += 1;
        if busy.contains(&job.producer) {
            continue;
        }
        busy.push(job.producer);
        let faction = factions.slot_faction(job.team);
        let work = time.delta_secs() * production_speed(economies.get(job.team), faction);
        let remaining = (job.remaining - work).max(0.0);
        queue.0[i - 1].remaining = remaining;
        // One at a time through the gate.
        let is_gate_taken = leaving
            .iter()
            .any(|other| body.plot(place).gap(other.translation) < 1.0);
        if remaining > 0.0 || is_gate_taken {
            continue;
        }
        i -= 1;
        queue.0.remove(i);

        let flies = def.domain == registry::MoveDomain::Air;
        let footprint = Footprint::of(def);
        let out = gate_place(place, body.half_length(), footprint.half_length());
        let start = place.translation.lerp(out, if flies { 0.0 } else { 0.3 });
        let unit = spawn_unit(
            &mut commands,
            &mut next_id,
            def.id,
            job.team,
            Some(faction),
            start,
            0,
            player,
        );
        commands
            .entity(unit)
            .try_insert(Transform::from_translation(start).with_rotation(place.rotation));
        if !flies {
            commands.entity(unit).try_insert(LeavingGate { to: out });
        }
        // Also places that somebody is still on the way to.
        let taken = units
            .iter()
            .filter(|(.., domain, _)| **domain == MovementDomain::from_registry(def.domain))
            .map(|(transform, body, _, order)| {
                let plot = body.plot(transform);
                let goal = order.filter(|order| order.within <= 0.0);
                let at = goal.map_or(plot.at, |order| order.target.at);
                Plot { at, ..plot }
            })
            .collect::<Vec<_>>();
        let order = first_order(def, job.team, out, rally, &targets).unwrap_or_else(|| {
            let ore = (def.resource_capacity > 0)
                .then(|| nearest_resource(out, None, &resources))
                .flatten();
            if let Some(target) = ore {
                let state = HarvestState::MovingToResource;
                return UnitQueuedOrder::Harvest { target, state };
            }
            let onward = out + (out - place.translation).normalize_or_zero() * 1.6;
            UnitQueuedOrder::Move(bounds.clamp_ground_point(onward, def.radius))
        });
        let order = match order {
            UnitQueuedOrder::Move(to) if !flies => {
                let ahead = (to - out).xz().normalize_or(Vec2::Y);
                let wanted = Plot {
                    at: to,
                    ahead,
                    body: footprint,
                };
                UnitQueuedOrder::Move(grid.free_place(out, wanted, &taken))
            }
            order => order,
        };
        issue_unit_order(&mut commands, unit, order);
        if let Some(tally) = match_state.tally_mut(job.team) {
            tally.units_made += 1;
        }
        news.write(News::at(job.team, Happening::UnitReady(def.id), out));
    }
}

/// What the rally point of a building tells a new unit to do.
fn first_order(
    def: &registry::EntityDef,
    team: Team,
    out: Vec3,
    rally: Option<&RallyPoint>,
    targets: &OrderTargets,
) -> Option<UnitQueuedOrder> {
    let rally = rally?;
    let place = rally.target?;
    let context = UnitOrderContext {
        force_move: false,
        attack_move: rally.mode == RallyMode::AttackMove,
        patrol: false,
        origin: out,
        destination: place,
    };
    desired_order_for_selected_unit(
        &Unit::of(def),
        targets.choices(team, rally.target_unit),
        context,
    )
}

#[cfg(test)]
mod tests;
