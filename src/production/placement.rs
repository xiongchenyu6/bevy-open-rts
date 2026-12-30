//! Where a building may stand, and the plan of it that the player moves around.

use crate::*;

/// Buildings have to stand this close to others of their owner, measured between the edges.
pub(crate) const BASE_CONSTRUCTION_RADIUS_M: f32 = 9.0;
/// Edges of two bodies on the ground stay this far apart.
const GAP_M: f32 = 0.35;
/// One turn of the plan.
pub(crate) const PLAN_TURN: f32 = std::f32::consts::FRAC_PI_4;

/// What decides on the requirements of a building.
pub(crate) type StructurePrereqItem<'a> = (
    &'a Structure,
    &'a Team,
    &'a Transform,
    Option<&'a UnderConstruction>,
);

/// Why a building cannot stand somewhere.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub(crate) enum SiteProblem {
    OutsideMap,
    MissingTech,
    NoResources,
    TooFarFromBase,
    Occupied,
    GateBlocked,
    UnevenGround,
    WallsIn,
}

impl SiteProblem {
    pub(crate) fn text(self) -> &'static str {
        match self {
            Self::OutsideMap => t("超出地图边界", "Outside the map"),
            Self::MissingTech => t("缺少前置建筑", "Requires another building first"),
            Self::NoResources => t("资源不足", "Not enough resources"),
            Self::TooFarFromBase => t("离基地太远", "Too far from your base"),
            Self::Occupied => t("位置已被占用", "Something is in the way"),
            Self::GateBlocked => t("会堵住大门", "Would block an exit"),
            Self::UnevenGround => t("地面不平整", "The ground is not level"),
            Self::WallsIn => t("会把部队困在里面", "Your units could not get out"),
        }
    }
}

/// The plan of a building in the hand of the player.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct PendingStructurePlacement {
    pub(crate) id: &'static str,
    pub(crate) yaw: f32,
    pub(crate) place: Option<Vec3>,
    /// What is wrong with the place, as of this frame.
    pub(crate) problem: Option<SiteProblem>,
    /// Build it where it is now. Set by the button for fingers.
    pub(crate) confirmed: bool,
}

impl PendingStructurePlacement {
    pub(crate) fn new(id: &'static str) -> Self {
        Self {
            id,
            yaw: GATE_YAW,
            place: None,
            problem: None,
            confirmed: false,
        }
    }

    pub(crate) fn turn(&mut self, turns: i32) {
        self.yaw = (self.yaw + turns as f32 * PLAN_TURN).rem_euclid(std::f32::consts::TAU);
    }
}

pub(crate) fn plan_transform(place: Vec3, yaw: f32) -> Transform {
    Transform::from_translation(place).with_rotation(Quat::from_rotation_y(yaw))
}

/// What a building would cover.
pub(crate) fn plan_plot(def: &registry::EntityDef, place: Vec3, yaw: f32) -> Plot {
    Footprint::of(def).plot(&plan_transform(place, yaw))
}

/// Everything that decides where a building may stand.
#[derive(SystemParam)]
pub(crate) struct BuildingSites<'w, 's> {
    terrain: Res<'w, TerrainField>,
    bounds: Res<'w, MapBounds>,
    grid: Res<'w, NavGrid>,
    relations: Res<'w, TeamRelations>,
    pub(crate) structures: Query<'w, 's, StructurePrereqItem<'static>>,
    bodies: Query<
        'w,
        's,
        (
            &'static Transform,
            &'static Footprint,
            &'static Team,
            Option<&'static Structure>,
            Option<&'static Unit>,
            Option<&'static MovementDomain>,
            Option<&'static Health>,
        ),
        Or<(With<Unit>, With<Structure>, With<ResourceNode>)>,
    >,
}

