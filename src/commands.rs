//! What players tell their side to do.
//!
//! The interface, the computer players and the network all say it in the same words, and
//! [`carry_out_commands`] is the only place that acts on them. It trusts nobody: a team moves only
//! what it owns, and does only what it can pay for and has the buildings for.

use crate::*;

/// One command is about this many things at most.
const MOST_THINGS: usize = 400;

/// On the network things go by their [`StableId`].
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub(crate) enum PlayerCommand<Name = Entity> {
    /// One order for each unit; with `queue` behind the ones it already has.
    Orders {
        orders: Vec<(Name, UnitQueuedOrder<Name>)>,
        queue: bool,
    },
    Units {
        units: Vec<Name>,
        action: UnitAction,
    },
    Rally {
        producers: Vec<Name>,
        #[serde(with = "as_numbers")]
        place: Vec3,
        target: Option<Name>,
        mode: RallyMode,
    },
    Train {
        producers: Vec<Name>,
        #[serde(deserialize_with = "known_id")]
        product: Id,
        count: usize,
    },
    CancelTraining {
        producer: Name,
        index: usize,
    },
    /// Without builders the nearest worker comes.
    Place {
        builders: Vec<Name>,
        #[serde(deserialize_with = "known_id")]
        structure: Id,
        #[serde(with = "as_numbers")]
        place: Vec3,
        yaw: f32,
    },
    Buildings {
        buildings: Vec<Name>,
        action: BuildingAction,
    },
    Power {
        power: SupportPowerKind,
        #[serde(with = "as_numbers")]
        target: Vec3,
    },
    Surrender,
}

impl<Name: Copy> PlayerCommand<Name> {
    /// The same command with other names for things. Things without a name are left out.
    pub(crate) fn with_names<Other>(
        &self,
        name: impl Fn(Name) -> Option<Other>,
    ) -> Option<PlayerCommand<Other>> {
        let all = |things: &[Name]| things.iter().filter_map(|thing| name(*thing)).collect();
        Some(match self {
            Self::Orders { orders, queue } => PlayerCommand::Orders {
                orders: orders
                    .iter()
                    .filter_map(|(unit, order)| Some((name(*unit)?, order.with_targets(&name)?)))
                    .collect(),
                queue: *queue,
            },
            Self::Units { units, action } => PlayerCommand::Units {
                units: all(units),
                action: *action,
            },
            Self::Rally {
                producers,
                place,
                target,
                mode,
            } => PlayerCommand::Rally {
                producers: all(producers),
                place: *place,
                target: target.and_then(&name),
                mode: *mode,
            },
            Self::Train {
                producers,
                product,
                count,
            } => PlayerCommand::Train {
                producers: all(producers),
                product,
                count: *count,
            },
            Self::CancelTraining { producer, index } => PlayerCommand::CancelTraining {
                producer: name(*producer)?,
                index: *index,
            },
            Self::Place {
                builders,
                structure,
                place,
                yaw,
            } => PlayerCommand::Place {
                builders: all(builders),
                structure,
                place: *place,
                yaw: *yaw,
            },
            Self::Buildings { buildings, action } => PlayerCommand::Buildings {
                buildings: all(buildings),
                action: *action,
            },
            Self::Power { power, target } => PlayerCommand::Power {
                power: *power,
                target: *target,
            },
            Self::Surrender => PlayerCommand::Surrender,
        })
    }

