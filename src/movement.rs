//! How bodies move: along their way, round each other, and never into what blocks them.
//!
//! Soldiers are round and walk where they want, vehicles are long and turn before they drive,
//! aircraft float above everything. Whoever stands idle makes way for friends who have somewhere
//! to be.

use std::collections::HashMap;

use crate::*;

mod march;
pub(crate) use march::*;

/// Height of aircraft above the highest ground near them.
pub(crate) const FLIGHT_HEIGHT_M: f32 = 3.0;
/// Longest step of the simulation.
const STEP_SECONDS: f32 = 1.0 / 30.0;
/// A point order is fulfilled this close to the point.
pub(crate) const ARRIVED_M: f32 = 0.12;
/// Bodies may touch by this much before they are pushed apart.
const TOUCH_M: f32 = 0.02;
/// Share of the radius that has to stay clear of walls while moving. The grid rounds a little.
const WALL_SHARE: f32 = 0.96;
/// Who has not come closer for so long looks for another way.
const HELD_UP_SECONDS: f32 = 0.9;
/// Who is still held up after so many other ways gives up.
const MOST_DETOURS: u8 = 2;
/// Who has to back out of a narrow lane does not try to go on for so long.
const MAKES_WAY_SECONDS: f32 = 3.0;
/// Cells that all searches of one frame may look at.
const SEARCH_BUDGET: usize = 60_000;
/// Share of the elbow room that bodies keep from each other while they march.
const MARCHING_ROOM: f32 = 0.6;
/// Radius of the circle that a plane flies while it waits, and its share of the full speed.
const CIRCLE_M: f32 = 4.5;
const CIRCLING_PACE: f32 = 0.85;
/// No body reaches further from its middle.
const LONGEST_M: f32 = 2.6;
/// Nose and tail back out of a wall at this pace.
const ENDS_PUSH_MPS: f32 = 3.4;

/// Where a unit is going.
#[derive(Component, Clone, Copy, Debug, PartialEq)]
pub(crate) struct MoveOrder {
    /// A place, or a body to come close to.
    pub(crate) target: Plot,
    /// It is enough when its middle is this close to the outline. 0: exactly there.
    pub(crate) within: f32,
}

impl MoveOrder {
    pub(crate) fn to(place: Vec3) -> Self {
        Self {
            target: Plot::point(place),
            within: 0.0,
        }
    }

    pub(crate) fn near(target: Plot, within: f32) -> Self {
        Self { target, within }
    }

    /// Whether a way found for this order is good for another one too.
    pub(crate) fn covers(&self, other: &MoveOrder, tolerance: f32) -> bool {
        self.within == other.within
            && self.target.body == other.target.body
            && xz_distance(self.target.at, other.target.at) <= tolerance
    }

    fn left(&self, at: Vec2) -> f32 {
        self.target.gap(at.extend(0.0).xzy()) - self.within
    }
}

/// The way of a ground unit to the end of its order.
#[derive(Component, Debug)]
pub(crate) struct Way {
    order: MoveOrder,
    points: Vec<Vec3>,
    next: usize,
    /// So many of the first points lead out of a hole.
    tight: usize,
    /// Version of the grid it was found on.
    grid: u64,
    /// How often it was changed because somebody stood in the way.
    detours: u8,
}

impl Way {
    /// Metres from here to its end.
    fn left(&self, from: Vec3) -> f32 {
        let mut at = from;
        let rest = self.points.iter().skip(self.next);
        rest.map(|point| xz_distance(std::mem::replace(&mut at, *point), *point))
            .sum()
    }
}

/// What a unit is doing with its feet. Every unit has one.
#[derive(Component, Clone, Copy, Debug, Default)]
pub(crate) struct Motion {
    /// Metres per second over the ground.
    pub(crate) velocity: Vec2,
    /// Shortest distance to the next point so far, and seconds since it last became shorter.
    closest: f32,
    stuck: f32,
    /// The point that `closest` is about.
    towards: Vec2,
    /// For so many seconds it lets others push it back, because it had blocked the way of one that
    /// blocked its own.
    makes_way: f32,
    /// On a march with others it goes no faster than this.
    pace: Option<f32>,
}

/// The direction in which a unit wants to face when it stands.
#[derive(Component, Clone, Copy, Debug)]
pub(crate) struct FaceTowards(pub(crate) Vec2);

/// On its way out of the building that made it. Walls do not hold it, and nothing else moves it,
/// until it is through the gate.
#[derive(Component, Clone, Copy, Debug)]
pub(crate) struct LeavingGate {
    pub(crate) to: Vec3,
}

/// A vehicle has rolled over somebody.
#[derive(Message, Clone, Copy, Debug)]
pub(crate) struct RolledOver {
    pub(crate) by: Entity,
    pub(crate) victim: Entity,
}

