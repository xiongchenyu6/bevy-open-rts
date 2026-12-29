//! Ore and crystal in the ground, and the workers who bring them home.

use crate::*;

/// A worker takes this much time for every lot it loads.
const LOT_SECONDS: f32 = 0.6;
const UNLOAD_SECONDS: f32 = 1.4;
/// Workers look for resources this far around them.
pub(crate) const RESOURCE_SEARCH_RADIUS_M: f32 = 30.0;
/// One worker at a node makes it look this much further away, two make it look four times that.
const CROWD_PENALTY_M: f32 = 3.0;
pub(crate) const NODE_RADIUS_M: f32 = 0.75;

#[derive(Clone, Copy)]
pub(crate) struct ResourceSpec {
    pub(crate) kind: ResourceKind,
    pub(crate) amount: i32,
    pub(crate) position: (f32, f32),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub(crate) enum ResourceKind {
    Ore,
    Crystal,
}

impl ResourceKind {
    pub(crate) fn label(self) -> &'static str {
        match self {
            Self::Ore => t("矿石", "Ore"),
            Self::Crystal => t("水晶", "Crystal"),
        }
    }

    /// What a worker loads at once.
    fn lot(self) -> i32 {
        match self {
            Self::Ore => 15,
            Self::Crystal => 8,
        }
    }

    /// Room one unit takes in a worker.
    fn bulk(self) -> i32 {
        match self {
            Self::Ore => 1,
            Self::Crystal => 2,
        }
    }

    pub(crate) fn color(self) -> Color {
        match self {
            Self::Ore => Color::srgb(1.0, 0.72, 0.18),
            Self::Crystal => Color::srgb(0.30, 0.72, 1.0),
        }
    }
}

#[derive(Component, Clone, Copy)]
pub(crate) struct ResourceNode {
    pub(crate) kind: ResourceKind,
    pub(crate) amount: i32,
}

#[derive(Component, Clone, Copy)]
pub(crate) struct ResourceCargo {
    pub(crate) capacity: i32,
    pub(crate) ore: i32,
    pub(crate) crystal: i32,
}

impl ResourceCargo {
    /// Room that is taken.
    pub(crate) fn load(self) -> i32 {
        self.ore * ResourceKind::Ore.bulk() + self.crystal * ResourceKind::Crystal.bulk()
    }

    pub(crate) fn is_full(self) -> bool {
        self.load() >= self.capacity
    }

    pub(crate) fn has_any(self) -> bool {
        self.load() > 0
    }

    /// Takes one lot, or what is left of the node or of the room.
    fn take_from(&mut self, node: &mut ResourceNode) {
        let room = (self.capacity - self.load()).max(0) / node.kind.bulk();
        let lot = node.kind.lot().min(node.amount).min(room);
        node.amount -= lot;
        match node.kind {
            ResourceKind::Ore => self.ore += lot,
            ResourceKind::Crystal => self.crystal += lot,
        }
    }
}

#[derive(Component, Clone, Copy)]
pub(crate) struct HarvestOrder {
    pub(crate) resource: Option<Entity>,
    pub(crate) state: HarvestState,
    /// Seconds until the next lot is loaded, or until everything is unloaded.
    pub(crate) collect_remaining: f32,
    /// What it has been gathering. It keeps to this kind when a node is used up.
    pub(crate) last_kind: Option<ResourceKind>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub(crate) enum HarvestState {
    MovingToResource,
    Collecting,
    MovingToDropoff,
}

impl HarvestOrder {
    pub(crate) fn new(resource: Option<Entity>, state: HarvestState) -> Self {
        Self {
            resource,
            state,
            collect_remaining: 0.0,
            last_kind: None,
        }
    }
}

pub(crate) type ResourceItem<'a> = (Entity, &'a Transform, &'a Footprint, &'a ResourceNode);

pub(crate) type DropoffItem<'a> = (
    Entity,
    &'a Structure,
    &'a Team,
    &'a Transform,
    &'a Footprint,
    &'a Health,
    Option<&'a UnderConstruction>,
);

