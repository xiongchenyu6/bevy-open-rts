//! What a battlefield is made of. A map is authored as a few shapes (high ground, ramps, water,
//! rocks, woods, roads) around its centre; [`TerrainSpec::sample`] turns them into height and
//! surface at any point. The simulation grid, the ground mesh, the minimap and the props all call
//! that one function.

use bevy::math::{Mat2, Vec2, vec2};

/// Height of one level of high ground, in metres.
pub(crate) const LEVEL_HEIGHT: f32 = 2.4;
/// The water surface lies a little below the plain.
pub(crate) const WATER_LEVEL: f32 = -0.28;
/// Beds lower than this are too deep to wade.
pub(crate) const WADE_HEIGHT: f32 = -0.62;
const BED_HEIGHT: f32 = -1.7;
const FORD_HEIGHT: f32 = -0.42;
/// How far before a corner of its drawing a road or a shore begins to turn.
const ROAD_BEND_M: f32 = 3.2;
const SHORE_BEND_M: f32 = 12.0;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub(crate) enum Biome {
    #[default]
    Desert,
    Highland,
    Snow,
    Ash,
}

#[derive(Clone, Debug)]
pub(crate) enum Shape {
    Disc(Vec2, f32),
    /// A polyline with a half width.
    Path(Vec<Vec2>, f32),
    Poly(Vec<Vec2>),
}

pub(crate) fn disc(x: f32, y: f32, radius: f32) -> Shape {
    Shape::Disc(vec2(x, y), radius)
}

pub(crate) fn path(half_width: f32, points: &[(f32, f32)]) -> Shape {
    Shape::Path(points.iter().map(|&p| p.into()).collect(), half_width)
}

pub(crate) fn poly(points: &[(f32, f32)]) -> Shape {
    Shape::Poly(points.iter().map(|&p| p.into()).collect())
}

fn segment_distance(p: Vec2, a: Vec2, b: Vec2) -> f32 {
    let ab = b - a;
    let t = ((p - a).dot(ab) / ab.length_squared().max(1e-6)).clamp(0.0, 1.0);
    p.distance(a + ab * t)
}

impl Shape {
    /// Signed distance to the outline, negative inside.
    pub(crate) fn distance(&self, p: Vec2) -> f32 {
        match self {
            Shape::Disc(centre, radius) => p.distance(*centre) - radius,
            Shape::Path(points, half_width) => {
                points
                    .windows(2)
                    .map(|s| segment_distance(p, s[0], s[1]))
                    .fold(f32::INFINITY, f32::min)
                    - half_width
            }
            Shape::Poly(points) => {
                let mut nearest = f32::INFINITY;
                let mut inside = false;
                for i in 0..points.len() {
                    let (a, b) = (points[i], points[(i + 1) % points.len()]);
                    nearest = nearest.min(segment_distance(p, a, b));
                    if (a.y > p.y) != (b.y > p.y)
                        && p.x < (b.x - a.x) * (p.y - a.y) / (b.y - a.y) + a.x
                    {
                        inside = !inside;
                    }
                }
                if inside { -nearest } else { nearest }
            }
        }
    }

    /// The same shape with bends instead of corners, each of them at most `size` long on both
    /// sides of the corner.
    fn bent(&self, size: f32) -> Shape {
        let bend = |from: Vec2, at: Vec2, to: Vec2| {
            let size = (at.distance(from).min(at.distance(to)) * 0.45).min(size);
            let start = at + (from - at).normalize_or_zero() * size;
            let end = at + (to - at).normalize_or_zero() * size;
            (0..=6).map(move |i| {
                let t = i as f32 / 6.0;
                start.lerp(at, t).lerp(at.lerp(end, t), t)
            })
        };
        match self {
            Shape::Disc(..) => self.clone(),
            Shape::Path(points, half_width) => {
                let mut bent = vec![points[0]];
                bent.extend(points.windows(3).flat_map(|it| bend(it[0], it[1], it[2])));
                bent.push(points[points.len() - 1]);
                Shape::Path(bent, *half_width)
            }
            Shape::Poly(points) => {
                let count = points.len();
                let corner = |i: usize| {
                    let (from, to) = (points[(i + count - 1) % count], points[(i + 1) % count]);
                    bend(from, points[i], to)
                };
                Shape::Poly((0..count).flat_map(corner).collect())
            }
        }
    }

    fn turned(&self, m: Mat2) -> Shape {
        let all = |points: &[Vec2]| points.iter().map(|&p| m * p).collect();
        match self {
            Shape::Disc(centre, radius) => Shape::Disc(m * *centre, *radius),
            Shape::Path(points, half_width) => Shape::Path(all(points), *half_width),
            Shape::Poly(points) => Shape::Poly(all(points)),
        }
    }
}