/// The unit vector a body looks along.
pub(crate) fn heading_of(rotation: Quat) -> Vec2 {
    let forward = rotation * Vec3::NEG_Z;
    forward.xz().normalize_or(Vec2::NEG_Y)
}

pub(crate) fn rotation_towards(heading: Vec2) -> Quat {
    Quat::from_rotation_y((-heading.x).atan2(-heading.y))
}

/// Turns one unit vector towards another by at most `angle`.
pub(crate) fn turn_towards(from: Vec2, to: Vec2, angle: f32) -> Vec2 {
    if to == Vec2::ZERO {
        return from;
    }
    let gap = from.angle_to(to);
    Vec2::from_angle(gap.clamp(-angle, angle)).rotate(from)
}

/// Finds ways for everybody who has somewhere to be and no way there yet.
pub(crate) fn plan_ways(
    mut commands: Commands,
    grid: Res<NavGrid>,
    mut search: Local<NavSearch>,
    mut movers: Query<
        (
            Entity,
            &Transform,
            &Footprint,
            &MovementDomain,
            &MoveOrder,
            &mut Motion,
            Option<&Way>,
            Has<FiringPlace>,
        ),
        Without<LeavingGate>,
    >,
    idle: Query<(&Transform, &Footprint, &MovementDomain), (With<Unit>, Without<MoveOrder>)>,
    lost: Query<Entity, (With<Way>, Without<MoveOrder>)>,
) {
    for entity in &lost {
        commands.entity(entity).try_remove::<Way>();
    }
    let is_blocked = |motion: &Motion, way: Option<&Way>| {
        motion.stuck > HELD_UP_SECONDS && way.is_some_and(|way| way.detours < MOST_DETOURS)
    };
    let has_no_way = |order: &MoveOrder, way: Option<&Way>| {
        way.is_none_or(|way| way.grid != grid.version || !way.order.covers(order, 0.05))
    };
    // Who stands in the way: idle ones, and those that are held up themselves. Fighters go around
    // the others from the start.
    let mut standing = Vec::new();
    if movers.iter().any(|(.., order, motion, way, takes_place)| {
        is_blocked(motion, way) || (takes_place && has_no_way(order, way))
    }) {
        standing.extend(
            idle.iter()
                .filter(|(.., domain)| **domain == MovementDomain::Terrain)
                .map(|(place, body, _)| (None, body.plot(place))),
        );
        standing.extend(
            movers
                .iter()
                .filter(|(_, _, _, domain, _, motion, ..)| {
                    **domain == MovementDomain::Terrain && motion.velocity.length() < 0.3
                })
                .map(|(entity, place, body, ..)| (Some(entity), body.plot(place))),
        );
    }
    search.effort = 0;
    for (entity, transform, body, domain, order, mut motion, way, takes_place) in &mut movers {
        if *domain == MovementDomain::Air {
            continue;
        }
        let here = transform.translation;
        // The way to a moving target stays good while the target has not gone far.
        let tolerance = (xz_distance(here, order.target.at) * 0.12).clamp(0.05, 2.0);
        let blocked = is_blocked(&motion, way);
        let keep =
            way.is_some_and(|way| way.grid == grid.version && way.order.covers(order, tolerance));
        if (keep && !blocked) || search.effort > SEARCH_BUDGET {
            continue;
        }
        if !keep {
            motion.makes_way = 0.0;
        }
        if blocked {
            motion.stuck = 0.0;
        }
        let others = if blocked || takes_place {
            standing
                .iter()
                .filter(|(other, _)| *other != Some(entity))
                .map(|(_, other)| *other)
                .filter(|other| xz_distance(other.at, here) < if blocked { 8.0 } else { 14.0 })
                .filter(|other| other.gap(order.target.at) > body.half_width())
                .collect::<Vec<_>>()
        } else {
            Vec::new()
        };
        let to = Destination {
            target: order.target,
            within: order.within,
        };
        let route = grid
            .find_way(&mut search, here, to, body.half_width(), &others)
            .unwrap_or_else(|| Route::straight(order.target.at));
        commands.entity(entity).try_insert(Way {
            order: *order,
            points: route.points,
            next: 0,
            tight: route.tight,
            grid: grid.version,
            detours: way.filter(|_| blocked).map_or(0, |way| way.detours + 1),
        });
    }
}

struct Body {
    entity: Entity,
    team: Team,
    footprint: Footprint,
    air: bool,
    /// Flies on when it has nowhere to go.
    wings: bool,
    soldier: bool,
    crushes: bool,
    crushable: bool,
    /// Nobody can push it.
    fixed: bool,
    /// It fights where it stands.
    fights: bool,
    speed: f32,
    turn: f32,
    at: Vec2,
    heading: Vec2,
    motion: Motion,
    order: Option<MoveOrder>,
    points: Vec<Vec2>,
    next: usize,
    tight: usize,
    face: Option<Vec2>,
    done: bool,
    /// The place outside of the gate it is coming out of.
    gate: Option<Vec2>,
}