impl BuildingSites<'_, '_> {
    /// Whether `team` may put a building there now.
    pub(crate) fn check(
        &self,
        team: Team,
        faction: SkirmishFaction,
        def: &registry::EntityDef,
        place: Vec3,
        yaw: f32,
        economies: &Economies,
    ) -> Result<(), SiteProblem> {
        let plan = plan_plot(def, place, yaw);
        if !self.is_on_map(&plan, 0.0) {
            return Err(SiteProblem::OutsideMap);
        }
        if !faction_def(faction).is_some_and(|faction| faction.can_construct(def.id))
            || !requirements_met(def, team, &self.structures)
        {
            return Err(SiteProblem::MissingTech);
        }
        if !self.is_near_base(team, &plan) {
            return Err(SiteProblem::TooFarFromBase);
        }
        self.check_ground(team, def, place, yaw, GAP_M)?;
        if self.walls_in(team, def, place, yaw) {
            return Err(SiteProblem::WallsIn);
        }
        if !economies.get(team).can_afford(def.cost) {
            return Err(SiteProblem::NoResources);
        }
        Ok(())
    }

    fn is_on_map(&self, plan: &Plot, margin: f32) -> bool {
        let reach = plan.extent(Vec2::X).max(plan.extent(Vec2::Y)) + margin;
        xz_distance(plan.at, self.bounds.clamp_ground_point(plan.at, reach)) < 1e-3
    }

    fn is_near_base(&self, team: Team, plan: &Plot) -> bool {
        self.structures
            .iter()
            .any(|(structure, owner, transform, construction)| {
                *owner == team
                    && structure_is_constructed(construction)
                    && registry::entity(structure.id).is_some_and(|def| {
                        Footprint::of(def).plot(transform).room_to(plan)
                            <= BASE_CONSTRUCTION_RADIUS_M
                    })
            })
    }

    fn check_ground(
        &self,
        team: Team,
        def: &registry::EntityDef,
        place: Vec3,
        yaw: f32,
        gap: f32,
    ) -> Result<(), SiteProblem> {
        let plan = plan_plot(def, place, yaw);
        let own_gate = is_producer(def.id)
            .then(|| gate_place(&plan_transform(place, yaw), def.radius, GATE_ROOM_M - GAP_M));
        for (transform, body, owner, structure, unit, domain, health) in &self.bodies {
            if health.is_some_and(|health| health.current <= 0.0)
                || domain == Some(&MovementDomain::Air)
            {
                continue;
            }
            // Friends step aside.
            if unit.is_some_and(|unit| unit.speed > 0.0) && self.relations.are_allied(team, *owner)
            {
                continue;
            }
            let there = body.plot(transform);
            let gap = if unit.is_some() { 0.0 } else { gap };
            if there.room_to(&plan) < gap {
                return Err(SiteProblem::Occupied);
            }
            if unit.is_none() && own_gate.is_some_and(|gate| there.gap(gate) < GATE_ROOM_M) {
                return Err(SiteProblem::GateBlocked);
            }
            if structure.is_some_and(|structure| is_producer(structure.id)) {
                let gate = gate_place(transform, body.half_length(), GATE_ROOM_M - GAP_M);
                if plan.gap(gate) < GATE_ROOM_M {
                    return Err(SiteProblem::GateBlocked);
                }
            }
        }
        if !self.terrain.is_buildable(&plan) {
            return Err(SiteProblem::UnevenGround);
        }
        if own_gate.is_some_and(|gate| !self.is_open(gate, GATE_ROOM_M)) {
            return Err(SiteProblem::GateBlocked);
        }
        Ok(())
    }

    /// Whether a building would close the last way out: for units of this side or of a friend, or
    /// for what their factories and this building itself make.
    fn walls_in(&self, team: Team, def: &registry::EntityDef, place: Vec3, yaw: f32) -> bool {
        let gate = |id: &str, building: &Transform, front: f32| {
            let gate = gate_place(building, front, GATE_ROOM_M - GAP_M);
            Some((gate, widest_product(id)?))
        };
        let own = gate(def.id, &plan_transform(place, yaw), def.radius);
        let others = self.bodies.iter().filter(|(_, _, owner, ..)| {
            **owner == team
                || (**owner != Team::Neutral && self.relations.are_allied(team, **owner))
        });
        let others = others.filter_map(|(transform, body, _, structure, unit, domain, _)| {
            match (structure, unit) {
                (Some(structure), _) => gate(structure.id, transform, body.half_length()),
                (None, Some(unit)) if unit.speed > 0.0 && domain != Some(&MovementDomain::Air) => {
                    Some((transform.translation, body.half_width()))
                }
                _ => None,
            }
        });
        let plan = plan_plot(def, place, yaw);
        self.grid.would_wall_in(&plan, others.chain(own))
    }