    /// Whether it has a sensible size and real numbers. For commands that come from outside.
    pub(crate) fn is_sound(&self) -> bool {
        let is_small = |things: &[Name]| things.len() <= MOST_THINGS;
        match self {
            Self::Orders { orders, .. } => {
                orders.len() <= MOST_THINGS && orders.iter().all(|(_, order)| order.is_finite())
            }
            Self::Units { units: things, .. }
            | Self::Train {
                producers: things, ..
            }
            | Self::Buildings {
                buildings: things, ..
            } => is_small(things),
            Self::Rally {
                producers, place, ..
            } => is_small(producers) && place.is_finite(),
            Self::Place {
                builders,
                place,
                yaw,
                ..
            } => is_small(builders) && place.is_finite() && yaw.is_finite(),
            Self::Power { target, .. } => target.is_finite(),
            Self::CancelTraining { .. } | Self::Surrender => true,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub(crate) enum UnitAction {
    Stop,
    /// Hold the position, or let go of it when all of them hold already.
    Hold,
    Scatter,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub(crate) enum BuildingAction {
    /// Also gives up a building site.
    Sell,
    Repair,
}

#[derive(Message, Clone, Debug)]
pub(crate) struct TeamCommand {
    pub(crate) team: Team,
    pub(crate) command: PlayerCommand,
}

/// Why a command could not be carried out.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub(crate) enum Refusal {
    NoOre,
    NoCrystal,
    QueueFull,
    NotAvailable,
    NoWorker,
    Site(SiteProblem),
}

impl Refusal {
    pub(crate) fn of_missing(economy: &TeamEconomy, cost: registry::Cost) -> Self {
        if economy.ore < cost.ore {
            Self::NoOre
        } else {
            Self::NoCrystal
        }
    }

    pub(crate) fn text(self) -> &'static str {
        match self {
            Self::NoOre => t("矿石不足", "Not enough ore"),
            Self::NoCrystal => t("水晶不足", "Not enough crystal"),
            Self::QueueFull => t("生产队列已满", "The queue is full"),
            Self::NotAvailable => t("暂时不可用", "Not available yet"),
            Self::NoWorker => t("没有可用的工程车", "No worker available to build it"),
            Self::Site(problem) => problem.text(),
        }
    }
}

type BuildingItem<'a> = (
    &'a Team,
    &'a Structure,
    &'a Transform,
    &'a Health,
    Option<&'a UnderConstruction>,
    Has<ManualStructureRepair>,
);

/// What commands need to know and to change.
#[derive(SystemParam)]
pub(crate) struct CommandWorld<'w, 's> {
    commands: Commands<'w, 's>,
    bounds: Res<'w, MapBounds>,
    factions: Res<'w, PlayerFactions>,
    visible_player: Option<Res<'w, VisiblePlayer>>,
    economies: ResMut<'w, Economies>,
    queue: ResMut<'w, BuildQueue>,
    match_state: ResMut<'w, MatchState>,
    next_id: ResMut<'w, NextSpawnId>,
    cooldowns: ResMut<'w, SupportCooldowns>,
    news: MessageWriter<'w, News>,
    units: Query<
        'w,
        's,
        (
            Entity,
            &'static Team,
            &'static Unit,
            &'static Transform,
            &'static Health,
            &'static HoldPosition,
            Option<&'static HarvestOrder>,
            Has<ConstructOrder>,
        ),
        Without<Structure>,
    >,
    buildings: Query<'w, 's, BuildingItem<'static>>,
    rally_points: Query<'w, 's, &'static mut RallyPoint>,
    targets: OrderTargets<'w, 's>,
    sites: BuildingSites<'w, 's>,
}

pub(crate) fn carry_out_commands(mut told: MessageReader<TeamCommand>, mut world: CommandWorld) {
    // Sites of this frame that the queries do not know yet.
    let mut new_sites = Vec::new();
    for TeamCommand { team, command } in told.read() {
        if team.economy_index().is_none() {
            continue;
        }
        if let Err(why) = world.carry_out(*team, command, &mut new_sites) {
            world.news.write(News::new(*team, Happening::Refused(why)));
        }
    }
}

impl CommandWorld<'_, '_> {
    fn carry_out(
        &mut self,
        team: Team,
        command: &PlayerCommand,
        new_sites: &mut Vec<Plot>,
    ) -> Result<(), Refusal> {
        match command {
            PlayerCommand::Orders { orders, queue } => {
                self.give_orders(team, orders, *queue);
                Ok(())
            }
            PlayerCommand::Units { units, action } => {
                self.act(team, units, *action);
                Ok(())
            }
            PlayerCommand::Rally {
                producers,
                place,
                target,
                mode,
            } => {
                self.set_rally_points(team, producers, *place, *target, *mode);
                Ok(())
            }
            PlayerCommand::Train {
                producers,
                product,
                count,
            } => self.train(team, producers, product, *count),
            PlayerCommand::CancelTraining { producer, index } => {
                if self.owned_building(team, *producer).is_some() {
                    self.queue.cancel(*producer, *index, &mut self.economies);
                }
                Ok(())
            }
            PlayerCommand::Place {
                builders,
                structure,
                place,
                yaw,
            } => self.place(team, builders, structure, *place, *yaw, new_sites),
            PlayerCommand::Buildings { buildings, action } => {
                buildings.iter().try_for_each(|building| match action {
                    BuildingAction::Sell => {
                        self.sell(team, *building);
                        Ok(())
                    }
                    BuildingAction::Repair => self.repair(team, *building),
                })
            }
            PlayerCommand::Power { power, target } => self.use_power(team, *power, *target),
            PlayerCommand::Surrender => {
                self.match_state.go_out(team, Fate::Surrendered);
                Ok(())
            }
        }
    }

