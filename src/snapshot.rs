//! A match as plain data. Saved games and the network share it.
//!
//! [`take_battlefield`] writes down everything that happens on the map; [`put_battlefield`] makes
//! the world what was written down. Things keep their [`StableId`] on the way.

use std::collections::{HashMap, HashSet};

use crate::*;

/// Names a thing for as long as the match lasts, in saved games and for every player online.
#[derive(
    Component, Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize,
)]
pub(crate) struct StableId(pub(crate) u32);

/// The next free [`StableId`].
#[derive(Resource, Default)]
pub(crate) struct NextSpawnId(pub(crate) u32);

impl NextSpawnId {
    pub(crate) fn take(&mut self) -> StableId {
        self.0 += 1;
        StableId(self.0)
    }
}

/// Writes a `Vec3` as three numbers.
pub(crate) mod as_numbers {
    use super::*;

    pub(crate) fn serialize<S: serde::Serializer>(place: &Vec3, to: S) -> Result<S::Ok, S::Error> {
        place.to_array().serialize(to)
    }

    pub(crate) fn deserialize<'de, D: serde::Deserializer<'de>>(from: D) -> Result<Vec3, D::Error> {
        <[f32; 3]>::deserialize(from).map(Vec3::from_array)
    }
}

/// Reads the id of something that exists in this version of the game.
pub(crate) fn known_id<'de, D: serde::Deserializer<'de>>(from: D) -> Result<Id, D::Error> {
    let id = String::deserialize(from)?;
    let def = registry::entity(&id);
    def.map(|def| def.id)
        .ok_or_else(|| serde::de::Error::custom(format!("unknown id {id}")))
}

/// Everything that both a saved game and another player have to know about a running match.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub(crate) struct Battlefield {
    pub(crate) clock: f32,
    pub(crate) things: Vec<Thing>,
    pub(crate) economies: Vec<TeamEconomy>,
    pub(crate) jobs: Vec<Job>,
    pub(crate) cooldowns: SupportCooldowns,
    pub(crate) tallies: Vec<Tally>,
    pub(crate) fates: Vec<Fate>,
}

