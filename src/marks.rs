//! What the game writes onto the battlefield for the player: rings around what is selected, bars
//! for health, marks where an order was given, paths, reaches and plans of buildings.

use bevy::{light::NotShadowCaster, math::vec2};

use crate::*;

const OWN: Vec3 = Vec3::new(0.28, 1.0, 0.45);
const FRIEND: Vec3 = Vec3::new(0.95, 0.82, 0.25);
const ENEMY: Vec3 = Vec3::new(1.0, 0.13, 0.07);
const CLEAR_OWN: Vec3 = Vec3::new(0.35, 0.75, 1.0);
const CLEAR_ENEMY: Vec3 = Vec3::new(1.0, 0.42, 0.0);
const NOBODY: Vec3 = Vec3::new(0.85, 0.85, 0.80);
const WORK: Vec3 = Vec3::new(1.0, 0.72, 0.18);
const REACH: Vec3 = Vec3::new(0.75, 0.88, 1.0);
/// Paths of more units than this say nothing.
const PATHS: usize = 24;
/// Seconds that the paths of an order stay.
const PATH_SECONDS: f32 = 1.6;
const MARK_SECONDS: f32 = 1.0;
/// The ring of an order closes so often in that time.
const PULSES: f32 = 2.0;

/// Draws on the ground and above everything.
#[derive(SystemParam)]
struct Chalk<'w> {
    sprites: ResMut<'w, Sprites>,
    field: Res<'w, TerrainField>,
}

impl Chalk<'_> {
    fn on_ground(
        &mut self,
        paint: Paint,
        measure: f32,
        at: Vec3,
        yaw: f32,
        half: f32,
        colour: Vec4,
    ) {
        let ground = at.with_y(self.field.height_at(at) + 0.02);
        let (right, ahead) = on_ground(self.field.normal_at(at), yaw, Vec2::splat(half));
        let sprite = Quad::new(paint, ground, right, ahead, colour);
        self.sprites.ground.push(sprite.with_measure(measure));
    }

    fn ring(&mut self, at: Vec3, radius: f32, width: f32, colour: Vec4) {
        self.outline(&Plot::disc(at, radius), 0.0, width, colour);
    }

    /// A line around a body, `margin` away from it.
    fn outline(&mut self, outline: &Plot, margin: f32, width: f32, colour: Vec4) {
        let ground = outline.at.with_y(self.field.height_at(outline.at) + 0.02);
        let yaw = (-outline.ahead.x).atan2(-outline.ahead.y);
        let half = vec2(outline.body.half_width(), outline.body.half_length()) + margin;
        let (right, ahead) = on_ground(self.field.normal_at(outline.at), yaw, half);
        let sprite = Quad::new(Paint::Ring, ground, right, ahead, colour);
        let round = outline.body.round() + margin;
        self.sprites
            .ground
            .push(sprite.with_measure(width).with_corners(round));
    }

    /// A dashed line that follows the ground.
    fn path(&mut self, from: Vec3, to: Vec3, colour: Vec4, offset: f32) {
        let length = xz_distance(from, to);
        let count = (length / 0.7).floor().min(160.0) as usize;
        let way = (to - from).with_y(0.0).normalize_or(Vec3::NEG_Z);
        for i in 0..count {
            let at = from + way * ((i as f32 + offset.fract()) * 0.7);
            let ground = at.with_y(self.field.height_at(at) + 0.02);
            let normal = self.field.normal_at(at);
            let along = (way - normal * way.dot(normal)).normalize_or(way);
            let side = along.cross(normal) * 0.045;
            self.sprites
                .ground
                .push(Quad::new(Paint::Dash, ground, side, along * 0.2, colour));
        }
    }

    /// A bar above somebody's head.
    fn bar(&mut self, at: Vec3, half: Vec2, share: f32, colour: Vec3) {
        let (right, up) = self.sprites.facing(half, 0.0);
        let sprite = Quad::new(Paint::Bar, at, right, up, colour.extend(1.0));
        self.sprites.top.push(sprite.with_measure(share));
    }
}

fn colour_of(team: Team, player: Team, relations: &TeamRelations) -> Vec3 {
    let is_clear = has_clear_colors();
    if team == player {
        if is_clear { CLEAR_OWN } else { OWN }
    } else if team == Team::Neutral {
        NOBODY
    } else if relations.are_allied(team, player) {
        FRIEND
    } else if is_clear {
        CLEAR_ENEMY
    } else {
        ENEMY
    }
}

