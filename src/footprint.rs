//! The room that things take on the ground, seen from above. What is drawn, what blocks, what can
//! be hit and what has to stay clear all go by the same outline.

use bevy::math::vec2;

use crate::*;

/// The corners of a building are rounded by this share of its size.
const BUILDING_CORNER: f32 = 0.16;
/// And those of a vehicle by this share of its narrower side.
const VEHICLE_CORNER: f32 = 0.4;

/// A box with round corners: `core` is half of the box inside, `round` goes all around it. People,
/// walkers and ore are discs, vehicles are boxes, buildings are squares. The front of the box is
/// the front of the body.
#[derive(Component, Clone, Copy, Debug, PartialEq)]
pub(crate) struct Footprint {
    core: Vec2,
    round: f32,
}

impl Footprint {
    pub(crate) const fn disc(radius: f32) -> Self {
        Self {
            core: Vec2::ZERO,
            round: radius,
        }
    }

    pub(crate) fn of(def: &registry::EntityDef) -> Self {
        let is_building = def.role == registry::EntityRole::Structure;
        let half = vec2(
            def.radius,
            if is_building {
                def.radius
            } else {
                def.half_length
            },
        );
        let round = if is_building {
            half.x * BUILDING_CORNER
        } else if half.x == half.y {
            half.x
        } else {
            half.min_element() * VEHICLE_CORNER
        };
        Self {
            core: half - round,
            round,
        }
    }

    pub(crate) fn half_width(&self) -> f32 {
        self.core.x + self.round
    }

    /// From the middle to the front.
    pub(crate) fn half_length(&self) -> f32 {
        self.core.y + self.round
    }

    /// Radius of a disc of about the same size.
    pub(crate) fn size(&self) -> f32 {
        self.half_width().midpoint(self.half_length())
    }

    /// How round the corners are.
    pub(crate) fn round(&self) -> f32 {
        self.round
    }

    /// Radius of a disc that covers all of it.
    pub(crate) fn reach(&self) -> f32 {
        self.core.length() + self.round
    }

    /// From the middle to where a disc of its width just fills the front of a long body.
    pub(crate) fn spine(&self) -> f32 {
        (self.half_length() - self.half_width()).max(0.0)
    }

    pub(crate) fn is_person(&self) -> bool {
        self.half_width() < 0.5
    }

    pub(crate) fn plot(self, place: &Transform) -> Plot {
        Plot {
            at: place.translation,
            ahead: heading_of(place.rotation),
            body: self,
        }
    }
}

/// The room that two bodies leave between them when they come to rest.
pub(crate) fn elbow_room(a: &Footprint, b: &Footprint) -> f32 {
    match (a.is_person(), b.is_person()) {
        (true, true) => 0.4,
        (false, false) => 0.95,
        _ => 0.35,
    }
}

/// A footprint at its place on the ground.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Plot {
    pub(crate) at: Vec3,
    pub(crate) ahead: Vec2,
    pub(crate) body: Footprint,
}

impl Plot {
    /// A place without any size.
    pub(crate) fn point(at: Vec3) -> Self {
        Self::disc(at, 0.0)
    }

    pub(crate) fn disc(at: Vec3, radius: f32) -> Self {
        Self {
            at,
            ahead: Vec2::NEG_Y,
            body: Footprint::disc(radius),
        }
    }

    /// From the outline to a place on the ground. Less than zero inside.
    pub(crate) fn gap(&self, place: Vec3) -> f32 {
        let beyond = self.seen_from(place.xz()).abs() - self.body.core;
        beyond.max(Vec2::ZERO).length() + beyond.max_element().min(0.0) - self.body.round
    }

    /// A place as it lies to the body: to the side and ahead.
    fn seen_from(&self, place: Vec2) -> Vec2 {
        let offset = place - self.at.xz();
        vec2(self.ahead.perp_dot(offset), self.ahead.dot(offset))
    }

    /// Half of the room it takes along a line.
    pub(crate) fn extent(&self, along: Vec2) -> f32 {
        self.body.round + self.core_extent(along)
    }

    fn core_extent(&self, along: Vec2) -> f32 {
        self.body.core.x * self.ahead.perp_dot(along).abs()
            + self.body.core.y * self.ahead.dot(along).abs()
    }

