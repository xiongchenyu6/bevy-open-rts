//! The battlefield as the rules see it: height and surface kind on a grid of [`TERRAIN_CELL_M`],
//! sampled from the map's [`TerrainSpec`]. Movement, building, the minimap and the pictures read
//! the same data, so what is drawn as blocked is blocked.

use std::{
    collections::HashMap,
    sync::{Arc, LazyLock, Mutex},
};

use bevy::math::vec2;

use crate::*;

mod ground;
mod overview;
mod scatter;
mod spec;
mod water;
pub(crate) use ground::{GroundPlugin, halved};
pub(crate) use overview::*;
pub(crate) use scatter::ScatterPlugin;
pub(crate) use spec::*;
pub(crate) use water::WaterPlugin;

/// Grid spacing, equal to a cell of the navigation grid.
pub(crate) const TERRAIN_CELL_M: f32 = 0.5;
/// Height difference across one cell from which ground counts as a cliff (about 36 degrees).
const CLIFF_STEP_M: f32 = 0.36;
/// Boulders stand this high in the way of looks and shots.
const BOULDER_COVER_M: f32 = 1.7;
/// Land that reaches less than this into a line is not in its way.
const GRAZE_M: f32 = 0.3;

/// What covers a cell.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub(crate) enum Ground {
    #[default]
    Open,
    Ramp,
    Cliff,
    Water,
    Rock,
    Wood,
    /// Under a wreck, a ruin or the like.
    Relic,
}

impl Ground {
    pub(crate) fn is_passable(self) -> bool {
        matches!(self, Ground::Open | Ground::Ramp)
    }
}

#[derive(Resource, Clone)]
pub(crate) struct TerrainField {
    spec: &'static TerrainSpec,
    /// Cells along x and z; zero for the empty field, which is an endless plain at height 0.
    width: i32,
    depth: i32,
    heights: Arc<[f32]>,
    ground: Arc<[Ground]>,
    /// How high each cell stands in the way of looks and shots.
    cover: Arc<[f32]>,
}

impl Default for TerrainField {
    fn default() -> Self {
        static PLAIN: LazyLock<TerrainSpec> = LazyLock::new(TerrainSpec::default);
        Self {
            spec: &PLAIN,
            width: 0,
            depth: 0,
            heights: Arc::default(),
            ground: Arc::default(),
            cover: Arc::default(),
        }
    }
}

impl TerrainField {
    pub(crate) fn new(spec: &'static TerrainSpec) -> Self {
        let width = (spec.half.x * 2.0 / TERRAIN_CELL_M).ceil() as i32;
        let depth = (spec.half.y * 2.0 / TERRAIN_CELL_M).ceil() as i32;
        let row = width + 1;
        let heights: Arc<[f32]> = (0..row * (depth + 1))
            .map(|i| {
                let corner = vec2((i % row) as f32, (i / row) as f32) * TERRAIN_CELL_M;
                spec.sample(corner - spec.half).height
            })
            .collect();
        let corners_of = |x: i32, z: i32| {
            [(0, 0), (1, 0), (0, 1), (1, 1)]
                .map(|(dx, dz)| heights[((z + dz) * row + x + dx) as usize])
        };
        let mut ground = (0..width * depth)
            .map(|i| {
                let (x, z) = (i % width, i / width);
                let corners = corners_of(x, z);
                let low = corners.into_iter().fold(f32::INFINITY, f32::min);
                let high = corners.into_iter().fold(f32::NEG_INFINITY, f32::max);
                let centre = vec2(x as f32 + 0.5, z as f32 + 0.5) * TERRAIN_CELL_M - spec.half;
                let sample = spec.sample(centre);
                if sample.height < WADE_HEIGHT {
                    Ground::Water
                } else if high - low > CLIFF_STEP_M {
                    Ground::Cliff
                } else if sample.rock < 0.0 {
                    Ground::Rock
                } else if sample.wood < 0.0 {
                    Ground::Wood
                } else if spec
                    .relics
                    .iter()
                    .any(|relic| relic.distance(centre) < 0.12)
                {
                    Ground::Relic
                } else if sample.ramp > 0.5 {
                    Ground::Ramp
                } else {
                    Ground::Open
                }
            })
            .collect::<Vec<_>>();
        // The rock walls stand a step in front of the slope that they dress.
        let level = |x: i32, z: i32| corners_of(x, z).into_iter().sum::<f32>() / 4.0;
        let is_foot = |i: i32| {
            let (x, z) = (i % width, i / width);
            let own = level(x, z);
            (0..9).any(|k| {
                let (x, z) = (x + k % 3 - 1, z + k / 3 - 1);
                (0..width).contains(&x)
                    && (0..depth).contains(&z)
                    && ground[(z * width + x) as usize] == Ground::Cliff
                    && level(x, z) > own + 0.15
            })
        };
        let feet = (0..width * depth)
            .filter(|&i| ground[i as usize].is_passable() && is_foot(i))
            .collect::<Vec<_>>();
        for i in feet {
            ground[i as usize] = Ground::Cliff;
        }
        let cover = (0..width * depth)
            .map(|i| {
                let boulders = if ground[i as usize] == Ground::Rock {
                    BOULDER_COVER_M
                } else {
                    0.0
                };
                level(i % width, i / width) + boulders
            })
            .collect();
        Self {
            spec,
            width,
            depth,
            heights,
            ground: ground.into(),
            cover,
        }
    }