impl Body {
    fn plot(&self) -> Plot {
        Plot {
            at: self.at.extend(0.0).xzy(),
            ahead: self.heading,
            body: self.footprint,
        }
    }

    /// The middles of its round ends.
    fn ends(&self) -> [Vec2; 2] {
        let reach = self.heading * self.footprint.spine();
        [self.at + reach, self.at - reach]
    }

    /// Its middle keeps this much room to walls, give or take a little.
    fn girth(&self) -> f32 {
        if self.next < self.tight {
            SQUEEZE_M
        } else {
            self.footprint.half_width()
        }
    }

    fn is_going(&self) -> bool {
        self.gate.is_some() || (self.order.is_some() && !self.done && self.motion.makes_way <= 0.0)
    }

    /// Whether it blocks another one that blocks it, and has to be the one that backs out.
    fn has_to_make_way(&self, other: &Body) -> bool {
        self.is_going()
            && other.is_going()
            && self.motion.stuck > HELD_UP_SECONDS
            && other.motion.stuck > HELD_UP_SECONDS
            && self.entity < other.entity
    }

    /// The place it is heading for now, and the distance left to the end of the way.
    fn course(&self) -> Option<(Vec2, f32)> {
        if let Some(gate) = self.gate {
            return Some((gate, self.at.distance(gate)));
        }
        let order = self.order.filter(|_| !self.done)?;
        if self.air {
            let end = order.target.at.xz();
            return Some((end, self.at.distance(end)));
        }
        let point = *self.points.get(self.next)?;
        let rest = self.points[self.next..]
            .windows(2)
            .map(|leg| leg[0].distance(leg[1]))
            .sum::<f32>();
        Some((point, self.at.distance(point) + rest))
    }

    fn rolls_over(&self, other: &Body, relations: &TeamRelations) -> bool {
        self.crushes
            && other.crushable
            && !self.air
            && !other.air
            && self.motion.velocity.length_squared() > 0.1
            && self.motion.velocity.dot(other.at - self.at) > 0.0
            && relations.are_enemies(self.team, other.team)
    }

    /// How readily it gives way to another one.
    fn gives_way(&self, other: &Body) -> f32 {
        if self.fixed || self.gate.is_some() {
            return 0.0;
        }
        let nature = match (self.soldier, other.soldier) {
            (true, false) => 1.0,
            (false, true) => 0.1,
            _ => 0.5,
        };
        match (self.is_going() || self.fights, other.is_going()) {
            (false, true) => nature * 2.0,
            (true, false) => nature * 0.5,
            _ => nature,
        }
    }
}

/// Bodies by coarse cell, to find neighbours.
struct Crowd(HashMap<(i32, i32), Vec<usize>>);

impl Crowd {
    const CELL_M: f32 = 3.0;

    fn new(bodies: &[Body]) -> Self {
        let mut cells: HashMap<_, Vec<usize>> = HashMap::new();
        for (i, body) in bodies.iter().enumerate() {
            cells.entry(Self::cell(body.at)).or_default().push(i);
        }
        Self(cells)
    }

    fn cell(at: Vec2) -> (i32, i32) {
        let cell = (at / Self::CELL_M).floor();
        (cell.x as i32, cell.y as i32)
    }

    /// Everybody whose middle is less than about `reach` away.
    fn near(&self, at: Vec2, reach: f32) -> impl Iterator<Item = usize> {
        let (low, high) = (Self::cell(at - reach), Self::cell(at + reach));
        (low.1..=high.1)
            .flat_map(move |z| (low.0..=high.0).map(move |x| (x, z)))
            .filter_map(|cell| self.0.get(&cell))
            .flatten()
            .copied()
    }
}