    fn is_own_unit(&self, team: Team, unit: Entity) -> bool {
        self.units
            .get(unit)
            .is_ok_and(|(_, owner, _, _, health, ..)| *owner == team && health.current > 0.0)
    }

    fn owned_building(
        &self,
        team: Team,
        building: Entity,
    ) -> Option<(
        &'static registry::EntityDef,
        Health,
        Option<UnderConstruction>,
        bool,
    )> {
        let (owner, structure, _, health, construction, repairs) =
            self.buildings.get(building).ok()?;
        let def = registry::entity(structure.id)?;
        (*owner == team && health.current > 0.0).then_some((
            def,
            *health,
            construction.copied(),
            repairs,
        ))
    }

    fn give_orders(&mut self, team: Team, orders: &[(Entity, UnitQueuedOrder)], queue: bool) {
        for (unit, order) in orders {
            let Ok((_, owner, kind, transform, health, ..)) = self.units.get(*unit) else {
                continue;
            };
            if *owner != team || health.current <= 0.0 {
                continue;
            }
            let here = transform.translation;
            if let Some(order) = self.allowed(team, *unit, kind, here, order) {
                issue_or_queue_unit_order(&mut self.commands, *unit, order, queue);
                self.commands
                    .entity(*unit)
                    .try_insert(HoldPosition { enabled: false });
            }
        }
    }

    /// The order as this unit can carry it out.
    fn allowed(
        &self,
        team: Team,
        unit: Entity,
        kind: &Unit,
        here: Vec3,
        order: &UnitQueuedOrder,
    ) -> Option<UnitQueuedOrder> {
        let place = |place: Vec3| validated_terrain_target_in_bounds(place, *self.bounds);
        let good_for = |target: Entity| {
            let choices = self.targets.choices(team, Some(target));
            (target != unit).then_some(choices)
        };
        let moves = kind.speed > 0.0;
        let fits = match *order {
            UnitQueuedOrder::Move(to) => {
                return place(to).filter(|_| moves).map(UnitQueuedOrder::Move);
            }
            UnitQueuedOrder::AttackMove(to) => {
                return place(to).filter(|_| moves).map(UnitQueuedOrder::AttackMove);
            }
            UnitQueuedOrder::Patrol {
                origin,
                destination,
            } => {
                let origin = place(origin).unwrap_or(here);
                return place(destination).filter(|_| moves).map(|destination| {
                    UnitQueuedOrder::Patrol {
                        origin,
                        destination,
                    }
                });
            }
            UnitQueuedOrder::Attack(target) => {
                let is_armed = registry::entity(kind.id).is_some_and(|def| def.weapon.is_some());
                is_armed && good_for(target)?.enemy_target.is_some()
            }
            UnitQueuedOrder::Capture(target) => {
                can_unit_capture(kind) && good_for(target)?.capture_target.is_some()
            }
            UnitQueuedOrder::Garrison(target) => {
                can_unit_garrison(kind) && good_for(target)?.garrison_target.is_some()
            }
            UnitQueuedOrder::Harvest { target, state } => {
                let choices = good_for(target)?;
                let goal = match state {
                    HarvestState::MovingToDropoff => choices.resource_dropoff_target,
                    _ => choices.resource_target,
                };
                can_unit_collect_resources(kind) && goal.is_some()
            }
            UnitQueuedOrder::Repair(target) => {
                repair_capability(kind).is_some() && good_for(target)?.repair_target.is_some()
            }
            UnitQueuedOrder::Construct(target) => {
                can_unit_construct_structures(kind) && good_for(target)?.construct_target.is_some()
            }
            UnitQueuedOrder::Follow(target) => moves && good_for(target)?.follow_target.is_some(),
            UnitQueuedOrder::ForceFollow(target) => moves && good_for(target)?.anything().is_some(),
        };
        fits.then(|| order.clone())
    }