/// Something that people have left behind: a model of `assets/units/`, and the ground it blocks.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Relic {
    pub(crate) model: &'static str,
    pub(crate) at: Vec2,
    /// Where its front points.
    pub(crate) ahead: Vec2,
}

/// What a model covers at the height of a vehicle: from left to right, from front to back.
const FOOTPRINTS: [(&str, [f32; 4]); 14] = [
    ("ne_barrels", [-0.65, 0.82, -0.80, 0.58]),
    ("ne_barrier", [-1.01, 0.60, -1.60, 1.50]),
    ("ne_container", [-0.84, 0.60, -1.32, 1.30]),
    ("ne_container_open", [-0.97, 0.91, -2.09, 1.41]),
    ("ne_crates", [-0.98, 0.83, -0.78, 0.88]),
    ("ne_pipes", [-0.69, 0.82, -2.00, 2.00]),
    ("ne_pylon", [-0.45, 0.45, -0.45, 0.45]),
    ("ne_ruin_1", [-1.46, 1.40, -1.33, 1.44]),
    ("ne_ruin_2", [-1.42, 1.44, -1.36, 1.28]),
    ("ne_skeleton", [-1.04, 1.07, -1.83, 1.85]),
    ("ne_tower", [-1.21, 1.21, -1.19, 0.93]),
    ("ne_truck", [-1.01, 0.76, -1.30, 1.23]),
    ("ne_windmill", [-0.95, 1.49, -0.71, 1.30]),
    ("ne_wreck", [-1.33, 1.06, -1.22, 1.26]),
];

/// A relic whose front is turned by so many degrees from the south towards the east.
pub(crate) fn relic(model: &'static str, x: f32, y: f32, turn: f32) -> Relic {
    let ahead = Vec2::from_angle(-turn.to_radians()).rotate(Vec2::Y);
    Relic {
        model,
        at: vec2(x, y),
        ahead,
    }
}

impl Relic {
    /// Signed distance to the ground it covers, negative inside.
    pub(crate) fn distance(&self, p: Vec2) -> f32 {
        let footprint = FOOTPRINTS.iter().find(|entry| entry.0 == self.model);
        let [left, right, front, back] = footprint.map_or([-1.0, 1.0, -1.0, 1.0], |entry| entry.1);
        let d = p - self.at;
        // Seen from above with the front ahead, the right side lies clockwise of it.
        let own = vec2(d.dot(self.ahead.perp()), -d.dot(self.ahead));
        let middle = vec2(left + right, front + back) / 2.0;
        let q = (own - middle).abs() - vec2(right - left, back - front) / 2.0;
        q.max(Vec2::ZERO).length() + q.max_element().min(0.0)
    }
}

/// A slope from the lower ground at `low` up one level to `high`.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Ramp {
    pub(crate) low: Vec2,
    pub(crate) high: Vec2,
    pub(crate) half_width: f32,
    /// The level at the lower end.
    pub(crate) from: u8,
}

pub(crate) fn ramp(low: (f32, f32), high: (f32, f32), half_width: f32, from: u8) -> Ramp {
    Ramp {
        low: low.into(),
        high: high.into(),
        half_width,
        from,
    }
}

/// How the authored part of a map repeats around the centre, so that all players get the same.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Symmetry {
    HalfTurn,
    QuarterTurns,
    Mirrored,
}

impl Symmetry {
    pub(crate) fn copies(self) -> Vec<Mat2> {
        let mirror = Mat2::from_diagonal(vec2(-1.0, 1.0));
        match self {
            Symmetry::HalfTurn => vec![Mat2::IDENTITY, -Mat2::IDENTITY],
            Symmetry::QuarterTurns => (0..4)
                .map(|i| match i {
                    0 => Mat2::IDENTITY,
                    1 => Mat2::from_cols(Vec2::Y, -Vec2::X),
                    2 => -Mat2::IDENTITY,
                    _ => Mat2::from_cols(-Vec2::Y, Vec2::X),
                })
                .collect(),
            Symmetry::Mirrored => vec![Mat2::IDENTITY, mirror],
        }
    }
}