    /// The field of a catalogue map. Fields are computed once and shared.
    pub(crate) fn of(map: &SkirmishMapDef) -> Self {
        static FIELDS: Mutex<Option<HashMap<&'static str, TerrainField>>> = Mutex::new(None);
        let mut fields = FIELDS
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        fields
            .get_or_insert_default()
            .entry(map.id)
            .or_insert_with(|| Self::new(map.terrain))
            .clone()
    }

    pub(crate) fn is_empty(&self) -> bool {
        self.ground.is_empty()
    }

    pub(crate) fn spec(&self) -> &'static TerrainSpec {
        self.spec
    }

    pub(crate) fn cell_centre(&self, x: i32, z: i32) -> Vec3 {
        let p = vec2(x as f32 + 0.5, z as f32 + 0.5) * TERRAIN_CELL_M - self.spec.half;
        Vec3::new(p.x, 0.0, p.y)
    }

    /// The surface of a cell; everything beyond the map is rock.
    pub(crate) fn ground(&self, x: i32, z: i32) -> Ground {
        if x < 0 || z < 0 || x >= self.width || z >= self.depth {
            return Ground::Rock;
        }
        self.ground[(z * self.width + x) as usize]
    }

    pub(crate) fn ground_at(&self, position: Vec3) -> Ground {
        if self.is_empty() {
            return Ground::Open;
        }
        let cell = (position.xz() + self.spec.half) / TERRAIN_CELL_M;
        self.ground(cell.x.floor() as i32, cell.y.floor() as i32)
    }

    pub(crate) fn height_at(&self, position: Vec3) -> f32 {
        if self.is_empty() {
            return 0.0;
        }
        let p = ((position.xz() + self.spec.half) / TERRAIN_CELL_M).clamp(
            Vec2::ZERO,
            vec2(self.width as f32, self.depth as f32) - 0.001,
        );
        let cell = p.floor();
        let t = p - cell;
        let corner = |dx: i32, dz: i32| {
            self.heights[((cell.y as i32 + dz) * (self.width + 1) + cell.x as i32 + dx) as usize]
        };
        let near = corner(0, 0).lerp(corner(1, 0), t.x);
        let far = corner(0, 1).lerp(corner(1, 1), t.x);
        near.lerp(far, t.y)
    }

    /// The direction the ground faces, for tilting vehicles on slopes.
    pub(crate) fn normal_at(&self, position: Vec3) -> Vec3 {
        let reach = TERRAIN_CELL_M;
        let slope = |offset: Vec3| {
            (self.height_at(position + offset) - self.height_at(position - offset)) / (2.0 * reach)
        };
        Vec3::new(-slope(Vec3::X * reach), 1.0, -slope(Vec3::Z * reach)).normalize()
    }

    #[cfg(test)]
    /// True when a ground step enters a cell that cannot be entered. A body that already stands
    /// in one may leave.
    pub(crate) fn step_blocked(&self, from: Vec3, to: Vec3) -> bool {
        if self.is_empty() || !self.ground_at(from).is_passable() {
            return false;
        }
        let samples = (xz_distance(from, to) / (TERRAIN_CELL_M * 0.4))
            .ceil()
            .max(1.0) as i32;
        (1..=samples).any(|i| {
            !self
                .ground_at(from.lerp(to, i as f32 / samples as f32))
                .is_passable()
        })
    }

    /// True when all of a building stands on open ground.
    pub(crate) fn is_buildable(&self, plan: &Plot) -> bool {
        if self.is_empty() {
            return true;
        }
        let reach = vec2(plan.extent(Vec2::X), plan.extent(Vec2::Y));
        let low = (plan.at.xz() - reach + self.spec.half) / TERRAIN_CELL_M;
        let high = (plan.at.xz() + reach + self.spec.half) / TERRAIN_CELL_M;
        (low.y.floor() as i32..=high.y.floor() as i32).all(|z| {
            (low.x.floor() as i32..=high.x.floor() as i32).all(|x| {
                plan.gap(self.cell_centre(x, z)) > 0.0 || self.ground(x, z) == Ground::Open
            })
        })
    }

    /// How high the land stands in the way of looks and shots at a place, with its boulders.
    pub(crate) fn cover_at(&self, place: Vec2) -> f32 {
        let cell = ((place + self.spec.half) / TERRAIN_CELL_M)
            .floor()
            .as_ivec2();
        let is_inside = |at: i32, size: i32| (0..size).contains(&at);
        if is_inside(cell.x, self.width) && is_inside(cell.y, self.depth) {
            self.cover[(cell.y * self.width + cell.x) as usize]
        } else {
            0.0
        }
    }

    /// Whether neither a cliff nor a boulder stands between two points.
    pub(crate) fn is_clear(&self, from: Vec3, to: Vec3) -> bool {
        let steps = (xz_distance(from, to) / TERRAIN_CELL_M).ceil() as i32;
        self.is_empty()
            || (1..steps).all(|i| {
                let point = from.lerp(to, i as f32 / steps as f32);
                self.cover_at(point.xz()) < point.y + GRAZE_M
            })
    }

    /// Where a camera ray meets the ground.
    pub(crate) fn raycast(&self, origin: Vec3, direction: Vec3) -> Option<Vec3> {
        let direction = Dir3::new(direction).ok()?;
        if self.is_empty() {
            let ray = Ray3d::new(origin, direction);
            return ray.plane_intersection_point(Vec3::ZERO, InfinitePlane3d::new(Vec3::Y));
        }
        let mut above = origin;
        for step in 1..1600 {
            let point = origin + direction * (step as f32 * TERRAIN_CELL_M * 0.5);
            if point.y > self.height_at(point) {
                above = point;
                continue;
            }
            let mut below = point;
            for _ in 0..8 {
                let middle = above.midpoint(below);
                if middle.y <= self.height_at(middle) {
                    below = middle;
                } else {
                    above = middle;
                }
            }
            return Some(below.with_y(self.height_at(below)));
        }
        None
    }
}

