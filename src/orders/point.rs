//! Orders by pointing: what a click on the battlefield means for whom is selected.

use super::*;

/// What the next click is for, if it is not an ordinary one, or what waits for a second press.
#[derive(Resource, Debug, Default)]
pub(crate) struct CommandMode {
    pub(crate) attack_move: bool,
    pub(crate) patrol: bool,
    pub(crate) rally_point: bool,
    pub(crate) support_power: Option<SupportPowerKind>,
    pub(crate) pending_structure_placement: Option<PendingStructurePlacement>,
    /// Pressed once more, "Sell" sells what is selected. Clicks stay ordinary ones.
    pub(crate) sell: bool,
}

impl CommandMode {
    /// There is nothing to put away.
    pub(crate) fn is_empty(&self) -> bool {
        !self.has_pending_interaction() && !self.sell
    }

    /// The next click is not an ordinary one.
    pub(crate) fn has_pending_interaction(&self) -> bool {
        self.gives_orders()
            || self.support_power.is_some()
            || self.pending_structure_placement.is_some()
    }

    /// The next click is an order of a certain kind.
    fn gives_orders(&self) -> bool {
        self.attack_move || self.patrol || self.rally_point
    }

    pub(crate) fn clear(&mut self) {
        *self = Self::default();
    }

    /// Starts a mode, or ends it when it is the present one.
    pub(crate) fn toggle(&mut self, mode: fn(&mut Self) -> &mut bool) {
        let was_on = *mode(self);
        self.clear();
        *mode(self) = !was_on;
    }
}

/// The player has given an order on the battlefield. For the mark that shows it.
#[derive(Message, Clone, Copy, Debug, PartialEq)]
pub(crate) struct OrderGiven {
    pub(crate) at: Vec3,
    pub(crate) mark: OrderMark,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum OrderMark {
    Move,
    Attack,
    Work,
}

/// What the thing under the pointer is good for.
#[derive(Clone, Copy, Debug, Default)]
pub(crate) struct OrderTargetChoices {
    pub(crate) supply_crate_position: Option<Vec3>,
    pub(crate) resource_target: Option<Entity>,
    pub(crate) resource_dropoff_target: Option<Entity>,
    pub(crate) enemy_target: Option<Entity>,
    pub(crate) capture_target: Option<Entity>,
    pub(crate) repair_target: Option<Entity>,
    pub(crate) construct_target: Option<Entity>,
    pub(crate) garrison_target: Option<Entity>,
    pub(crate) follow_target: Option<Entity>,
}

impl OrderTargetChoices {
    pub(crate) fn anything(self) -> Option<Entity> {
        self.enemy_target
            .or(self.capture_target)
            .or(self.resource_target)
            .or(self.follow_target)
    }

    fn is_only_ground(self) -> bool {
        self.supply_crate_position.is_none() && self.anything().is_none()
    }
}

#[derive(Clone, Copy)]
pub(crate) struct UnitOrderContext {
    /// Follow whatever it is.
    pub(crate) force_move: bool,
    pub(crate) attack_move: bool,
    pub(crate) patrol: bool,
    pub(crate) origin: Vec3,
    /// The place of this unit when only the ground is meant.
    pub(crate) destination: Vec3,
}

type ThingItem<'a> = (
    Entity,
    &'a Transform,
    &'a Footprint,
    &'a Team,
    &'a VisibilityState,
    Option<&'a ResourceNode>,
    Has<SupplyCrate>,
    Option<&'a Health>,
    Option<&'a Unit>,
    Option<&'a Structure>,
    Option<&'a UnderConstruction>,
    Option<&'a Garrison>,
);

/// Everything an order can be about.
#[derive(SystemParam)]
pub(crate) struct OrderTargets<'w, 's> {
    relations: Res<'w, TeamRelations>,
    things: Query<'w, 's, ThingItem<'static>>,
}

impl OrderTargets<'_, '_> {
    /// The thing at a place on the screen.
    pub(crate) fn under(&self, pointer: &BattlePointer, at: Vec2) -> Option<Entity> {
        let shown = self.things.iter().filter(|item| item.4.visible);
        pointer.pick(
            at,
            shown.map(|item| (item.0, item.1.translation, item.2.size())),
        )
    }

    pub(crate) fn place_of(&self, thing: Entity) -> Option<Vec3> {
        self.things.get(thing).ok().map(|item| item.1.translation)
    }