    fn act(&mut self, team: Team, units: &[Entity], action: UnitAction) {
        let units = units
            .iter()
            .copied()
            .filter(|unit| self.is_own_unit(team, *unit))
            .collect::<Vec<_>>();
        match action {
            UnitAction::Stop => {
                stop_units(&mut self.commands, units);
            }
            UnitAction::Hold => {
                let units = self
                    .units
                    .iter_many(&units)
                    .map(|(entity, _, unit, _, _, hold, ..)| (entity, unit, hold));
                toggle_hold_position(&mut self.commands, units);
            }
            UnitAction::Scatter => {
                let units = self
                    .units
                    .iter_many(&units)
                    .filter(|(_, _, unit, ..)| unit.speed > 0.0)
                    .map(|(entity, _, _, transform, ..)| (entity, transform.translation))
                    .collect::<Vec<_>>();
                scatter_units(&mut self.commands, &units, *self.bounds);
            }
        }
    }

    fn set_rally_points(
        &mut self,
        team: Team,
        producers: &[Entity],
        place: Vec3,
        target: Option<Entity>,
        mode: RallyMode,
    ) {
        let target = target
            .filter(|target| self.targets.is_rally_target(team, *target))
            .and_then(|target| Some((target, self.targets.place_of(target)?)));
        for producer in producers {
            if self.owned_building(team, *producer).is_none() {
                continue;
            }
            if let Ok(mut rally) = self.rally_points.get_mut(*producer) {
                apply_rally_point_command_in_bounds(&mut rally, place, target, mode, *self.bounds);
            }
        }
    }

    fn train(
        &mut self,
        team: Team,
        producers: &[Entity],
        product: &str,
        count: usize,
    ) -> Result<(), Refusal> {
        let faction = self.factions.slot_faction(team);
        let def = registry::entity(product).ok_or(Refusal::NotAvailable)?;
        let can_produce =
            |id: &str| faction_def(faction).is_some_and(|faction| faction.can_produce(id, product));
        let producers = producers
            .iter()
            .copied()
            .filter(|producer| {
                self.owned_building(team, *producer)
                    .is_some_and(|(def, _, site, _)| site.is_none() && can_produce(def.id))
            })
            .collect::<Vec<_>>();
        if producers.is_empty() || !requirements_met(def, team, &self.sites.structures) {
            return Err(Refusal::NotAvailable);
        }
        let count = count.min(PRODUCTION_QUEUE_LIMIT * producers.len());
        self.queue
            .enqueue(team, faction, def, &producers, count, &mut self.economies)?;
        self.news.write(News::new(team, Happening::TrainingStarted));
        Ok(())
    }