fn health_colour(share: f32) -> Vec3 {
    let yellow = Vec3::new(0.95, 0.62, 0.05);
    let (red, green) = if has_clear_colors() {
        (Vec3::new(0.70, 0.20, 0.0), Vec3::new(0.25, 0.62, 1.0))
    } else {
        (Vec3::new(0.85, 0.05, 0.02), Vec3::new(0.12, 0.78, 0.16))
    };
    if share > 0.5 {
        yellow.lerp(green, ((share - 0.5) * 3.0).min(1.0))
    } else {
        red.lerp(yellow, ((share - 0.2) / 0.3).clamp(0.0, 1.0))
    }
}

type MarkedItem<'a> = (
    Entity,
    &'a Transform,
    &'a Footprint,
    &'a Team,
    &'a VisibilityState,
    Has<Selected>,
    Option<&'a Health>,
    Option<&'a UnderConstruction>,
    Option<&'a Veterancy>,
    Option<&'a FactionShield>,
    Has<RecentDamage>,
    &'a StableId,
);

/// Whoever has less health than this shows it all the time.
const WEAK_BELOW: f32 = 0.5;
/// Who is alive has something left in the bar, however little it is.
const LEAST_SHOWN: f32 = 0.1;

/// Rings around what is selected or under the mouse, and bars over everybody who matters now.
fn mark_things(
    hovered: Res<Hovered>,
    visible: Res<VisiblePlayer>,
    relations: Res<TeamRelations>,
    cast: Res<Cast>,
    models: Res<Assets<Model>>,
    figures: Query<(&Figure, &Transform), Without<Footprint>>,
    things: Query<MarkedItem>,
    mut chalk: Chalk,
) {
    for item in &things {
        let (
            entity,
            place,
            body,
            team,
            sight,
            is_selected,
            health,
            site,
            rank,
            shield,
            is_hurt,
            id,
        ) = item;
        let is_hovered = hovered.0 == Some(entity);
        let is_weak = health.is_some_and(|health| health.ratio() < WEAK_BELOW);
        let is_hurt = is_hurt || (is_weak && site.is_none());
        if !sight.visible || !(is_selected || is_hovered || is_hurt || site.is_some()) {
            continue;
        }
        let colour = colour_of(*team, visible.team, &relations);
        let figure = cast.figure(*id).and_then(|figure| figures.get(figure).ok());
        let place = figure.map_or(place, |(_, transform)| transform);
        let at = place.translation;
        if is_selected || is_hovered {
            let strength = if is_selected { 0.95 } else { 0.5 };
            let width = 0.05 + 0.016 * body.size();
            chalk.outline(&body.plot(place), 0.16, width, colour.extend(strength));
        }
        let Some(health) = health else {
            continue;
        };
        let height = figure
            .and_then(|(figure, _)| models.get(&figure.model))
            .map_or(1.0, |model| model.height);
        let top = at + Vec3::Y * (height + 0.32);
        let half = vec2((body.size() * 0.85).clamp(0.38, 1.7), 0.062);
        if let Some(site) = site {
            chalk.bar(top, half, site.progress(), Vec3::new(0.20, 0.62, 1.0));
            if !is_hurt {
                continue;
            }
        }
        let over = chalk.sprites.up * 0.15;
        let bar = if site.is_some() { top + over } else { top };
        let left = health.ratio();
        chalk.bar(bar, half, left.max(LEAST_SHOWN), health_colour(left));
        if let Some(shield) = shield.filter(|shield| shield.max > 0.0) {
            let share = shield.current / shield.max;
            let half = vec2(half.x, 0.034);
            chalk.bar(
                bar + chalk.sprites.up * 0.10,
                half,
                share,
                Vec3::new(0.12, 0.85, 0.72),
            );
        }
        let rank = rank.map_or(0, |rank| rank.rank);
        for i in 0..rank {
            let aside = half.x + 0.14 + i as f32 * 0.15;
            let (right, up) = chalk.sprites.facing(Vec2::splat(0.09), 0.0);
            let at = bar - chalk.sprites.right * aside;
            let gold = Vec3::new(1.0, 0.74, 0.18).extend(1.0);
            chalk
                .sprites
                .top
                .push(Quad::new(Paint::Arrow, at, right, up, gold));
        }
    }
}

/// How far soldiers have got with taking a building.
fn mark_captures(
    visible: Res<VisiblePlayer>,
    relations: Res<TeamRelations>,
    cast: Res<Cast>,
    models: Res<Assets<Model>>,
    figures: Query<&Figure>,
    capturers: Query<(&CaptureOrder, &Unit, &Team)>,
    buildings: Query<(&Transform, &Footprint, &StableId, &VisibilityState)>,
    mut chalk: Chalk,
) {
    for (order, unit, team) in &capturers {
        let Ok((place, body, id, sight)) = buildings.get(order.target) else {
            continue;
        };
        if order.elapsed <= 0.0 || !sight.visible {
            continue;
        }
        let share = (order.elapsed / capture_time_for_unit(unit)).min(1.0);
        let colour = colour_of(*team, visible.team, &relations);
        // The ring closes in on the building until it belongs to them.
        let margin = 0.2 + 1.2 * (1.0 - share);
        chalk.outline(&body.plot(place), margin, 0.14, colour.extend(0.9));
        let model = cast.figure(*id).and_then(|figure| figures.get(figure).ok());
        let height = model
            .and_then(|figure| models.get(&figure.model))
            .map_or(1.0, |model| model.height);
        let half = vec2((body.size() * 0.85).clamp(0.6, 1.7), 0.10);
        let above = place.translation + Vec3::Y * (height + 0.75);
        chalk.bar(above, half, share, colour);
    }
}