    /// Whether vehicles can drive over the whole of a round place.
    fn is_open(&self, place: Vec3, radius: f32) -> bool {
        (0..9).all(|i| {
            let reach = if i == 0 { 0.0 } else { radius };
            let offset = Vec2::from_angle(i as f32 * std::f32::consts::FRAC_PI_4) * reach;
            let point = place + Vec3::new(offset.x, 0.0, offset.y);
            self.bounds.contains_ground_point(point)
                && matches!(self.terrain.ground_at(point), Ground::Open | Ground::Ramp)
        })
    }

    /// Whether a building would stand where workers drive between resources and home.
    fn is_in_the_way_of_workers(&self, team: Team, plan: &Plot) -> bool {
        /// Longer ways lead to another field.
        const WAY_M: f32 = 15.0;
        const HALF_WIDTH_M: f32 = 1.8;
        let is_home = |owner: &Team, structure: Option<&Structure>| {
            *owner == team && structure.is_some_and(is_resource_dropoff_structure)
        };
        let homes = (self.bodies.iter()).filter(|(_, _, owner, kind, ..)| is_home(owner, *kind));
        homes.into_iter().any(|(home, ..)| {
            let home = home.translation;
            let is_deposit =
                |kind: Option<&Structure>, unit: Option<&Unit>| kind.is_none() && unit.is_none();
            (self.bodies.iter())
                .filter(|(_, _, _, kind, unit, ..)| is_deposit(*kind, *unit))
                .map(|(deposit, ..)| deposit.translation)
                .filter(|deposit| xz_distance(home, *deposit) < WAY_M)
                .any(|deposit| {
                    (0..=10).any(|i| plan.gap(home.lerp(deposit, i as f32 / 10.0)) < HALF_WIDTH_M)
                })
        })
    }

    /// The best free site around `wanted`: with lanes of this width to its neighbours, and not
    /// between the resources and home.
    pub(crate) fn find(
        &self,
        team: Team,
        def: &registry::EntityDef,
        wanted: Vec3,
        yaw: f32,
        lane: f32,
    ) -> Option<Vec3> {
        (0..22)
            .flat_map(|ring| {
                let count = if ring == 0 { 1 } else { ring * 5 };
                (0..count).map(move |i| {
                    let offset =
                        Vec2::from_angle(i as f32 / count as f32 * std::f32::consts::TAU + 0.4);
                    wanted + Vec3::new(offset.x, 0.0, offset.y) * ring as f32
                })
            })
            .map(snapped)
            .find(|place| {
                let plan = plan_plot(def, *place, yaw);
                self.is_on_map(&plan, 1.0)
                    && self.is_near_base(team, &plan)
                    && self.check_ground(team, def, *place, yaw, lane).is_ok()
                    && !self.is_in_the_way_of_workers(team, &plan)
                    && !self.walls_in(team, def, *place, yaw)
            })
    }
}

/// Radius of the widest body that comes out of the gate of a building.
fn widest_product(id: &str) -> Option<f32> {
    let factions = registry::FACTION_DEFS.iter();
    let products = factions.filter_map(|faction| faction.production_for(id));
    products
        .flatten()
        .filter_map(|product| registry::entity(product))
        .filter(|product| product.domain == registry::MoveDomain::Terrain)
        .map(|product| product.radius)
        .reduce(f32::max)
}

/// Computer players leave this much room between buildings. The widest tank gets through, also
/// between walls that stand askew to the grid.
pub(crate) const LANE_M: f32 = 3.4;

/// Buildings stand on the corners of the cells of the ground.
fn snapped(place: Vec3) -> Vec3 {
    (place / TERRAIN_CELL_M).round() * TERRAIN_CELL_M
}