/// The direction and the pace a body wants to take, given who is around.
fn steer(
    i: usize,
    bodies: &[Body],
    crowd: &Crowd,
    grid: &NavGrid,
    relations: &TeamRelations,
) -> Vec2 {
    let me = &bodies[i];
    let Some((point, left)) = me.course() else {
        return Vec2::ZERO;
    };
    let wish = (point - me.at).normalize_or_zero();
    if me.gate.is_some() {
        return wish * me.speed;
    }
    if me.motion.makes_way > 0.0 {
        return Vec2::ZERO;
    }
    if me.wings {
        return wish * me.speed;
    }
    let to_go = me.order.map_or(left, |order| left.min(order.left(me.at)));
    let brake = me.speed * 2.5;
    let mut pace = me
        .speed
        .min((2.0 * brake * to_go.max(0.0)).sqrt().max(me.speed * 0.15));
    let look = 0.8 + me.speed * 0.45;
    let outline = me.plot();
    let mut bend = 0.0;
    for j in crowd.near(me.at, look + me.footprint.half_length() + LONGEST_M) {
        let other = &bodies[j];
        if j == i || other.air != me.air || me.rolls_over(other, relations) {
            continue;
        }
        let offset = other.at - me.at;
        let line = offset.normalize_or(wish);
        let other_outline = other.plot();
        let gap = offset.length() - outline.extent(line) - other_outline.extent(line);
        // To the side: positive if it is on the side of `wish.perp()`.
        let aside = wish.perp_dot(offset);
        let along = other.motion.velocity.dot(wish);
        let goes_along = along > me.speed * 0.3;
        // On a march they keep a little apart.
        let apart = elbow_room(&me.footprint, &other.footprint) * MARCHING_ROOM;
        if goes_along && gap < apart {
            bend -= aside.clamp(-0.5, 0.5) * (1.0 - gap.max(0.0) / apart);
        }
        let room = me.footprint.half_width() + other_outline.extent(wish.perp()) + 0.1;
        if gap > look
            || offset.dot(wish) <= 0.0
            || aside.abs() > room
            || offset.length() > left + me.footprint.half_length()
        {
            continue;
        }
        if goes_along {
            // Stay behind it.
            pace = pace.min(along + ((gap - apart) * 3.0).max(0.0));
            continue;
        }
        let near = 1.0 - (gap / look).clamp(0.0, 1.0);
        let oncoming = along < -0.2;
        let side = if oncoming || aside.abs() < 0.05 {
            -1.0
        } else {
            -aside.signum()
        };
        let will_move =
            !other.fixed && !other.is_going() && relations.are_allied(me.team, other.team);
        bend += side * near * if will_move { 0.5 } else { 1.7 };
    }
    let mut direction = (wish + wish.perp() * bend.clamp(-1.8, 1.8)).normalize_or_zero();
    if !me.air && bend != 0.0 {
        let need = me.footprint.half_width();
        let ahead = |direction: Vec2| grid.room_at(me.at + direction * (need * 0.5 + 0.4));
        if ahead(direction) < need {
            let other_side = (wish - wish.perp() * bend.clamp(-1.8, 1.8)).normalize_or_zero();
            direction = if ahead(other_side) >= need {
                other_side
            } else {
                wish
            };
        }
    }
    direction * pace
}

/// The end of a step that does not lead into walls. Slides along them.
fn step_beside_walls(grid: &NavGrid, at: Vec2, step: Vec2, radius: f32) -> Vec2 {
    let need = radius * WALL_SHARE;
    let here = grid.room_at(at);
    let fits = |place: Vec2| {
        let room = grid.room_at(place);
        room >= need || room >= here
    };
    if fits(at + step) {
        return at + step;
    }
    let away = grid.away_from_walls(at + step);
    let along = step - away * step.dot(away).min(0.0);
    for place in [
        at + along + away * (step.length() * 0.5),
        at + along,
        at + along * 0.5 + away * (step.length() * 0.5),
    ] {
        if fits(place) {
            return place;
        }
    }
    at
}

/// Backs a long body off when its nose or its tail gets into a wall that its middle keeps clear of.
fn keep_ends_clear(grid: &NavGrid, body: &mut Body, dt: f32) {
    if body.footprint.spine() <= 0.0 {
        return;
    }
    let radius = body.girth();
    let pace = ENDS_PUSH_MPS + body.motion.velocity.length();
    for end in body.ends() {
        let lacking = radius * WALL_SHARE - grid.room_at(end);
        if lacking > 0.0 {
            let push = grid.away_from_walls(end) * lacking.min(pace * dt);
            body.at = step_beside_walls(grid, body.at, push, radius);
        }
    }
}