/// Marks of the last orders.
#[derive(Resource, Default)]
struct OrderMarks {
    marks: Vec<(OrderGiven, f32)>,
    /// Seconds since the last order.
    quiet: f32,
}

type TravellerItem<'a> = (
    &'a Transform,
    &'a Team,
    Option<&'a MoveOrder>,
    Option<&'a AttackMoveOrder>,
    Option<&'a PatrolOrder>,
    Option<&'a OrderQueue>,
    Has<AttackOrder>,
);

/// A mark where an order was given, and the way there of everybody who got it.
fn mark_orders(
    time: Res<Time<Real>>,
    keyboard: Res<ButtonInput<KeyCode>>,
    visible: Res<VisiblePlayer>,
    mut given: MessageReader<OrderGiven>,
    mut orders: ResMut<OrderMarks>,
    travellers: Query<TravellerItem, (With<Selected>, With<Unit>)>,
    rallies: Query<(&Transform, &Team, &Footprint, &RallyPoint), With<Selected>>,
    mut chalk: Chalk,
) {
    let dt = time.delta_secs();
    orders.quiet += dt;
    for order in given.read() {
        orders.marks.push((*order, 0.0));
        orders.quiet = 0.0;
    }
    orders.marks.retain_mut(|(_, age)| {
        *age += dt;
        *age < MARK_SECONDS
    });
    for (order, age) in &orders.marks {
        let colour = match order.mark {
            OrderMark::Move => OWN,
            OrderMark::Attack => ENEMY,
            OrderMark::Work => WORK,
        };
        let t = age / MARK_SECONDS;
        let strength = 1.0 - t * t * t;
        let pulse = (t * PULSES).fract();
        let ring = colour.extend(strength * (0.35 + 0.65 * pulse));
        chalk.ring(order.at, 1.55 - 1.05 * pulse, 0.12, ring);
        chalk.ring(order.at, 0.30, 0.16, colour.extend(strength));
    }
    let flow = time.elapsed_secs() * 1.4;
    let shows_all = keyboard.any_pressed([KeyCode::ShiftLeft, KeyCode::ShiftRight]);
    let strength = if shows_all {
        0.75
    } else {
        0.75 * (1.0 - orders.quiet / PATH_SECONDS)
    };
    if strength > 0.02 && travellers.iter().count() <= PATHS {
        for (place, team, to, march, patrol, queue, attacks) in &travellers {
            if *team != visible.team {
                continue;
            }
            let colour = if attacks || march.is_some() {
                ENEMY
            } else {
                OWN
            };
            let mut from = place.translation;
            for place in order_path(to, march, patrol, queue) {
                chalk.path(from, place, colour.extend(strength), flow);
                from = place;
            }
            if xz_distance(from, place.translation) > 1.0 {
                chalk.ring(from, 0.24, 0.08, colour.extend(strength));
            }
        }
    }
    for (place, team, body, rally) in &rallies {
        if *team == visible.team
            && let Some(target) = rally.target
        {
            let gate = gate_place(place, body.half_length(), GATE_ROOM_M);
            chalk.path(gate, target, OWN.extend(0.8), flow);
            chalk.ring(target, 0.42, 0.07, OWN.extend(0.9));
            chalk.ring(target, 0.14, 0.10, OWN.extend(0.9));
        }
    }
}