pub(crate) fn setup_resource_nodes(
    commands: &mut Commands,
    next_id: &mut NextSpawnId,
    map: &SkirmishMapDef,
) {
    for spec in map.resources {
        let place = map_local_to_world(map, spec.position);
        spawn_resource_node(commands, next_id, spec.kind, spec.amount, place);
    }
}

pub(crate) fn spawn_resource_node(
    commands: &mut Commands,
    next_id: &mut NextSpawnId,
    kind: ResourceKind,
    amount: i32,
    position: Vec3,
) -> Entity {
    commands
        .spawn((
            Name::new(format!("{} node", kind.label())),
            Transform::from_translation(position),
            ResourceNode { kind, amount },
            Team::Neutral,
            Footprint::disc(NODE_RADIUS_M),
            next_id.take(),
            VisibilityState { visible: false },
            MatchScopedEntity,
        ))
        .id()
}

pub(crate) fn can_unit_collect_resources(unit: &Unit) -> bool {
    registry::entity(unit.id).is_some_and(|def| def.resource_capacity > 0)
}

pub(crate) fn is_resource_dropoff_structure(structure: &Structure) -> bool {
    matches!(structure.id, "CommandCenter" | "Refinery")
}

/// Moves workers between the resources and home, and what they carry into the store.
pub(crate) fn update_harvest_orders(
    mut commands: Commands,
    time: Res<Time>,
    mut economies: ResMut<Economies>,
    mut match_state: ResMut<MatchState>,
    mut workers: Query<
        (
            Entity,
            &Team,
            &Transform,
            &Footprint,
            &mut ResourceCargo,
            &mut HarvestOrder,
            Option<&MoveOrder>,
        ),
        (With<Unit>, Without<EmpDisabled>),
    >,
    mut nodes: Query<(Entity, &Transform, &Footprint, &mut ResourceNode)>,
    dropoffs: Query<DropoffItem<'_>>,
    mut news: MessageWriter<News>,
) {
    let mut crowd = std::collections::HashMap::<Entity, u32>::new();
    for (.., order, _) in &workers {
        if let Some(node) = order.resource {
            *crowd.entry(node).or_default() += 1;
        }
    }
    let dt = time.delta_secs();
    for (entity, team, transform, body, mut cargo, mut order, walk) in &mut workers {
        let here = body.plot(transform);
        if cargo.is_full() && order.state != HarvestState::MovingToDropoff {
            order.state = HarvestState::MovingToDropoff;
            order.collect_remaining = 0.0;
        }
        if order.state == HarvestState::MovingToDropoff {
            let Some((_, home)) = nearest_resource_dropoff(*team, transform.translation, &dropoffs)
            else {
                commands
                    .entity(entity)
                    .try_remove::<(HarvestOrder, MoveOrder)>();
                continue;
            };
            if !approach(&mut commands, entity, here, home, walk) {
                order.collect_remaining = 0.0;
                continue;
            }
            order.collect_remaining += dt;
            if order.collect_remaining < UNLOAD_SECONDS && cargo.has_any() {
                continue;
            }
            let ore = std::mem::take(&mut cargo.ore);
            let crystal = std::mem::take(&mut cargo.crystal);
            let economy = economies.get_mut(*team);
            economy.ore += ore;
            economy.crystal += crystal;
            if let Some(tally) = match_state.tally_mut(*team) {
                tally.ore_gathered += ore;
                tally.crystal_gathered += crystal;
            }
            order.state = HarvestState::MovingToResource;
            order.collect_remaining = 0.0;
            continue;
        }

        let known = order
            .resource
            .filter(|node| nodes.get(*node).is_ok_and(|(.., node)| node.amount > 0));
        let target = known.or_else(|| {
            let found = nodes
                .iter()
                .filter(|(.., node)| order.last_kind.is_none_or(|kind| kind == node.kind))
                .map(|(node, place, body, content)| (node, place, body, *content))
                .filter_map(|(node, place, body, content)| {
                    let gap = body.plot(place).gap(transform.translation);
                    let taken = crowd.get(&node).copied().unwrap_or(0);
                    (content.amount > 0 && gap <= RESOURCE_SEARCH_RADIUS_M)
                        .then_some((gap + crowd_penalty(taken), node))
                })
                .min_by(|a, b| a.0.total_cmp(&b.0));
            found.map(|(_, node)| node)
        });
        let Some((_, place, node_body, mut node)) =
            target.and_then(|target| nodes.get_mut(target).ok())
        else {
            order.resource = None;
            if cargo.has_any() {
                order.state = HarvestState::MovingToDropoff;
            } else {
                news.write(News::at(
                    *team,
                    Happening::NothingToMine,
                    transform.translation,
                ));
                commands
                    .entity(entity)
                    .try_remove::<(HarvestOrder, MoveOrder)>();
            }
            continue;
        };
        if known.is_none() {
            order.resource = target;
            *crowd.entry(target.expect("found")).or_default() += 1;
        }
        let there = node_body.plot(place);
        if !approach(&mut commands, entity, here, there, walk) {
            order.state = HarvestState::MovingToResource;
            continue;
        }
        if order.state == HarvestState::MovingToResource {
            order.state = HarvestState::Collecting;
            order.collect_remaining = LOT_SECONDS;
        }
        order.last_kind = Some(node.kind);
        order.collect_remaining -= dt;
        while order.collect_remaining <= 0.0 && node.amount > 0 && !cargo.is_full() {
            cargo.take_from(&mut node);
            order.collect_remaining += LOT_SECONDS;
        }
        if node.amount <= 0 {
            commands.entity(target.expect("found")).try_despawn();
            order.resource = None;
            order.state = HarvestState::MovingToResource;
        }
    }
}