fn advance(
    bodies: &mut [Body],
    dt: f32,
    grid: &NavGrid,
    bounds: MapBounds,
    relations: &TeamRelations,
    rolled_over: &mut Vec<(usize, usize)>,
) {
    let crowd = Crowd::new(bodies);
    let wishes = (0..bodies.len())
        .map(|i| steer(i, bodies, &crowd, grid, relations))
        .collect::<Vec<_>>();
    for (body, wish) in bodies.iter_mut().zip(wishes) {
        let pace = wish.length();
        let direction = wish.normalize_or_zero();
        // Also who has lost all power comes to a halt.
        let gain = body.speed.max(1.5) * 4.0 * dt;
        if body.wings && body.gate.is_none() {
            // Without a goal it goes round in a wide circle.
            let (goal, turn, pace) = if direction == Vec2::ZERO {
                let pace = body.speed * CIRCLING_PACE;
                (body.heading.perp(), pace / CIRCLE_M, pace)
            } else {
                (direction, body.turn, pace)
            };
            body.heading = turn_towards(body.heading, goal, turn * dt);
            let change = body.heading * pace - body.motion.velocity;
            body.motion.velocity += change.clamp_length_max(gain);
        } else if direction == Vec2::ZERO {
            let slower = (body.motion.velocity.length() - gain * 2.0).max(0.0);
            body.motion.velocity = body.motion.velocity.normalize_or_zero() * slower;
            if let Some(face) = body.face {
                body.heading = turn_towards(body.heading, face, body.turn * dt);
            }
        } else if body.soldier || body.air {
            let change = direction * pace - body.motion.velocity;
            body.motion.velocity += change.clamp_length_max(gain);
            // Aircraft look at what they shoot at while they drift into place.
            let look = body.face.filter(|_| body.air).unwrap_or(direction);
            body.heading = turn_towards(body.heading, look, body.turn * dt);
        } else {
            body.heading = turn_towards(body.heading, direction, body.turn * dt);
            let straight = body.heading.dot(direction).max(0.0);
            let wanted = pace * straight * straight;
            let now = body.motion.velocity.length();
            let speed = now + (wanted - now).clamp(-gain * 2.0, gain);
            body.motion.velocity = body.heading * speed;
        }
        if !body.air && body.gate.is_none() {
            keep_ends_clear(grid, body, dt);
        }
        let step = body.motion.velocity * dt;
        if step == Vec2::ZERO {
            continue;
        }
        let from = body.at;
        body.at = if body.air {
            let place = Vec3::new(from.x + step.x, 0.0, from.y + step.y);
            bounds
                .clamp_ground_point(place, body.footprint.half_length())
                .xz()
        } else if body.gate.is_some() {
            from + step
        } else {
            step_beside_walls(grid, from, step, body.girth())
        };
        if !body.air && body.at.distance(from) < step.length() * 0.5 {
            body.motion.velocity *= 0.5;
        }
    }
    part_overlaps(bodies, dt, grid, bounds, relations, rolled_over);
    for body in bodies.iter_mut() {
        follow_way(body, dt);
    }
    finish_crowded(bodies);
}

/// Pushes bodies apart that have come to overlap.
fn part_overlaps(
    bodies: &mut [Body],
    dt: f32,
    grid: &NavGrid,
    bounds: MapBounds,
    relations: &TeamRelations,
    rolled_over: &mut Vec<(usize, usize)>,
) {
    let mut backing_out = Vec::new();
    for _ in 0..3 {
        let crowd = Crowd::new(bodies);
        let mut pushes = vec![Vec2::ZERO; bodies.len()];
        for i in 0..bodies.len() {
            for j in crowd.near(bodies[i].at, bodies[i].footprint.half_length() + LONGEST_M) {
                if j <= i || bodies[i].air != bodies[j].air {
                    continue;
                }
                let (a, b) = (&bodies[i], &bodies[j]);
                let reach = a.footprint.reach() + b.footprint.reach();
                if a.at.distance_squared(b.at) > reach * reach {
                    continue;
                }
                let (room, way) = a.plot().parting(&b.plot());
                let overlap = -room - TOUCH_M;
                if overlap <= 0.0 {
                    continue;
                }
                let over = if a.rolls_over(b, relations) {
                    Some((i, j))
                } else if b.rolls_over(a, relations) {
                    Some((j, i))
                } else {
                    None
                };
                if let Some((by, victim)) = over {
                    let under = bodies[by].plot().gap(bodies[victim].plot().at);
                    let is_under = under < 0.1;
                    if is_under && !rolled_over.contains(&(by, victim)) {
                        rolled_over.push((by, victim));
                    }
                    continue;
                }
                if a.has_to_make_way(b) {
                    backing_out.push(i);
                } else if b.has_to_make_way(a) {
                    backing_out.push(j);
                }
                let (give_a, give_b) = (a.gives_way(b), b.gives_way(a));
                if give_a + give_b <= 0.0 {
                    continue;
                }
                let axis = if a.at == b.at {
                    Vec2::from_angle(i as f32 * 2.4)
                } else {
                    way
                };
                let share = give_a / (give_a + give_b);
                pushes[i] -= axis * overlap * share;
                pushes[j] += axis * overlap * (1.0 - share);
            }
        }
        for (body, push) in bodies.iter_mut().zip(pushes) {
            if push == Vec2::ZERO {
                continue;
            }
            let push = push.clamp_length_max(5.0 * dt);
            body.at = if body.air {
                let place = Vec3::new(body.at.x + push.x, 0.0, body.at.y + push.y);
                bounds
                    .clamp_ground_point(place, body.footprint.half_length())
                    .xz()
            } else {
                step_beside_walls(grid, body.at, push, body.footprint.half_width())
            };
        }
    }
    for i in backing_out {
        bodies[i].motion.makes_way = MAKES_WAY_SECONDS;
    }
}