/// Reach of guns, of the power in the hand and of the plan of a building.
fn mark_reaches(
    mode: Res<CommandMode>,
    visible: Res<VisiblePlayer>,
    pointer: BattlePointer,
    guns: Query<(&Transform, &Team, &Structure, &Weapon, Has<Selected>)>,
    structures: Query<StructurePrereqItem>,
    mut chalk: Chalk,
) {
    for (place, team, structure, weapon, is_selected) in &guns {
        if is_selected && *team == visible.team && is_defence(structure.id) {
            let reach = REACH.extend(0.45);
            chalk.on_ground(
                Paint::Disc,
                0.15,
                place.translation,
                0.0,
                weapon.range,
                reach,
            );
        }
    }
    if let Some(power) = mode.support_power
        && let Some(at) = pointer.ground(&chalk.field)
    {
        let colour = if power.is_for_friends() || power == SupportPowerKind::RadarSweep {
            Vec3::new(0.30, 0.95, 0.80)
        } else {
            Vec3::new(1.0, 0.36, 0.10)
        };
        let radius = power.definition().radius;
        chalk.on_ground(Paint::Disc, 1.0, at, 0.0, radius, colour.extend(0.95));
        chalk.ring(at, 0.3, 0.05, colour.extend(0.9));
    }
    let Some(plan) = mode.pending_structure_placement else {
        return;
    };
    let Some(def) = registry::entity(plan.id) else {
        return;
    };
    // The ground on which building is allowed.
    if plan.problem == Some(SiteProblem::TooFarFromBase) || plan.place.is_none() {
        for (structure, team, place, site) in &structures {
            if *team == visible.team
                && structure_is_constructed(site)
                && let Some(other) = registry::entity(structure.id)
            {
                let reach = other.radius + BASE_CONSTRUCTION_RADIUS_M;
                chalk.on_ground(
                    Paint::Disc,
                    0.25,
                    place.translation,
                    0.0,
                    reach,
                    REACH.extend(0.28),
                );
            }
        }
    }
    if let Some(at) = plan.place {
        let colour = if plan.problem.is_none() { OWN } else { ENEMY };
        chalk.outline(&plan_plot(def, at, plan.yaw), 0.1, 0.07, colour.extend(0.9));
        if let Some(weapon) = def.weapon {
            chalk.on_ground(Paint::Disc, 0.2, at, 0.0, weapon.range, REACH.extend(0.55));
        }
        if is_producer(def.id) {
            // Where units will come out.
            let gate = gate_place(&plan_transform(at, plan.yaw), def.radius, GATE_ROOM_M);
            let out = (gate - at).with_y(0.0).normalize_or(Vec3::NEG_Z);
            let yaw = (-out.x).atan2(-out.z);
            chalk.on_ground(Paint::Arrow, 0.0, gate, yaw, 0.55, colour.extend(0.9));
        }
    }
}

fn is_defence(id: &str) -> bool {
    registry::entity(id).is_some_and(|def| def.weapon.is_some() && def.speed <= 0.0)
}

/// The building that the player is about to place.
#[derive(Component)]
struct PlanFigure(&'static str);

fn show_plan(
    mut commands: Commands,
    mode: Res<CommandMode>,
    visible: Res<VisiblePlayer>,
    factions: Res<PlayerFactions>,
    field: Res<TerrainField>,
    assets: Res<AssetServer>,
    mut shelf: ResMut<ModelShelf>,
    mut shown: Query<(
        Entity,
        &PlanFigure,
        &mut Figure,
        &mut Transform,
        &mut Visibility,
    )>,
) {
    let plan = mode.pending_structure_placement;
    let state = plan.map(|plan| {
        if plan.problem.is_none() {
            Plan::Allowed
        } else {
            Plan::Forbidden
        }
    });
    let mut is_there = false;
    for (entity, figure_of, mut figure, mut transform, mut visibility) in &mut shown {
        let (Some(plan), Some(state)) = (plan.filter(|plan| plan.id == figure_of.0), state) else {
            commands.entity(entity).try_despawn();
            continue;
        };
        is_there = true;
        let is_placed = plan.place.is_some();
        visibility.set_if_neq(if is_placed {
            Visibility::Inherited
        } else {
            Visibility::Hidden
        });
        if let Some(at) = plan.place {
            transform.translation = at.with_y(field.height_at(at));
            transform.rotation = Quat::from_rotation_y(plan.yaw);
        }
        figure.plan = state;
    }
    let (Some(plan), Some(state), false) = (plan, state, is_there) else {
        return;
    };
    let Some(look) = registry::appearance(plan.id, factions.faction(visible.team)) else {
        return;
    };
    let mut figure = Figure::new(shelf.get(look.model, &assets), LinearRgba::WHITE);
    figure.plan = state;
    commands.spawn((
        figure,
        PlanFigure(plan.id),
        NotShadowCaster,
        Visibility::Hidden,
        MatchScopedEntity,
    ));
}

/// Pictures for the menus show the battlefield without bars, rings and buttons.
#[derive(Resource)]
pub(crate) struct Unmarked;

pub(crate) struct MarksPlugin;

impl Plugin for MarksPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<OrderMarks>().add_systems(
            Update,
            (
                mark_reaches,
                mark_things,
                mark_captures,
                mark_orders,
                show_plan,
            )
                .chain()
                .in_set(ViewPhase::Marks)
                .run_if(not(resource_exists::<Unmarked>)),
        );
    }
}