/// Puts freshly spawned bodies onto the ground.
pub(crate) fn settle_new_entities_on_terrain(
    field: Res<TerrainField>,
    mut spawned: Query<
        (&mut Transform, Option<&MovementDomain>),
        (
            Or<(
                Added<Unit>,
                Added<Structure>,
                Added<ResourceNode>,
                Added<SupplyCrate>,
            )>,
            Without<MainCamera>,
        ),
    >,
) {
    if field.is_empty() {
        return;
    }
    for (mut transform, domain) in &mut spawned {
        let ground = field.height_at(transform.translation);
        transform.translation.y = match domain {
            Some(MovementDomain::Air) => transform.translation.y.max(ground + 0.6),
            _ => ground,
        };
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn at(x: f32, z: f32) -> Vec3 {
        Vec3::new(x, 0.0, z)
    }

    /// High ground in the east with one ramp, a pond with a ford in the west.
    fn field() -> TerrainField {
        TerrainField::new(Box::leak(Box::new(TerrainSpec {
            half: vec2(20.0, 20.0),
            high: vec![(
                1,
                poly(&[(5.0, -30.0), (23.0, -30.0), (23.0, 30.0), (5.0, 30.0)]),
            )],
            ramps: vec![ramp((-1.0, 0.0), (6.0, 0.0), 2.5, 0)],
            water: vec![path(3.0, &[(-10.0, -30.0), (-10.0, 30.0)])],
            fords: vec![path(2.5, &[(-15.0, 0.0), (-5.0, 0.0)])],
            rocks: vec![disc(-3.0, 13.0, 3.0)],
            ..default()
        })))
    }

    #[test]
    fn heights_follow_plain_ramp_and_high_ground() {
        let field = field();
        assert!(field.height_at(at(-3.0, 0.0)).abs() < 0.3);
        assert!((field.height_at(at(14.0, 0.0)) - LEVEL_HEIGHT).abs() < 0.3);
        let middle = field.height_at(at(2.5, 0.0));
        assert!(middle > 0.7 && middle < LEVEL_HEIGHT - 0.7, "{middle}");
    }

    #[test]
    fn cliffs_water_and_rocks_stop_steps_but_ramps_and_fords_do_not() {
        let field = field();
        assert!(field.step_blocked(at(0.0, -9.0), at(12.0, -9.0)), "cliff");
        assert!(field.step_blocked(at(-3.0, -9.0), at(-10.0, -9.0)), "water");
        assert!(field.step_blocked(at(-3.0, 6.0), at(-3.0, 13.0)), "rocks");
        assert!(!field.step_blocked(at(-3.0, 0.0), at(12.0, 0.0)), "ramp");
        assert!(!field.step_blocked(at(-3.0, 0.0), at(-16.0, 0.0)), "ford");
    }

    #[test]
    fn cliffs_and_boulders_stand_in_the_way_of_looks() {
        let field = field();
        let eye = |x: f32, z: f32| {
            let place = at(x, z);
            place.with_y(field.height_at(place) + 1.2)
        };
        let clear = |from: (f32, f32), to: (f32, f32)| {
            field.is_clear(eye(from.0, from.1), eye(to.0, to.1))
                && field.is_clear(eye(to.0, to.1), eye(from.0, from.1))
        };
        assert!(clear((-3.0, 0.0), (-16.0, 0.0)), "over water");
        assert!(!clear((2.0, -9.0), (19.0, -9.0)), "up the cliff");
        assert!(clear((-6.0, -9.0), (6.5, -9.0)), "to the edge of a cliff");
        assert!(!clear((-3.0, 8.0), (-3.0, 18.0)), "through boulders");
        assert!(clear((9.0, -9.0), (15.0, 9.0)), "along the high ground");
    }

    #[test]
    fn buildings_need_open_level_ground() {
        let field = field();
        assert!(field.is_buildable(&Plot::disc(at(14.0, 0.0), 2.0)));
        assert!(!field.is_buildable(&Plot::disc(at(2.5, 0.0), 1.5)), "ramp");
        assert!(
            !field.is_buildable(&Plot::disc(at(-8.0, 9.0), 2.0)),
            "shore"
        );
        assert!(
            !field.is_buildable(&Plot::disc(at(19.5, 0.0), 2.0)),
            "map edge"
        );
    }

    #[test]
    fn a_ray_lands_on_the_high_ground() {
        let hit = field()
            .raycast(at(14.0, 0.0) + Vec3::Y * 20.0, Vec3::NEG_Y)
            .unwrap();
        assert!((hit.y - LEVEL_HEIGHT).abs() < 0.3, "{hit}");
    }
}