    /// The room to another outline, and the way on which the other one gets away the soonest.
    /// Less than zero when they overlap.
    pub(crate) fn parting(&self, other: &Plot) -> (f32, Vec2) {
        let round = self.body.round + other.body.round;
        let offset = (other.at - self.at).xz();
        // Two boxes are apart when a side of one of them lies between them.
        let (apart, side) = [
            self.ahead,
            self.ahead.perp(),
            other.ahead,
            other.ahead.perp(),
        ]
        .map(|axis| if offset.dot(axis) < 0.0 { -axis } else { axis })
        .map(|axis| {
            let taken = self.core_extent(axis) + other.core_extent(axis);
            (offset.dot(axis) - taken, axis)
        })
        .into_iter()
        .max_by(|a, b| a.0.total_cmp(&b.0))
        .expect("there are four");
        if apart <= 0.0 {
            return (apart - round, side);
        }
        // Then the shortest line between them ends at a corner.
        let of_other = other.corners().map(|corner| self.way_from_core(corner));
        let of_this = self.corners().map(|corner| -other.way_from_core(corner));
        let way = (of_other.into_iter().chain(of_this))
            .min_by(|a, b| a.length_squared().total_cmp(&b.length_squared()))
            .expect("there are eight");
        (way.length() - round, way.normalize_or(side))
    }

    pub(crate) fn room_to(&self, other: &Plot) -> f32 {
        self.parting(other).0
    }

    /// The corners of the box inside.
    fn corners(&self) -> [Vec2; 4] {
        let (side, ahead) = (
            self.ahead.perp() * self.body.core.x,
            self.ahead * self.body.core.y,
        );
        [side + ahead, side - ahead, -side + ahead, -side - ahead].map(|way| self.at.xz() + way)
    }

    /// From the nearest place of the box inside to `place`.
    fn way_from_core(&self, place: Vec2) -> Vec2 {
        let seen = self.seen_from(place);
        let way = seen - seen.clamp(-self.body.core, self.body.core);
        self.ahead.perp() * way.x + self.ahead * way.y
    }

    /// Where a straight line from one place to another gets into the outline, as a share of its
    /// length.
    pub(crate) fn entry(&self, from: Vec3, to: Vec3) -> Option<f32> {
        // Round corners: a box that is a little smaller comes close enough.
        let half = self.body.core + self.body.round * 0.85;
        let start = self.seen_from(from.xz());
        let way = self.seen_from(to.xz()) - start;
        let (mut enters, mut leaves) = (0.0_f32, 1.0_f32);
        for (start, way, half) in [(start.x, way.x, half.x), (start.y, way.y, half.y)] {
            if way.abs() < 1e-6 {
                if start.abs() > half {
                    return None;
                }
                continue;
            }
            let (one, other) = ((-half - start) / way, (half - start) / way);
            enters = enters.max(one.min(other));
            leaves = leaves.min(one.max(other));
        }
        (enters <= leaves).then_some(enters)
    }