/// Takes the next leg of the way, or notices the end of it.
fn follow_way(body: &mut Body, dt: f32) {
    if let Some(gate) = body.gate {
        if body.at.distance(gate) <= 0.2 {
            body.gate = None;
        }
        return;
    }
    if body.motion.makes_way > 0.0 {
        body.motion.makes_way -= dt;
        // It goes on from wherever it is by then.
        body.motion.closest = f32::MAX;
        body.motion.stuck = 0.0;
        return;
    }
    let Some(order) = body.order.filter(|_| !body.done) else {
        return;
    };
    let slack = match order.within {
        _ if body.wings => CIRCLE_M * 0.5,
        within if within > 0.0 => 0.0,
        _ => ARRIVED_M,
    };
    if order.left(body.at) <= slack {
        body.done = true;
        return;
    }
    if !body.air {
        let last = body.points.len().saturating_sub(1);
        // Who has to get near something goes on until it is.
        let end = if order.within > 0.0 { 0.03 } else { ARRIVED_M };
        while let Some(point) = body.points.get(body.next) {
            let reached = if body.next < last { 0.45 } else { end };
            if body.at.distance(*point) > reached {
                break;
            }
            body.next += 1;
        }
        if body.next > last {
            // As close as it gets.
            body.done = !body.points.is_empty();
            return;
        }
    }
    let Some((point, _)) = body.course().filter(|_| body.speed > 0.0) else {
        return;
    };
    let left = body.at.distance(point);
    if body.motion.towards != point {
        body.motion.towards = point;
        body.motion.closest = left;
        body.motion.stuck = 0.0;
    } else if left < body.motion.closest - 0.04 {
        body.motion.closest = left;
        body.motion.stuck = 0.0;
    } else {
        body.motion.stuck += dt;
    }
    if body.motion.stuck > 5.0 {
        body.motion.stuck = 0.0;
        body.done = true;
    }
}

/// Who cannot get closer because friends already stand around the goal has arrived too.
fn finish_crowded(bodies: &mut [Body]) {
    let crowd = Crowd::new(bodies);
    let finished = (0..bodies.len())
        .filter(|&i| {
            let me = &bodies[i];
            let Some(order) = me.order.filter(|order| !me.done && order.within <= 0.0) else {
                return false;
            };
            let goal = order.target.at.xz();
            let left = me.at.distance(goal);
            let outline = me.plot();
            me.motion.stuck > 0.4
                && left < 5.0
                && crowd
                    .near(me.at, me.footprint.half_length() + LONGEST_M)
                    .any(|j| {
                        let other = &bodies[j];
                        j != i
                            && other.air == me.air
                            && !other.is_going()
                            && outline.room_to(&other.plot()) < 0.25
                            && other.at.distance(goal) < left
                    })
        })
        .collect::<Vec<_>>();
    for i in finished {
        bodies[i].done = true;
    }
}

/// Moves every unit for one frame.
pub(crate) fn move_units(
    mut commands: Commands,
    time: Res<Time>,
    grid: Res<NavGrid>,
    terrain: Res<TerrainField>,
    bounds: Res<MapBounds>,
    relations: Res<TeamRelations>,
    mut rolled_over: MessageWriter<RolledOver>,
    mut units: Query<(
        Entity,
        &Team,
        &Unit,
        &MovementDomain,
        &Footprint,
        &Health,
        &mut Transform,
        &mut Motion,
        Option<&MoveOrder>,
        Option<&mut Way>,
        Option<&FaceTowards>,
        Option<&HoldPosition>,
        Option<&ChronoRelay>,
        Option<&EmpDisabled>,
        (Option<&LeavingGate>, Has<AttackOrder>),
    )>,
) {
    let mut bodies = units
        .iter()
        .filter(|(_, _, _, _, _, health, ..)| health.current > 0.0)
        .map(
            |(
                entity,
                team,
                unit,
                domain,
                footprint,
                _,
                transform,
                motion,
                order,
                way,
                face,
                hold,
                haste,
                emp,
                (gate, attacks),
            )| {
                let def = registry::entity(unit.id);
                let speed = motion.pace.map_or(unit.speed, |pace| pace.min(unit.speed));
                let disabled = emp.is_some_and(|emp| emp.remaining > 0.0);
                let haste = haste.map_or(1.0, |haste| haste.speed_multiplier);
                let way_out = way.map_or(0, |way| way.tight.saturating_sub(way.next));
                Body {
                    entity,
                    team: *team,
                    footprint: *footprint,
                    air: *domain == MovementDomain::Air,
                    wings: def.is_some_and(|def| def.has_wings) && !disabled,
                    soldier: is_infantry_unit(unit),
                    crushes: unit.can_crush,
                    crushable: unit.can_be_crushed,
                    fixed: disabled || (order.is_none() && hold.is_some_and(|hold| hold.enabled)),
                    fights: attacks && order.is_none(),
                    speed: if disabled { 0.0 } else { speed * haste },
                    turn: def.map_or(4.0, |def| def.turn_rate) * haste,
                    at: transform.translation.xz(),
                    heading: heading_of(transform.rotation),
                    motion: *motion,
                    order: order.copied().filter(|_| !disabled),
                    points: way.map_or(Vec::new(), |way| {
                        way.points[way.next.min(way.points.len())..]
                            .iter()
                            .map(|point| point.xz())
                            .collect()
                    }),
                    next: 0,
                    tight: way_out,
                    face: face.map(|face| face.0).filter(|_| !disabled),
                    done: false,
                    gate: gate.map(|gate| gate.to.xz()),
                }
            },
        )
        .collect::<Vec<_>>();

    let mut crushed = Vec::new();
    let mut left = time.delta_secs().min(0.25);
    while left > 1e-4 {
        let dt = left.min(STEP_SECONDS);
        left -= dt;
        advance(&mut bodies, dt, &grid, *bounds, &relations, &mut crushed);
    }
    for (by, victim) in crushed {
        rolled_over.write(RolledOver {
            by: bodies[by].entity,
            victim: bodies[victim].entity,
        });
    }

    for body in bodies {
        let Ok((entity, .., mut transform, mut motion, order, way, _, _, _, _, (gate, ..))) =
            units.get_mut(body.entity)
        else {
            continue;
        };
        *motion = body.motion;
        let here = Vec3::new(body.at.x, 0.0, body.at.y);
        let height = if body.air {
            flight_height(
                &terrain,
                here,
                body.heading,
                transform.translation.y,
                time.delta_secs(),
            )
        } else {
            terrain.height_at(here)
        };
        let place = here.with_y(height);
        if transform.translation != place {
            transform.translation = place;
        }
        let rotation = rotation_towards(body.heading);
        if transform.rotation.angle_between(rotation) > 1e-4 {
            transform.rotation = rotation;
        }
        if let Some(mut way) = way {
            way.next += body.next;
        }
        if gate.is_some() && body.gate.is_none() {
            commands.entity(entity).try_remove::<LeavingGate>();
        }
        if body.done && order.is_some() {
            commands.entity(entity).try_remove::<(MoveOrder, Way)>();
        }
    }
}

