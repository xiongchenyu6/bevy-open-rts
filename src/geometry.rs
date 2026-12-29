//! Small geometry on the ground plane and the screen.

use crate::*;

/// An order this far outside of the map still means its edge.
const BESIDE_THE_MAP_M: f32 = 2.5;

pub(crate) fn validated_terrain_target_in_bounds(point: Vec3, bounds: MapBounds) -> Option<Vec3> {
    if !point.is_finite() {
        return None;
    }
    if point.x < -bounds.half_width - BESIDE_THE_MAP_M
        || point.z < -bounds.half_depth - BESIDE_THE_MAP_M
        || point.x > bounds.half_width + BESIDE_THE_MAP_M
        || point.z > bounds.half_depth + BESIDE_THE_MAP_M
    {
        return None;
    }
    Some(bounds.clamp_ground_point(Vec3::new(point.x, 0.0, point.z), 0.0))
}

pub(crate) fn xz_distance(a: Vec3, b: Vec3) -> f32 {
    xz_distance_squared(a, b).sqrt()
}

pub(crate) fn xz_distance_squared(a: Vec3, b: Vec3) -> f32 {
    Vec2::new(a.x - b.x, a.z - b.z).length_squared()
}