    fn place(
        &mut self,
        team: Team,
        builders: &[Entity],
        structure: &str,
        place: Vec3,
        yaw: f32,
        new_sites: &mut Vec<Plot>,
    ) -> Result<(), Refusal> {
        let faction = self.factions.slot_faction(team);
        let def = registry::entity(structure).ok_or(Refusal::NotAvailable)?;
        if !place.is_finite() || !yaw.is_finite() {
            return Err(Refusal::NotAvailable);
        }
        let mut builders = builders
            .iter()
            .copied()
            .filter(|unit| {
                self.is_own_unit(team, *unit)
                    && self
                        .units
                        .get(*unit)
                        .is_ok_and(|(_, _, unit, ..)| can_unit_construct_structures(unit))
            })
            .collect::<Vec<_>>();
        if builders.is_empty() {
            builders.extend(self.best_builder(team, place));
        }
        if builders.is_empty() {
            return Err(Refusal::NoWorker);
        }
        self.sites
            .check(team, faction, def, place, yaw, &self.economies)
            .map_err(|problem| match problem {
                SiteProblem::NoResources => Refusal::of_missing(self.economies.get(team), def.cost),
                problem => Refusal::Site(problem),
            })?;
        let plan = plan_plot(def, place, yaw);
        if new_sites.iter().any(|other| other.room_to(&plan) < 0.0) {
            return Err(Refusal::Site(SiteProblem::Occupied));
        }
        if !self.economies.get_mut(team).spend(def.cost) {
            return Err(Refusal::of_missing(self.economies.get(team), def.cost));
        }
        new_sites.push(plan);
        let viewer = self
            .visible_player
            .as_deref()
            .map_or(team, |player| player.team);
        let site = spawn_construction_site(
            &mut self.commands,
            &mut self.next_id,
            def,
            team,
            faction,
            place,
            yaw,
            viewer,
        );
        for builder in builders {
            // Afterwards it goes on with what it was gathering.
            let ore = self
                .units
                .get(builder)
                .ok()
                .and_then(|item| item.6?.resource);
            let build = UnitQueuedOrder::Construct(site);
            issue_or_queue_unit_order(&mut self.commands, builder, build, false);
            if let Some(target) = ore {
                let state = HarvestState::MovingToResource;
                let harvest = UnitQueuedOrder::Harvest { target, state };
                issue_or_queue_unit_order(&mut self.commands, builder, harvest, true);
            }
        }
        self.news
            .write(News::at(team, Happening::SiteStarted, place));
        Ok(())
    }

    /// The nearest worker that is not building something already.
    fn best_builder(&self, team: Team, place: Vec3) -> Option<Entity> {
        self.units
            .iter()
            .filter(|(_, owner, unit, _, health, ..)| {
                **owner == team && health.current > 0.0 && can_unit_construct_structures(unit)
            })
            .map(|(entity, _, _, transform, _, _, _, builds)| {
                let detour = if builds { 60.0 } else { 0.0 };
                (entity, xz_distance(transform.translation, place) + detour)
            })
            .min_by(|a, b| a.1.total_cmp(&b.1))
            .map(|(entity, _)| entity)
    }

    fn sell(&mut self, team: Team, building: Entity) {
        let Some((def, health, site, _)) = self.owned_building(team, building) else {
            return;
        };
        self.queue.cancel_all(building, &mut self.economies);
        let refund = structure_refund(def, &health, site.as_ref());
        self.economies.get_mut(team).refund(refund);
        self.commands.entity(building).try_despawn();
        let what = match site {
            Some(_) => Happening::SiteGivenUp,
            None => Happening::BuildingSold,
        };
        self.news.write(News::new(team, what));
    }

    fn repair(&mut self, team: Team, building: Entity) -> Result<(), Refusal> {
        let Some((def, health, None, false)) = self.owned_building(team, building) else {
            return Ok(());
        };
        if health.current >= health.max {
            return Ok(());
        }
        let cost = structure_repair_cost(def, &health);
        if !self.economies.get_mut(team).spend(cost) {
            return Err(Refusal::of_missing(self.economies.get(team), cost));
        }
        self.commands
            .entity(building)
            .try_insert(ManualStructureRepair {
                points_remaining: health.max - health.current,
            });
        self.news.write(News::new(team, Happening::RepairStarted));
        Ok(())
    }

    fn use_power(
        &mut self,
        team: Team,
        power: SupportPowerKind,
        target: Vec3,
    ) -> Result<(), Refusal> {
        let target = validated_terrain_target_in_bounds(target, *self.bounds)
            .ok_or(Refusal::NotAvailable)?;
        let is_used = activate_support_power(
            &mut self.commands,
            &mut self.next_id,
            target,
            power,
            team,
            self.factions.slot_faction(team),
            &self.economies,
            &mut self.cooldowns,
            &self.sites.structures,
        );
        if !is_used {
            return Err(Refusal::NotAvailable);
        }
        self.news
            .write(News::at(team, Happening::PowerUsed(power), target));
        Ok(())
    }
}

#[cfg(test)]
mod tests;