    /// The smallest gap to a straight way.
    pub(crate) fn gap_to_way(&self, from: Vec3, to: Vec3) -> f32 {
        let steps = (xz_distance(from, to) / 0.3).ceil().max(1.0);
        (0..=steps as i32)
            .map(|i| self.gap(from.lerp(to, i as f32 / steps)))
            .fold(f32::INFINITY, f32::min)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn at(x: f32, z: f32) -> Vec3 {
        Vec3::new(x, 0.0, z)
    }

    fn turned(x: f32, z: f32, ahead: Vec2) -> Transform {
        Transform::from_translation(at(x, z)).with_rotation(rotation_towards(ahead))
    }

    fn body(id: &str) -> Footprint {
        Footprint::of(registry::entity(id).unwrap())
    }

    #[test]
    fn everybody_has_a_width_and_a_length() {
        for def in registry::ENTITY_DEFS {
            let body = Footprint::of(def);
            let size = body.half_width().min(body.half_length());
            assert!(size > 0.3, "{} is {size} m thin", def.id);
        }
    }

    #[test]
    fn a_vehicle_reaches_further_ahead_than_aside() {
        let tank = body("Tank");
        assert!(tank.half_length() > tank.half_width() + 0.2);
        let outline = tank.plot(&turned(2.0, 1.0, Vec2::X));
        assert!((outline.gap(at(6.0, 1.0)) - (4.0 - tank.half_length())).abs() < 1e-4);
        assert!((outline.gap(at(2.0, 5.0)) - (4.0 - tank.half_width())).abs() < 1e-4);
        assert!(outline.gap(at(2.0, 1.0)) < -0.8);
    }

    #[test]
    fn a_building_fills_its_corners() {
        let factory = body("VehicleFactory");
        let half = factory.half_width();
        let outline = factory.plot(&turned(0.0, 0.0, Vec2::NEG_Y));
        assert!(outline.gap(at(half * 0.92, half * 0.92)) < 0.0);
        assert!(outline.gap(at(half * 1.05, half * 1.05)) > 0.0);
        let turned = factory.plot(&turned(0.0, 0.0, Vec2::ONE.normalize()));
        assert!(
            turned.gap(at(half * 1.25, 0.0)) < 0.0,
            "the corner points to the side"
        );
        assert!(turned.gap(at(half * 0.8, half * 0.8)) > 0.0);
    }

    #[test]
    fn a_line_enters_a_body_at_its_side_or_passes_it() {
        let tank = body("Tank");
        let outline = tank.plot(&turned(5.0, 0.0, Vec2::NEG_Y));
        let share = outline.entry(at(0.0, 0.0), at(10.0, 0.0)).unwrap();
        assert!((share * 10.0 - (5.0 - tank.half_width())).abs() < 0.1);
        let beside = tank.half_length() + 0.05;
        assert_eq!(outline.entry(at(0.0, beside), at(10.0, beside)), None);
        assert_eq!(outline.entry(at(0.0, 0.0), at(3.5, 0.0)), None, "too short");
        assert_eq!(outline.entry(at(0.0, 4.0), at(10.0, 1.8)), None);
    }

    #[test]
    fn the_way_out_leads_out() {
        let shapes = [
            body("Tank"),
            body("SiegeDrillTank"),
            body("Barracks"),
            Footprint::disc(0.4),
        ];
        for (i, a) in shapes.iter().enumerate() {
            for (j, b) in shapes.iter().enumerate() {
                for turn in 0..24 {
                    let a = a.plot(&turned(0.0, 0.0, Vec2::from_angle(turn as f32 * 0.7)));
                    let place = Vec2::from_angle(turn as f32 * 1.1) * (0.2 + 0.1 * turn as f32);
                    let mut b = b.plot(&turned(place.x, place.y, Vec2::from_angle(turn as f32)));
                    let (room, way) = a.parting(&b);
                    if room < 0.0 {
                        b.at -= Vec3::new(way.x, 0.0, way.y) * room;
                        let left = a.room_to(&b);
                        assert!(left.abs() < 0.02 || left > 0.0, "{i} {j} {turn}: {left}");
                    }
                }
            }
        }
    }

    #[test]
    fn room_between_outlines_is_what_is_left() {
        let shapes = [body("Tank"), body("Refinery"), Footprint::disc(0.75)];
        for (i, a) in shapes.iter().enumerate() {
            for (j, b) in shapes.iter().enumerate() {
                for turn in 0..12 {
                    let a = a.plot(&turned(0.0, 0.0, Vec2::from_angle(turn as f32 * 0.5)));
                    let place = Vec2::from_angle(turn as f32 * 1.1 + 0.3) * 10.0;
                    let b = b.plot(&turned(place.x, place.y, Vec2::from_angle(turn as f32)));
                    // Walk around b and measure what is really left.
                    let edge = (0..720)
                        .map(|k| {
                            let ray = Vec2::from_angle(k as f32 / 720.0 * std::f32::consts::TAU);
                            let mut far = 0.0;
                            while b.gap(b.at + Vec3::new(ray.x, 0.0, ray.y) * far) < 0.0 {
                                far += 0.01;
                            }
                            a.gap(b.at + Vec3::new(ray.x, 0.0, ray.y) * far)
                        })
                        .fold(f32::INFINITY, f32::min);
                    let room = a.room_to(&b);
                    assert!(
                        (room - edge).abs() < 0.03,
                        "{i} {j} {turn}: {room} for {edge}"
                    );
                }
            }
        }
    }
}