/// There is room for one worker in front of a node, and perhaps for another one behind it.
fn crowd_penalty(taken: u32) -> f32 {
    CROWD_PENALTY_M * (taken * taken) as f32
}

/// The nearest resource that is not crowded already.
pub(crate) fn free_resource(
    here: Vec3,
    kind: Option<ResourceKind>,
    resources: &Query<ResourceItem<'_>>,
    harvesters: &Query<&HarvestOrder>,
) -> Option<Entity> {
    resources
        .iter()
        .filter(|(_, _, _, node)| node.amount > 0 && kind.is_none_or(|kind| kind == node.kind))
        .filter_map(|(entity, place, body, _)| {
            let gap = body.plot(place).gap(here);
            let taken = harvesters
                .iter()
                .filter(|order| order.resource == Some(entity))
                .count();
            (gap <= RESOURCE_SEARCH_RADIUS_M).then_some((gap + crowd_penalty(taken as u32), entity))
        })
        .min_by(|a, b| a.0.total_cmp(&b.0))
        .map(|(_, entity)| entity)
}

/// The nearest finished building of a team that takes resources, and its outline.
pub(crate) fn nearest_resource_dropoff(
    team: Team,
    position: Vec3,
    dropoffs: &Query<DropoffItem<'_>>,
) -> Option<(Entity, Plot)> {
    dropoffs
        .iter()
        .filter(|(_, structure, owner, _, _, health, under_construction)| {
            **owner == team
                && health.current > 0.0
                && structure_is_constructed(*under_construction)
                && is_resource_dropoff_structure(structure)
        })
        .map(|(entity, _, _, place, body, ..)| (entity, body.plot(place)))
        .min_by(|a, b| a.1.gap(position).total_cmp(&b.1.gap(position)))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn cargo() -> ResourceCargo {
        ResourceCargo {
            capacity: 200,
            ore: 0,
            crystal: 0,
        }
    }

    #[test]
    fn crystal_takes_twice_the_room_of_ore() {
        let mut cargo = cargo();
        let mut node = ResourceNode {
            kind: ResourceKind::Crystal,
            amount: 1000,
        };
        while !cargo.is_full() {
            cargo.take_from(&mut node);
        }
        assert_eq!((cargo.crystal, node.amount), (100, 900));
    }

    #[test]
    fn a_worker_takes_no_more_than_there_is() {
        let mut cargo = cargo();
        let mut node = ResourceNode {
            kind: ResourceKind::Ore,
            amount: 7,
        };
        cargo.take_from(&mut node);
        cargo.take_from(&mut node);
        assert_eq!((cargo.ore, node.amount), (7, 0));
    }
}