/// One thing on the map and what is going on with it.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub(crate) struct Thing {
    pub(crate) id: StableId,
    pub(crate) what: What,
    pub(crate) team: Team,
    pub(crate) faction: Option<SkirmishFaction>,
    #[serde(with = "as_numbers")]
    pub(crate) place: Vec3,
    pub(crate) yaw: f32,
    pub(crate) body: Option<BodyState>,
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub(crate) enum What {
    Unit(#[serde(deserialize_with = "known_id")] Id),
    Building(#[serde(deserialize_with = "known_id")] Id),
    Deposit(ResourceKind, i32),
    Crate(SupplyCrateEffect),
    Power(PowerInAction),
}

impl What {
    /// Whether one can turn into the other without being another thing.
    fn is_like(&self, other: &Self) -> bool {
        match (self, other) {
            (Self::Unit(a), Self::Unit(b)) | (Self::Building(a), Self::Building(b)) => a == b,
            (Self::Deposit(a, _), Self::Deposit(b, _)) => a == b,
            (Self::Crate(a), Self::Crate(b)) => a == b,
            (Self::Power(a), Self::Power(b)) => a.kind == b.kind,
            _ => false,
        }
    }
}

/// The state of a unit or a building.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub(crate) struct BodyState {
    pub(crate) health: f32,
    /// Seconds to the next shot, where the gun points, and whether it has a target.
    pub(crate) gun: Option<(f32, [f32; 2], bool)>,
    pub(crate) chaos_shield: Option<f32>,
    /// Seconds left of stasis, haste with its pace, and a shield with its share of the damage.
    pub(crate) stasis: Option<f32>,
    pub(crate) haste: Option<(f32, f32)>,
    pub(crate) shield: Option<(f32, f32)>,
    pub(crate) next_income: Option<f32>,
    pub(crate) unit: Option<UnitState>,
    pub(crate) building: Option<BuildingState>,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub(crate) struct UnitState {
    pub(crate) rank: u8,
    pub(crate) kills: u32,
    pub(crate) cargo: Option<(i32, i32)>,
    pub(crate) holds: bool,
    /// The gate it is coming out of.
    pub(crate) gate: Option<[f32; 3]>,
    pub(crate) order: Option<UnitQueuedOrder<StableId>>,
    /// How far it is with its order: seconds of capturing, seconds left of loading, or 1 on the
    /// way back of a patrol.
    pub(crate) progress: f32,
    /// A worker looks for this kind when it has no deposit, or when it has done building.
    pub(crate) digs_for: Option<ResourceKind>,
    pub(crate) queue: Vec<UnitQueuedOrder<StableId>>,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub(crate) struct BuildingState {
    /// Seconds left and seconds in all, while it is being built.
    pub(crate) site: Option<(f32, f32)>,
    /// Hit points that are paid for and not repaired yet.
    pub(crate) repair: Option<f32>,
    pub(crate) rally: Option<([f32; 3], Option<StableId>, RallyMode)>,
    pub(crate) soldiers_inside: usize,
}

/// A unit in production.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub(crate) struct Job {
    pub(crate) team: Team,
    #[serde(deserialize_with = "known_id")]
    pub(crate) product: Id,
    pub(crate) producer: StableId,
    pub(crate) remaining: f32,
    pub(crate) cost: (i32, i32),
}

pub(crate) fn take_battlefield(world: &mut World) -> Battlefield {
    let ids = world
        .query::<(Entity, &StableId)>()
        .iter(world)
        .map(|(entity, id)| (entity, *id))
        .collect::<HashMap<_, _>>();
    let mut things = ids
        .iter()
        .filter_map(|(entity, id)| take_thing(world.entity(*entity), *id, &ids))
        .collect::<Vec<_>>();
    things.sort_unstable_by_key(|thing| thing.id);
    let jobs = world.resource::<BuildQueue>().0.iter();
    let jobs = jobs.filter_map(|job| {
        Some(Job {
            team: job.team,
            product: job.product,
            producer: *ids.get(&job.producer)?,
            remaining: job.remaining,
            cost: (job.cost.ore, job.cost.crystal),
        })
    });
    let state = world.resource::<MatchState>();
    Battlefield {
        clock: state.clock,
        tallies: state.tallies.clone(),
        fates: state.fates.clone(),
        jobs: jobs.collect(),
        things,
        economies: world.resource::<Economies>().players.clone(),
        cooldowns: world.resource::<SupportCooldowns>().clone(),
    }
}

fn take_thing(actor: EntityRef, id: StableId, ids: &HashMap<Entity, StableId>) -> Option<Thing> {
    let transform = actor.get::<Transform>()?;
    let what = if let Some(unit) = actor.get::<Unit>() {
        What::Unit(unit.id)
    } else if let Some(structure) = actor.get::<Structure>() {
        What::Building(structure.id)
    } else if let Some(node) = actor.get::<ResourceNode>() {
        What::Deposit(node.kind, node.amount)
    } else if let Some(supply_crate) = actor.get::<SupplyCrate>() {
        What::Crate(supply_crate.effect)
    } else {
        What::Power(*actor.get::<PowerInAction>()?)
    };
    let body = match actor.get::<Health>() {
        Some(health) if health.current <= 0.0 => return None,
        Some(health) => Some(take_body(actor, health.current, ids)),
        None => None,
    };
    Some(Thing {
        id,
        what,
        team: *actor.get::<Team>()?,
        faction: actor.get::<VisualFaction>().map(|faction| faction.0),
        place: transform.translation,
        yaw: rounded(transform.rotation.to_euler(EulerRot::YXZ).0),
        body,
    })
}

/// Without the last digits, which change when the angle is made into a rotation and back.
fn rounded(angle: f32) -> f32 {
    let angle = (angle * 1e4).round() / 1e4;
    // Half a turn to the left is half a turn to the right.
    if angle < 5e-5 - std::f32::consts::PI {
        -angle
    } else {
        angle
    }
}

fn take_body(actor: EntityRef, health: f32, ids: &HashMap<Entity, StableId>) -> BodyState {
    let gun = actor.get::<Weapon>().zip(actor.get::<Aim>());
    BodyState {
        health,
        gun: gun.map(|(gun, aim)| {
            (
                gun.cooldown_left.max(0.0),
                aim.direction.to_array(),
                aim.engaged,
            )
        }),
        chaos_shield: actor.get::<FactionShield>().map(|shield| shield.current),
        stasis: actor.get::<EmpDisabled>().map(|stasis| stasis.remaining),
        haste: actor
            .get::<ChronoRelay>()
            .map(|haste| (haste.remaining, haste.speed_multiplier)),
        shield: actor
            .get::<SupportShield>()
            .map(|shield| (shield.remaining, shield.damage_scale)),
        next_income: actor.get::<IncomeSource>().map(|income| income.remaining),
        unit: actor.contains::<Unit>().then(|| take_unit(actor, ids)),
        building: actor.contains::<Structure>().then(|| BuildingState {
            site: actor
                .get::<UnderConstruction>()
                .map(|site| (site.remaining, site.total)),
            repair: actor
                .get::<ManualStructureRepair>()
                .map(|repair| repair.points_remaining),
            rally: actor.get::<RallyPoint>().and_then(|rally| {
                let target = rally
                    .target_unit
                    .and_then(|target| ids.get(&target).copied());
                Some((rally.target?.to_array(), target, rally.mode))
            }),
            soldiers_inside: actor.get::<Garrison>().map_or(0, |garrison| garrison.count),
        }),
    }
}

fn take_unit(actor: EntityRef, ids: &HashMap<Entity, StableId>) -> UnitState {
    let id_of = |entity: Entity| ids.get(&entity).copied();
    let rank = actor.get::<Veterancy>();
    let (order, progress) = current_order(actor);
    let queue = actor.get::<OrderQueue>().map(|queue| &queue.orders);
    UnitState {
        rank: rank.map_or(0, |rank| rank.rank),
        kills: rank.map_or(0, |rank| rank.experience_points),
        cargo: actor
            .get::<ResourceCargo>()
            .map(|cargo| (cargo.ore, cargo.crystal)),
        holds: actor.get::<HoldPosition>().is_some_and(|hold| hold.enabled),
        gate: actor.get::<LeavingGate>().map(|gate| gate.to.to_array()),
        order: order.and_then(|order| order.with_targets(id_of)),
        progress,
        digs_for: match (actor.get::<HarvestOrder>(), actor.get::<ConstructOrder>()) {
            (Some(digs), _) => digs.last_kind,
            (None, builds) => builds.and_then(|builds| builds.dug_for),
        },
        queue: (queue.into_iter().flatten())
            .filter_map(|order| order.with_targets(id_of))
            .collect(),
    }
}

/// What a unit was told to do, without the steps it takes on the way.
fn current_order(actor: EntityRef) -> (Option<UnitQueuedOrder>, f32) {
    let mut progress = 0.0;
    let order = if let Some(order) = actor.get::<CaptureOrder>() {
        progress = order.elapsed;
        Some(UnitQueuedOrder::Capture(order.target))
    } else if let Some(order) = actor.get::<GarrisonOrder>() {
        Some(UnitQueuedOrder::Garrison(order.target))
    } else if let Some(order) = actor.get::<RepairOrder>() {
        Some(UnitQueuedOrder::Repair(order.target))
    } else if let Some(order) = actor.get::<ConstructOrder>() {
        Some(UnitQueuedOrder::Construct(order.target))
    } else if let Some(order) = actor.get::<FollowOrder>() {
        Some(if order.allow_enemy {
            UnitQueuedOrder::ForceFollow(order.target)
        } else {
            UnitQueuedOrder::Follow(order.target)
        })
    } else if let Some(order) = actor.get::<HarvestOrder>() {
        progress = order.collect_remaining;
        let state = order.state;
        order
            .resource
            .map(|target| UnitQueuedOrder::Harvest { target, state })
    } else if let Some(order) = actor.get::<PatrolOrder>() {
        progress = if order.moving_to_destination {
            0.0
        } else {
            1.0
        };
        let PatrolOrder {
            origin,
            destination,
            ..
        } = *order;
        Some(UnitQueuedOrder::Patrol {
            origin,
            destination,
        })
    } else if let Some(order) = actor.get::<AttackMoveOrder>() {
        Some(UnitQueuedOrder::AttackMove(order.destination))
    } else if let Some(order) = actor
        .get::<AttackOrder>()
        .filter(|order| order.post.is_none())
    {
        Some(UnitQueuedOrder::Attack(order.target))
    } else {
        let order = actor.get::<MoveOrder>();
        order.map(|order| UnitQueuedOrder::Move(order.target.at))
    };
    (order, progress)
}

/// Makes the map what was written down.
///
/// Without `before` everything is put there anew. With it, the map still shows `before`: what is
/// gone goes, what is new comes, and what has moved slides to its place.
pub(crate) fn put_battlefield(
    world: &mut World,
    field: &Battlefield,
    before: Option<&Battlefield>,
) {
    let before = before.map_or(&[][..], |before| &before.things);
    let before = before
        .iter()
        .map(|thing| (thing.id, thing))
        .collect::<HashMap<_, _>>();
    let stays = field
        .things
        .iter()
        .filter(|thing| {
            before
                .get(&thing.id)
                .is_some_and(|old| old.what.is_like(&thing.what))
        })
        .map(|thing| thing.id)
        .collect::<HashSet<_>>();
    let mut here = HashMap::new();
    let mut all = world.query::<(Entity, &StableId)>();
    let all = all
        .iter(world)
        .map(|(entity, id)| (entity, *id))
        .collect::<Vec<_>>();
    for (entity, id) in all {
        if stays.contains(&id) {
            here.insert(id, entity);
        } else {
            world.despawn(entity);
        }
    }
    let mut fresh = HashSet::new();
    for thing in &field.things {
        here.entry(thing.id).or_insert_with(|| {
            fresh.insert(thing.id);
            spawn_thing(world, thing)
        });
    }
    for thing in &field.things {
        let is_fresh = fresh.contains(&thing.id);
        if is_fresh || before.get(&thing.id) != Some(&thing) {
            change_thing(world, here[&thing.id], thing, &here, !is_fresh);
        }
    }
    let jobs = field.jobs.iter().filter_map(|job| {
        Some(BuildJob {
            team: job.team,
            product: job.product,
            producer: *here.get(&job.producer)?,
            remaining: job.remaining,
            cost: registry::Cost {
                ore: job.cost.0,
                crystal: job.cost.1,
            },
        })
    });
    world.resource_mut::<BuildQueue>().0 = jobs.collect();
    world.resource_mut::<Economies>().players = field.economies.clone();
    *world.resource_mut::<SupportCooldowns>() = field.cooldowns.clone();
    let mut state = world.resource_mut::<MatchState>();
    state.clock = field.clock;
    state.tallies = field.tallies.clone();
    state.fates = field.fates.clone();
    let last = field
        .things
        .iter()
        .map(|thing| thing.id.0)
        .max()
        .unwrap_or(0);
    let mut next = world.resource_mut::<NextSpawnId>();
    next.0 = next.0.max(last);
}

fn spawn_thing(world: &mut World, thing: &Thing) -> Entity {
    let viewer = world.resource::<VisiblePlayer>().team;
    // The thing brings its own name.
    let mut names = NextSpawnId::default();
    let mut commands = world.commands();
    let (team, faction, place) = (thing.team, thing.faction, thing.place);
    let entity = match thing.what {
        What::Unit(id) => {
            let rank = thing
                .body
                .as_ref()
                .and_then(|body| Some(body.unit.as_ref()?.rank));
            let rank = rank.unwrap_or(0);
            spawn_unit(
                &mut commands,
                &mut names,
                id,
                team,
                faction,
                place,
                rank,
                viewer,
            )
        }
        What::Building(id) => spawn_structure(
            &mut commands,
            &mut names,
            id,
            team,
            faction,
            place,
            thing.yaw,
            viewer,
        ),
        What::Deposit(kind, amount) => {
            spawn_resource_node(&mut commands, &mut names, kind, amount, place)
        }
        What::Crate(effect) => spawn_supply_crate(&mut commands, &mut names, effect, place),
        What::Power(power) => spawn_power(&mut commands, &mut names, power, team, place),
    };
    commands.entity(entity).insert(thing.id);
    world.flush();
    entity
}

fn change_thing(
    world: &mut World,
    entity: Entity,
    thing: &Thing,
    here: &HashMap<StableId, Entity>,
    glide: bool,
) {
    let mut actor = world.entity_mut(entity);
    let rotation = Quat::from_rotation_y(thing.yaw);
    if glide {
        actor.insert(Glide {
            to: thing.place,
            rotation,
        });
    } else if let Some(mut transform) = actor.get_mut::<Transform>() {
        transform.translation = thing.place;
        transform.rotation = rotation;
    }
    if actor.get::<Team>() != Some(&thing.team) {
        actor.insert(thing.team);
    }
    match thing.faction {
        Some(faction) => actor.insert(VisualFaction(faction)),
        None => actor.remove::<VisualFaction>(),
    };
    match thing.what {
        What::Deposit(kind, amount) => {
            actor.insert(ResourceNode { kind, amount });
        }
        What::Power(power) => {
            actor.insert(power);
        }
        What::Unit(id) | What::Building(id) => {
            if let (Some(def), Some(body)) = (registry::entity(id), &thing.body) {
                change_body(&mut actor, def, body, here);
            }
        }
        What::Crate(_) => {}
    }
}

fn change_body(
    actor: &mut bevy::ecs::world::EntityWorldMut,
    def: &registry::EntityDef,
    body: &BodyState,
    here: &HashMap<StableId, Entity>,
) {
    fn set<C: Component>(actor: &mut bevy::ecs::world::EntityWorldMut, state: Option<C>) {
        match state {
            Some(state) => actor.insert(state),
            None => actor.remove::<C>(),
        };
    }
    if let Some(unit) = &body.unit {
        change_unit(actor, def, unit, here);
    }
    if let Some((cooldown, direction, engaged)) = body.gun {
        if let Some(mut gun) = actor.get_mut::<Weapon>() {
            gun.cooldown_left = cooldown;
        }
        if let Some(mut aim) = actor.get_mut::<Aim>() {
            let direction = Vec2::from_array(direction);
            let is_sound = direction.is_normalized();
            aim.direction = if is_sound {
                direction
            } else {
                direction.normalize_or(aim.direction)
            };
            aim.engaged = engaged;
        }
    }
    if let (Some(current), Some(mut shield)) = (body.chaos_shield, actor.get_mut::<FactionShield>())
    {
        shield.current = current.min(shield.max);
    }
    if let (Some(remaining), Some(mut income)) = (body.next_income, actor.get_mut::<IncomeSource>())
    {
        income.remaining = remaining;
    }
    set(
        actor,
        body.stasis.map(|remaining| EmpDisabled { remaining }),
    );
    set(
        actor,
        body.haste.map(|(remaining, speed_multiplier)| ChronoRelay {
            remaining,
            speed_multiplier,
        }),
    );
    set(
        actor,
        body.shield.map(|(remaining, damage_scale)| SupportShield {
            remaining,
            damage_scale,
        }),
    );
    if let Some(building) = &body.building {
        set(
            actor,
            building.site.map(|(remaining, total)| UnderConstruction {
                remaining,
                total,
                cost: def.cost,
            }),
        );
        set(
            actor,
            building
                .repair
                .map(|points_remaining| ManualStructureRepair { points_remaining }),
        );
        if let Some(mut rally) = actor.get_mut::<RallyPoint>() {
            let (target, thing, mode) = match building.rally {
                Some((place, thing, mode)) => (Some(Vec3::from_array(place)), thing, mode),
                None => (None, None, RallyMode::Move),
            };
            *rally = RallyPoint {
                target,
                target_unit: thing.and_then(|thing| here.get(&thing).copied()),
                mode,
            };
        }
        if let Some(mut garrison) = actor.get_mut::<Garrison>() {
            garrison.count = building.soldiers_inside.min(garrison.capacity);
        }
    }
    if let Some(mut health) = actor.get_mut::<Health>() {
        health.current = body.health.min(health.max);
    }
}

fn change_unit(
    actor: &mut bevy::ecs::world::EntityWorldMut,
    def: &registry::EntityDef,
    unit: &UnitState,
    here: &HashMap<StableId, Entity>,
) {
    let find = |id: StableId| here.get(&id).copied();
    if actor
        .get::<Veterancy>()
        .is_some_and(|before| before.rank != unit.rank)
    {
        let mut weapon = actor.get::<Weapon>().copied();
        let mut health = *actor.get::<Health>().unwrap_or(&Health::new(def.health));
        let mut sight = VisionRadius(def.sight_range);
        let faction = actor.get::<VisualFaction>().map(|look| look.0);
        apply_rank(
            def,
            faction,
            unit.rank,
            &mut health,
            weapon.as_mut(),
            &mut sight,
        );
        actor.insert((health, sight));
        if let Some(weapon) = weapon {
            actor.insert(weapon);
        }
    }
    if let Some(mut veterancy) = actor.get_mut::<Veterancy>() {
        veterancy.rank = unit.rank;
        veterancy.experience_points = unit.kills;
    }
    if let (Some((ore, crystal)), Some(mut cargo)) = (unit.cargo, actor.get_mut::<ResourceCargo>())
    {
        (cargo.ore, cargo.crystal) = (ore, crystal);
    }
    actor.insert(HoldPosition {
        enabled: unit.holds,
    });
    match unit.gate {
        Some(to) => actor.insert(LeavingGate {
            to: Vec3::from_array(to),
        }),
        None => actor.remove::<LeavingGate>(),
    };
    let order = unit
        .order
        .as_ref()
        .and_then(|order| order.with_targets(find));
    match order {
        Some(order) => apply_unit_order(actor, order),
        None => {
            actor.remove::<AnyOrder>();
        }
    }
    if let Some(mut order) = actor.get_mut::<CaptureOrder>() {
        order.elapsed = unit.progress;
    }
    if let Some(mut order) = actor.get_mut::<PatrolOrder>() {
        order.moving_to_destination = unit.progress == 0.0;
    }
    if let Some(mut order) = actor.get_mut::<ConstructOrder>() {
        order.dug_for = unit.digs_for;
    }
    if let Some(mut order) = actor.get_mut::<HarvestOrder>() {
        order.collect_remaining = unit.progress;
        order.last_kind = unit.digs_for;
    } else if unit.order.is_none() && unit.digs_for.is_some() {
        let is_loaded = unit.cargo.is_some_and(|(ore, crystal)| ore + crystal > 0);
        let state = if is_loaded {
            HarvestState::MovingToDropoff
        } else {
            HarvestState::MovingToResource
        };
        let mut order = HarvestOrder::new(None, state);
        order.collect_remaining = unit.progress;
        order.last_kind = unit.digs_for;
        actor.insert(order);
    }
    let queue = unit
        .queue
        .iter()
        .filter_map(|order| order.with_targets(find));
    let queue = queue.collect::<VecDeque<_>>();
    if queue.is_empty() {
        actor.remove::<OrderQueue>();
    } else {
        actor.insert(OrderQueue { orders: queue });
    }
}

/// Where a thing is that another player has moved. It slides there.
#[derive(Component, Clone, Copy)]
pub(crate) struct Glide {
    to: Vec3,
    rotation: Quat,
}

/// Further than this a thing jumps.
const JUMP_M: f32 = 8.0;
/// Share of the way per second, as the exponent of a decay.
const GLIDE_RATE: f32 = 14.0;

pub(crate) fn glide(
    mut commands: Commands,
    time: Res<Time>,
    mut things: Query<(Entity, &mut Transform, &Glide)>,
) {
    let share = 1.0 - (-GLIDE_RATE * time.delta_secs()).exp();
    for (entity, mut transform, glide) in &mut things {
        let way = transform.translation.distance(glide.to);
        if way > JUMP_M || (way < 0.005 && transform.rotation.angle_between(glide.rotation) < 0.01)
        {
            transform.translation = glide.to;
            transform.rotation = glide.rotation;
            commands.entity(entity).try_remove::<Glide>();
            continue;
        }
        transform.translation = transform.translation.lerp(glide.to, share);
        transform.rotation = transform.rotation.slerp(glide.rotation, share);
    }
}

impl Battlefield {
    /// Whether the numbers make sense. Text and names are checked when it is read.
    pub(crate) fn is_sound(&self) -> bool {
        let is_time = |seconds: f32| seconds.is_finite() && seconds >= 0.0;
        let mut ids = HashSet::new();
        is_time(self.clock)
            && self
                .things
                .iter()
                .all(|thing| ids.insert(thing.id) && thing.is_sound())
            && self
                .economies
                .iter()
                .all(|economy| economy.ore >= 0 && economy.crystal >= 0)
            && self
                .jobs
                .iter()
                .all(|job| is_time(job.remaining) && job.cost.0 >= 0 && job.cost.1 >= 0)
            && self
                .cooldowns
                .remaining
                .iter()
                .flatten()
                .all(|seconds| is_time(*seconds))
            && self.cooldowns.remaining.len() == self.cooldowns.charging.len()
    }
}

impl Thing {
    fn is_sound(&self) -> bool {
        let is_body = matches!(self.what, What::Unit(_) | What::Building(_));
        self.place.is_finite()
            && self.yaw.is_finite()
            && is_body == self.body.is_some()
            && self.body.as_ref().is_none_or(BodyState::is_sound)
            && !matches!(self.what, What::Deposit(_, amount) if amount <= 0)
            && !matches!(self.what, What::Power(power) if !power.age.is_finite())
    }
}

impl BodyState {
    fn is_sound(&self) -> bool {
        let is_time = |seconds: f32| seconds.is_finite() && seconds >= 0.0;
        let pairs = [
            self.haste,
            self.shield,
            self.building.as_ref().and_then(|b| b.site),
        ];
        let times = [self.stasis, self.next_income, self.chaos_shield];
        self.health.is_finite()
            && self.health > 0.0
            && times.into_iter().flatten().all(is_time)
            && pairs
                .into_iter()
                .flatten()
                .all(|(a, b)| is_time(a) && is_time(b))
            && self.gun.is_none_or(|(cooldown, direction, _)| {
                is_time(cooldown) && Vec2::from_array(direction).is_finite()
            })
            && self.unit.as_ref().is_none_or(|unit| {
                unit.rank <= VETERANCY_MAX_RANK
                    && is_time(unit.progress)
                    && unit
                        .cargo
                        .is_none_or(|(ore, crystal)| ore >= 0 && crystal >= 0)
                    && unit
                        .order
                        .iter()
                        .chain(&unit.queue)
                        .all(UnitQueuedOrder::is_finite)
            })
    }
}

#[cfg(test)]
mod tests;