#[derive(Clone, Debug, Default)]
pub(crate) struct TerrainSpec {
    pub(crate) biome: Biome,
    pub(crate) seed: u32,
    /// Half of the playable rectangle.
    pub(crate) half: Vec2,
    /// High ground with its level.
    pub(crate) high: Vec<(u8, Shape)>,
    pub(crate) ramps: Vec<Ramp>,
    pub(crate) water: Vec<Shape>,
    /// Lanes from bank to bank where the water can be waded through.
    pub(crate) fords: Vec<Shape>,
    pub(crate) rocks: Vec<Shape>,
    pub(crate) woods: Vec<Shape>,
    pub(crate) roads: Vec<Shape>,
    pub(crate) relics: Vec<Relic>,
}

/// The ground at one point.
#[derive(Clone, Copy, Debug, Default)]
pub(crate) struct Sample {
    pub(crate) height: f32,
    /// Distance into the rock field / wood, negative inside.
    pub(crate) rock: f32,
    pub(crate) wood: f32,
    /// 0..1: worn track.
    pub(crate) road: f32,
    /// Metres from the edge of the track towards its middle.
    pub(crate) lane: f32,
    /// 0..1: on a ramp.
    pub(crate) ramp: f32,
}

impl TerrainSpec {
    /// Repeats the authored shapes by the symmetry of the map.
    pub(crate) fn repeated(mut self, symmetry: Symmetry) -> Self {
        let copies = symmetry.copies();
        let all = |shapes: &[Shape]| -> Vec<Shape> {
            copies
                .iter()
                .flat_map(|m| shapes.iter().map(|s| s.turned(*m)))
                .collect()
        };
        let bent = |shapes: &[Shape], size: f32| -> Vec<Shape> {
            shapes.iter().map(|shape| shape.bent(size)).collect()
        };
        self.water = all(&bent(&self.water, SHORE_BEND_M));
        self.fords = all(&self.fords);
        self.rocks = all(&self.rocks);
        self.woods = all(&self.woods);
        self.roads = all(&bent(&self.roads, ROAD_BEND_M));
        self.relics = copies
            .iter()
            .flat_map(|m| {
                self.relics.iter().map(|r| Relic {
                    at: *m * r.at,
                    ahead: *m * r.ahead,
                    ..*r
                })
            })
            .collect();
        self.high = copies
            .iter()
            .flat_map(|m| self.high.iter().map(|(level, s)| (*level, s.turned(*m))))
            .collect();
        self.high.sort_by_key(|(level, _)| *level);
        self.ramps = copies
            .iter()
            .flat_map(|m| {
                self.ramps.iter().map(|r| Ramp {
                    low: *m * r.low,
                    high: *m * r.high,
                    ..*r
                })
            })
            .collect();
        self
    }

    /// Distance to the edge of the playable rectangle, positive outside.
    pub(crate) fn outside(&self, p: Vec2) -> f32 {
        let q = p.abs() - self.half;
        q.max(Vec2::ZERO).length() + q.max_element().min(0.0)
    }