    /// What it is good for, seen from `team`.
    pub(crate) fn choices(&self, team: Team, thing: Option<Entity>) -> OrderTargetChoices {
        let mut choices = OrderTargetChoices::default();
        let Some((
            entity,
            transform,
            _,
            owner,
            _,
            resource,
            is_crate,
            health,
            unit,
            structure,
            under_construction,
            garrison,
        )) = thing.and_then(|thing| self.things.get(thing).ok())
        else {
            return choices;
        };
        if is_crate {
            choices.supply_crate_position = Some(transform.translation);
            return choices;
        }
        if let Some(resource) = resource {
            choices.resource_target = (resource.amount > 0).then_some(entity);
            return choices;
        }
        let Some(health) = health.filter(|health| health.current > 0.0) else {
            return choices;
        };
        let is_built = structure_is_constructed(under_construction);
        choices.capture_target = structure
            .filter(|structure| is_built && can_capture(team, structure, *owner, &self.relations))
            .map(|_| entity);
        if self.relations.are_enemies(team, *owner) {
            choices.enemy_target = Some(entity);
        }
        if self.relations.are_allied(team, *owner) {
            choices.follow_target = Some(entity);
            choices.repair_target =
                can_repair_order_target(unit, structure, under_construction, health)
                    .then_some(entity);
            choices.garrison_target = structure
                .zip(garrison)
                .is_some_and(|(structure, garrison)| {
                    can_garrison_structure_target(
                        team,
                        structure,
                        *owner,
                        health,
                        garrison,
                        under_construction,
                        &self.relations,
                    )
                })
                .then_some(entity);
        }
        if let Some(structure) = structure.filter(|_| *owner == team) {
            choices.construct_target = (!is_built).then_some(entity);
            choices.resource_dropoff_target =
                (is_built && is_resource_dropoff_structure(structure)).then_some(entity);
        }
        choices
    }

    /// Whether a rally point can be set on it.
    pub(crate) fn is_rally_target(&self, team: Team, thing: Entity) -> bool {
        self.things.get(thing).is_ok_and(
            |(_, _, _, owner, _, resource, is_crate, health, unit, structure, ..)| {
                let is_own = *owner == team && (unit.is_some() || structure.is_some());
                !is_crate
                    && (resource.is_some_and(|resource| resource.amount > 0)
                        || is_own && health.is_some_and(|health| health.current > 0.0))
            },
        )
    }
}

/// Soldiers take the buildings that were there before the battle, from nobody or from an enemy.
/// What a player has built has to be destroyed.
pub(crate) fn can_capture(
    capturer: Team,
    structure: &Structure,
    owner: Team,
    relations: &TeamRelations,
) -> bool {
    !is_base_building(structure.id)
        && (owner == Team::Neutral || relations.are_enemies(capturer, owner))
}

pub(crate) fn can_repair_order_target(
    unit: Option<&Unit>,
    structure: Option<&Structure>,
    under_construction: Option<&UnderConstruction>,
    health: &Health,
) -> bool {
    health.current > 0.0
        && health.current < health.max
        && (structure.is_some() || unit.is_some_and(|unit| !is_infantry_unit(unit)))
        && structure_is_constructed(under_construction)
}

pub(crate) fn can_garrison_structure_target(
    unit_team: Team,
    structure: &Structure,
    structure_team: Team,
    health: &Health,
    garrison: &Garrison,
    under_construction: Option<&UnderConstruction>,
    relations: &TeamRelations,
) -> bool {
    structure.id == "TechBunker"
        && health.current > 0.0
        && structure_is_constructed(under_construction)
        && relations.are_allied(structure_team, unit_team)
        && garrison.count < garrison.capacity
}

/// What this unit should do about a click.
pub(crate) fn desired_order_for_selected_unit(
    unit: &Unit,
    choices: OrderTargetChoices,
    context: UnitOrderContext,
) -> Option<UnitQueuedOrder> {
    let can_move = unit.speed > 0.0;
    if context.force_move
        && let Some(target) = choices.anything()
    {
        return can_move.then_some(UnitQueuedOrder::ForceFollow(target));
    }
    if let Some(place) = choices.supply_crate_position {
        return can_move.then_some(UnitQueuedOrder::Move(place));
    }
    if let Some(target) = choices.capture_target.filter(|_| can_unit_capture(unit)) {
        return Some(UnitQueuedOrder::Capture(target));
    }
    // Whoever has no weapon does not run into an enemy, it goes to where the player pointed.
    if let Some(target) = choices.enemy_target.filter(|_| is_armed(unit)) {
        return Some(UnitQueuedOrder::Attack(target));
    }
    if let Some(target) = choices
        .construct_target
        .filter(|_| can_unit_construct_structures(unit))
    {
        return Some(UnitQueuedOrder::Construct(target));
    }
    if let Some(target) = choices
        .repair_target
        .filter(|_| repair_capability(unit).is_some())
    {
        return Some(UnitQueuedOrder::Repair(target));
    }
    if can_unit_collect_resources(unit) && can_move {
        if let Some(target) = choices.resource_target {
            let state = HarvestState::MovingToResource;
            return Some(UnitQueuedOrder::Harvest { target, state });
        }
        if let Some(target) = choices.resource_dropoff_target {
            let state = HarvestState::MovingToDropoff;
            return Some(UnitQueuedOrder::Harvest { target, state });
        }
    }
    if let Some(target) = choices.garrison_target.filter(|_| can_unit_garrison(unit)) {
        return Some(UnitQueuedOrder::Garrison(target));
    }
    if !can_move {
        return None;
    }
    if let Some(target) = choices.follow_target {
        return Some(UnitQueuedOrder::Follow(target));
    }
    Some(if context.attack_move {
        UnitQueuedOrder::AttackMove(context.destination)
    } else if context.patrol {
        UnitQueuedOrder::Patrol {
            origin: context.origin,
            destination: context.destination,
        }
    } else {
        UnitQueuedOrder::Move(context.destination)
    })
}