/// Seconds between two looks at the idle ones, and how many step aside each time.
const LOOK_SECONDS: f32 = 0.5;
const STEPS_ASIDE: usize = 6;
/// Who has less than this share of the elbow room stands too close.
pub(crate) const CROWDED: f32 = 0.5;
/// Nobody goes further for it.
const LONGEST_STEP_ASIDE_M: f32 = 4.0;

type IdlerFilter = (
    IdleUnitOrderFilter,
    Without<LeavingGate>,
    Without<EmpDisabled>,
);

/// Units that have come to rest shoulder to shoulder take a step aside.
pub(crate) fn step_aside(
    mut commands: Commands,
    time: Res<Time>,
    mut next_look: Local<f32>,
    grid: Res<NavGrid>,
    idle: Query<(Entity, Option<&HoldPosition>), IdlerFilter>,
    units: Query<
        (
            Entity,
            &Transform,
            &Footprint,
            &MovementDomain,
            Option<&MoveOrder>,
        ),
        With<Unit>,
    >,
) {
    *next_look -= time.delta_secs();
    if *next_look > 0.0 {
        return;
    }
    *next_look = LOOK_SECONDS;
    // Where everybody stands or is about to stand.
    let mut plots = units
        .iter()
        .filter(|(.., domain, _)| **domain == MovementDomain::Terrain)
        .map(|(entity, place, body, _, order)| {
            let mut plot = body.plot(place);
            if let Some(order) = order.filter(|order| order.within <= 0.0) {
                plot.at = order.target.at;
            }
            (entity, plot)
        })
        .collect::<Vec<_>>();
    let mut steps = 0;
    for i in 0..plots.len() {
        let (entity, plot) = plots[i];
        let is_free = idle.get(entity);
        if is_free.is_err() || is_free.is_ok_and(|(_, hold)| hold.is_some_and(|it| it.enabled)) {
            continue;
        }
        let near = plots
            .iter()
            .filter(|(other, _)| *other != entity)
            .map(|(_, other)| *other)
            .filter(|other| xz_distance(other.at, plot.at) < LONGEST_STEP_ASIDE_M + LONGEST_M * 2.0)
            .collect::<Vec<_>>();
        let is_crowded = near
            .iter()
            .any(|other| plot.room_to(other) < elbow_room(&plot.body, &other.body) * CROWDED);
        if !is_crowded {
            continue;
        }
        let place = grid.free_place(plot.at, plot, &near);
        if xz_distance(place, plot.at) > LONGEST_STEP_ASIDE_M {
            continue;
        }
        commands.entity(entity).try_insert(MoveOrder::to(place));
        plots[i].1.at = place;
        steps += 1;
        if steps >= STEPS_ASIDE {
            break;
        }
    }
}