    pub(crate) fn sample(&self, p: Vec2) -> Sample {
        let seed = self.seed;
        // Outlines wander a little, so that drawn straight lines become natural edges.
        let wander = noise(p / 6.5, seed) * 0.9 + noise(p / 2.3, seed ^ 7) * 0.4;
        let distance = |shapes: &[Shape], p: Vec2| {
            shapes
                .iter()
                .map(|s| s.distance(p))
                .fold(f32::INFINITY, f32::min)
        };
        let nearest = |shapes: &[Shape], amount: f32| distance(shapes, p) + wander * amount;
        let track = nearest(&self.roads, 0.9);
        // Away from roads and ramps, cliffs and shores also swing in wide bends.
        let ways = (self.ramps.iter())
            .map(|r| segment_distance(p, r.low, r.high) - r.half_width)
            .fold(track, f32::min);
        let bend = vec2(noise(p / 10.0, seed ^ 47), noise(p / 10.0, seed ^ 53));
        let bent = p + bend * 2.6 * smoothstep(1.0, 6.0, ways);

        let mut height = 0.0f32;
        let cliff = 1.05 + 0.35 * noise(p / 4.0, seed ^ 3);
        for (level, shape) in &self.high {
            let inside = smooth(0.5 - (shape.distance(bent) + wander) / cliff);
            height += (*level as f32 * LEVEL_HEIGHT - height) * inside;
        }

        let mut on_ramp = 0.0f32;
        for r in &self.ramps {
            let axis = r.high - r.low;
            let length = axis.length();
            let axis = axis / length;
            let d = p - r.low;
            let (along, across) = (d.dot(axis), d.dot(axis.perp()).abs());
            if across > r.half_width + 1.0 || along < -1.0 || along > length + 1.0 {
                continue;
            }
            let ends = smooth(along + 1.0) * smooth(length + 1.0 - along);
            let on = smooth((r.half_width - across) / 0.9 + 0.5) * ends;
            let slope = (r.from as f32
                + smoothstep(0.0, 1.0, along / length) * 0.35
                + (along / length).clamp(0.0, 1.0) * 0.65)
                * LEVEL_HEIGHT;
            height += (slope - height) * on;
            on_ramp = on_ramp.max(on);
        }

        // Gentle swell of open ground.
        height += noise(p / 9.0, seed ^ 11) * 0.14 + noise(p / 3.4, seed ^ 13) * 0.05;

        if !self.water.is_empty() {
            let ragged = noise(p / 1.1, seed ^ 61) * 0.22;
            let shore = distance(&self.water, bent) + wander * 0.8 + ragged;
            if shore < 1.5 {
                let sunk = |depth: f32, into: f32| height + (depth - height) * smooth(into);
                let bed = sunk(BED_HEIGHT, (1.2 - shore) / 3.4);
                // The banks of a ford slope gently.
                let shallow = sunk(FORD_HEIGHT, (1.5 - shore) / 3.0).max(bed);
                let ford = nearest(&self.fords, 0.4);
                height = bed + (shallow - bed) * smooth(0.5 - ford / 1.6);
            }
        }

        // The hills around the map stand back here and there.
        let outside = self.outside(p) - 0.7 - 0.9 * noise(p / 5.5, seed ^ 59);
        if outside > -1.0 {
            // Impassable hills frame the map; they stay low towards the camera.
            let near = smoothstep(self.half.y - 6.0, self.half.y + 1.0, p.y);
            let hills = 2.6
                + noise(p / 7.0, seed ^ 17) * 1.5
                + noise(p / 19.0, seed ^ 19) * 2.0
                + outside.max(0.0) * 0.12;
            let rise = smooth((outside - 0.1) / 1.6);
            height += (hills.max(0.9) * (1.0 - 0.55 * near) - height).max(0.0) * rise;
        }

        Sample {
            height,
            rock: nearest(&self.rocks, 1.0),
            wood: nearest(&self.woods, 1.0),
            road: smooth(0.5 - track / 1.8),
            lane: -track,
            ramp: on_ramp,
        }
    }
}

pub(crate) fn smooth(t: f32) -> f32 {
    let t = t.clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

pub(crate) fn smoothstep(from: f32, to: f32, value: f32) -> f32 {
    smooth((value - from) / (to - from))
}

pub(crate) fn hash(x: i32, y: i32, seed: u32) -> u32 {
    let mut h = (x as u32)
        .wrapping_mul(0x9E37_79B1)
        .wrapping_add((y as u32).wrapping_mul(0x85EB_CA77))
        .wrapping_add(seed.wrapping_mul(0xC2B2_AE3D));
    h = (h ^ (h >> 15)).wrapping_mul(0x2C1B_3C6D);
    h = (h ^ (h >> 12)).wrapping_mul(0x297A_2D39);
    h ^ (h >> 15)
}

/// A number in 0..1 that depends only on its arguments.
pub(crate) fn hash01(x: i32, y: i32, seed: u32) -> f32 {
    (hash(x, y, seed) >> 8) as f32 / 16_777_216.0
}

/// Gradient noise, about -1..1.
pub(crate) fn noise(p: Vec2, seed: u32) -> f32 {
    let cell = p.floor();
    let f = p - cell;
    let (x, y) = (cell.x as i32, cell.y as i32);
    let corner = |dx: i32, dy: i32| {
        let h = hash(x + dx, y + dy, seed);
        let g = vec2(
            (h & 0xffff) as f32 / 32_767.5 - 1.0,
            (h >> 16) as f32 / 32_767.5 - 1.0,
        );
        g.dot(f - vec2(dx as f32, dy as f32))
    };
    let u = f * f * f * (f * (f * 6.0 - 15.0) + 10.0);
    let top = corner(0, 0) + (corner(1, 0) - corner(0, 0)) * u.x;
    let bottom = corner(0, 1) + (corner(1, 1) - corner(0, 1)) * u.x;
    (top + (bottom - top) * u.y) * 1.25
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn relics_block_everything_that_a_vehicle_would_drive_through() {
        for (model, _) in FOOTPRINTS {
            let relic = relic(model, 0.0, 0.0, 180.0);
            let through = crate::corners_of(model)
                .into_iter()
                .filter(|corner| (0.1..0.9).contains(&corner.y))
                .find(|corner| relic.distance(vec2(corner.x, corner.z)) > 0.1);
            assert_eq!(through, None, "{model}");
        }
    }
}