/// Turns a click into orders for everybody who is selected.
#[allow(clippy::too_many_arguments)]
pub(crate) fn issue_orders(
    keyboard: Res<ButtonInput<KeyCode>>,
    visible_player: Res<VisiblePlayer>,
    terrain: Res<TerrainField>,
    bounds: Res<MapBounds>,
    grid: Res<NavGrid>,
    mut mode: ResMut<CommandMode>,
    mut pointer: BattlePointer,
    mut told: MessageWriter<TeamCommand>,
    mut given: MessageWriter<OrderGiven>,
    targets: OrderTargets,
    units: Query<(Entity, &Transform, &Unit, &Team), (With<Selected>, Without<Structure>)>,
    producers: Query<(Entity, &Team), (With<Selected>, With<RallyPoint>)>,
) {
    let Some(team) = controlled_player_team(Some(&*visible_player)) else {
        return;
    };
    let input = &mut pointer.input;
    let on_map = input.order_on_map.take();
    let mut click = input.order.take();
    if mode.gives_orders() && click.is_none() {
        click = input.click.take();
    }
    if on_map.is_none() && click.is_none() {
        return;
    }
    // The right button puts away what is in the hand.
    if mode.support_power.is_some() || mode.pending_structure_placement.is_some() {
        mode.clear();
        return;
    }
    let point = on_map.or_else(|| pointer.ground_at(click?, &terrain));
    let Some(point) = point.and_then(|point| validated_terrain_target_in_bounds(point, *bounds))
    else {
        return;
    };
    let thing = click.and_then(|at| targets.under(&pointer, at));
    let choices = targets.choices(team, thing);
    let queue = keyboard.any_pressed([KeyCode::ShiftLeft, KeyCode::ShiftRight]);
    let CommandMode {
        attack_move,
        patrol,
        rally_point,
        ..
    } = *mode;
    if !queue {
        mode.clear();
    }
    let mut tell = |command| told.write(TeamCommand { team, command });

    let selected = units
        .iter()
        .filter(|(.., owner)| **owner == team)
        .collect::<Vec<_>>();
    let mut orders = Vec::new();
    if !rally_point && !selected.is_empty() {
        let members = selected
            .iter()
            .map(|(_, transform, unit, _)| FormationMember::from_unit(transform, unit))
            .collect::<Vec<_>>();
        let places = formation_places(&members, point, &grid, *bounds);
        for ((entity, transform, unit, _), destination) in selected.iter().zip(places) {
            let context = UnitOrderContext {
                force_move: keyboard.any_pressed([KeyCode::AltLeft, KeyCode::AltRight]),
                attack_move,
                patrol,
                origin: transform.translation,
                destination,
            };
            let choices = OrderTargetChoices {
                follow_target: choices.follow_target.filter(|target| target != entity),
                ..choices
            };
            if let Some(order) = desired_order_for_selected_unit(unit, choices, context) {
                orders.push((*entity, order));
            }
        }
    }
    let ordered = !orders.is_empty();
    if ordered {
        tell(PlayerCommand::Orders { orders, queue });
    }

    let target = thing.filter(|thing| targets.is_rally_target(team, *thing));
    let producers = producers
        .iter()
        .filter(|(_, owner)| **owner == team)
        .map(|(entity, _)| entity)
        .collect::<Vec<_>>();
    let rallied =
        !patrol && !producers.is_empty() && (target.is_some() || choices.is_only_ground());
    if rallied {
        tell(PlayerCommand::Rally {
            producers,
            place: point,
            target,
            mode: if attack_move {
                RallyMode::AttackMove
            } else {
                RallyMode::Move
            },
        });
    }

    if ordered || rallied {
        let at = thing
            .and_then(|thing| targets.place_of(thing))
            .unwrap_or(point);
        let mark = if choices.enemy_target.is_some() || attack_move {
            OrderMark::Attack
        } else if choices.anything().is_some() {
            OrderMark::Work
        } else {
            OrderMark::Move
        };
        given.write(OrderGiven { at, mark });
    }
}