/// Aircraft rise in time for the high ground in front of them and sink slowly behind it.
fn flight_height(terrain: &TerrainField, at: Vec3, heading: Vec2, now: f32, dt: f32) -> f32 {
    let ahead = Vec3::new(heading.x, 0.0, heading.y);
    let ground = [0.0, 1.5, 3.5]
        .into_iter()
        .map(|reach| terrain.height_at(at + ahead * reach))
        .fold(f32::NEG_INFINITY, f32::max);
    let wanted = ground + FLIGHT_HEIGHT_M;
    now + (wanted - now).clamp(-1.5 * dt, 4.0 * dt)
}

/// One unit of a group that is sent somewhere.
#[derive(Clone, Copy, Debug)]
pub(crate) struct FormationMember {
    pub(crate) position: Vec3,
    pub(crate) footprint: Footprint,
    pub(crate) domain: MovementDomain,
    /// Small numbers stand in front.
    pub(crate) rank: u8,
}

impl FormationMember {
    pub(crate) fn from_unit(transform: &Transform, unit: &Unit) -> Self {
        let def = registry::entity(unit.id);
        Self {
            position: transform.translation,
            footprint: def.map_or(Footprint::disc(0.5), Footprint::of),
            domain: def.map_or(MovementDomain::Terrain, |def| {
                MovementDomain::from_registry(def.domain)
            }),
            rank: match def.and_then(|def| def.weapon.map(|weapon| (def, weapon))) {
                None => 3,
                Some((_, weapon)) if !weapon.can_attack_ground => 3,
                Some((_, weapon)) if weapon.range > 11.0 => 4,
                Some((def, _)) if def.armour == registry::Armour::Heavy => 0,
                Some((def, _)) if def.armour == registry::Armour::Infantry => 2,
                Some(_) => 1,
            },
        }
    }
}

/// Places around `target` for a group: rows across the direction of march, strong vehicles in
/// front, artillery behind, everybody with room and on ground that can be reached. The order of
/// the result is that of `members`.
pub(crate) fn formation_places(
    members: &[FormationMember],
    target: Vec3,
    grid: &NavGrid,
    bounds: MapBounds,
) -> Vec<Vec3> {
    let mut places = vec![target; members.len()];
    for domain in [MovementDomain::Terrain, MovementDomain::Air] {
        let mut order = (0..members.len())
            .filter(|&i| members[i].domain == domain)
            .collect::<Vec<_>>();
        if order.is_empty() {
            continue;
        }
        let middle = order.iter().map(|&i| members[i].position).sum::<Vec3>() / order.len() as f32;
        let march = (target - middle).xz().normalize_or(Vec2::NEG_Y);
        let right = -march.perp();
        order.sort_by_key(|&i| members[i].rank);
        let gap = |i: usize| elbow_room(&members[i].footprint, &members[i].footprint);
        let width_of = |i: usize| members[i].footprint.half_width() * 2.0 + gap(i);
        let length_of = |i: usize| members[i].footprint.half_length() * 2.0 + gap(i);
        let area = order
            .iter()
            .map(|&i| width_of(i) * length_of(i))
            .sum::<f32>();
        let width = (area.sqrt() * 1.35).max(2.0);

        // Fill rows from the front.
        let mut rows: Vec<Vec<usize>> = vec![Vec::new()];
        let mut filled = 0.0;
        for &i in &order {
            if filled + width_of(i) > width + 0.01 && filled > 0.0 {
                rows.push(Vec::new());
                filled = 0.0;
            }
            filled += width_of(i);
            rows.last_mut().expect("there is a row").push(i);
        }
        let depth_of = |row: &Vec<usize>| row.iter().map(|&i| length_of(i)).fold(0.0, f32::max);
        let total = rows.iter().map(depth_of).sum::<f32>();
        let mut behind = -total * 0.5;
        let mut taken: Vec<Plot> = Vec::new();
        for mut row in rows {
            let depth = depth_of(&row);
            // Nobody has to cross the way of a neighbour.
            row.sort_by(|&a, &b| {
                let side = |i: usize| members[i].position.xz().dot(right);
                side(a).total_cmp(&side(b))
            });
            let mut along = -row.iter().map(|&i| width_of(i)).sum::<f32>() * 0.5;
            for i in row {
                let member = members[i];
                let offset = right * (along + width_of(i) * 0.5) - march * (behind + depth * 0.5);
                along += width_of(i);
                let wanted = bounds.clamp_ground_point(
                    target + Vec3::new(offset.x, 0.0, offset.y),
                    member.footprint.half_length(),
                );
                let wanted = Plot {
                    at: wanted,
                    ahead: march,
                    body: member.footprint,
                };
                if domain == MovementDomain::Terrain {
                    places[i] = grid.free_place(member.position, wanted, &taken);
                } else {
                    places[i] = wanted.at;
                }
                taken.push(Plot {
                    at: places[i],
                    ..wanted
                });
            }
            behind += depth;
        }
    }
    places
}

#[cfg(test)]
mod tests;