/// Moves the plan with the pointer and builds on a click. A finger first shows the place, and
/// builds with a second tap on the plan or with the button.
#[allow(clippy::too_many_arguments)]
pub(crate) fn structure_placement_input(
    keyboard: Res<ButtonInput<KeyCode>>,
    terrain: Res<TerrainField>,
    visible_player: Res<VisiblePlayer>,
    factions: Res<PlayerFactions>,
    economies: Res<Economies>,
    camera: Res<RtsCamera>,
    sites: BuildingSites,
    mut pointer: BattlePointer,
    mut mode: ResMut<CommandMode>,
    mut told: MessageWriter<TeamCommand>,
    mut news: MessageWriter<News>,
    builders: Query<(Entity, &Unit, &Team), With<Selected>>,
) {
    let Some(mut plan) = mode.pending_structure_placement else {
        return;
    };
    let team = controlled_player_team(Some(&*visible_player));
    let (Some(team), Some(def)) = (team, registry::entity(plan.id)) else {
        mode.pending_structure_placement = None;
        return;
    };
    if pointer.input.order.take().is_some() {
        mode.pending_structure_placement = None;
        return;
    }
    if keyboard.just_pressed(KeyCode::BracketLeft) {
        plan.turn(1);
    }
    if keyboard.any_just_pressed([KeyCode::BracketRight, KeyCode::KeyR]) {
        plan.turn(-1);
    }
    let click = pointer.input.click.take();
    let here = if pointer.input.is_finger {
        click.and_then(|at| pointer.ground_at(at, &terrain))
    } else {
        pointer.ground(&terrain)
    };
    let shown = plan.place;
    let mut build = plan.confirmed || (click.is_some() && !pointer.input.is_finger);
    if let Some(here) = here {
        let is_on_plan = shown.is_some_and(|shown| xz_distance(shown, here) < def.radius);
        if pointer.input.is_finger && is_on_plan {
            build = true;
        } else {
            plan.place = Some(snapped(here));
        }
    }
    // Fingers have no resting place, so the plan starts where the camera looks.
    let place = *plan.place.get_or_insert_with(|| snapped(camera.goal.focus));
    plan.confirmed = false;
    let faction = factions.slot_faction(team);
    plan.problem = sites
        .check(team, faction, def, place, plan.yaw, &economies)
        .err();
    mode.pending_structure_placement = Some(plan);
    if !build {
        return;
    }
    if let Some(problem) = plan.problem {
        news.write(News::new(team, Happening::Refused(Refusal::Site(problem))));
        return;
    }
    let builders = builders
        .iter()
        .filter(|(_, unit, owner)| **owner == team && can_unit_construct_structures(unit))
        .map(|(entity, ..)| entity)
        .collect();
    told.write(TeamCommand {
        team,
        command: PlayerCommand::Place {
            builders,
            structure: def.id,
            place,
            yaw: plan.yaw,
        },
    });
    // With Shift the same plan stays in the hand.
    let again = keyboard.any_pressed([KeyCode::ShiftLeft, KeyCode::ShiftRight]);
    mode.pending_structure_placement = again.then_some(PendingStructurePlacement {
        problem: Some(SiteProblem::Occupied),
        ..plan
    });
}

pub(crate) fn requirements_met(
    def: &registry::EntityDef,
    team: Team,
    structures: &Query<StructurePrereqItem<'_>>,
) -> bool {
    first_missing_requirement(def, team, structures).is_none()
}

pub(crate) fn first_missing_requirement(
    def: &registry::EntityDef,
    team: Team,
    structures: &Query<StructurePrereqItem<'_>>,
) -> Option<&'static str> {
    def.requirements
        .iter()
        .copied()
        .find(|needed| !team_has_constructed_structure(team, needed, structures))
}

pub(crate) fn team_has_constructed_structure(
    team: Team,
    id: &str,
    structures: &Query<StructurePrereqItem<'_>>,
) -> bool {
    structures
        .iter()
        .any(|(structure, owner, _, construction)| {
            structure.id == id && *owner == team && structure_is_constructed(construction)
        })
}
