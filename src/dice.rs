//! Random numbers for what is only seen and heard. The rules never use them.

use std::f32::consts::TAU;

use bevy::prelude::*;

pub(crate) struct Dice(u32);

impl Default for Dice {
    fn default() -> Self {
        Self(0x9e37_79b9)
    }
}

impl Dice {
    /// 0..1
    pub(crate) fn unit(&mut self) -> f32 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 17;
        self.0 ^= self.0 << 5;
        (self.0 >> 8) as f32 / 16_777_216.0
    }

    pub(crate) fn within(&mut self, low: f32, high: f32) -> f32 {
        low + (high - low) * self.unit()
    }

    pub(crate) fn chance(&mut self, share: f32) -> bool {
        self.unit() < share
    }

    /// One of `count`, but not the one it was last time.
    pub(crate) fn other(&mut self, count: usize, last: Option<usize>) -> usize {
        match last {
            Some(last) if count > 1 => {
                let step = 1 + (self.unit() * (count - 1) as f32) as usize;
                (last + step.min(count - 1)) % count
            }
            _ => ((self.unit() * count as f32) as usize).min(count.saturating_sub(1)),
        }
    }

    /// How often something with this rate happens in a moment.
    pub(crate) fn times(&mut self, rate: f32, dt: f32) -> usize {
        (rate * dt + self.unit()).floor().max(0.0) as usize
    }

    /// Any direction along the ground.
    pub(crate) fn around(&mut self) -> Vec3 {
        let angle = self.within(0.0, TAU);
        Vec3::new(angle.cos(), 0.0, angle.sin())
    }

    /// Any direction above the ground.
    pub(crate) fn upwards(&mut self) -> Vec3 {
        (self.around() + Vec3::Y * self.within(0.25, 1.6)).normalize()
    }

    /// A point in a ball.
    pub(crate) fn jitter(&mut self, radius: f32) -> Vec3 {
        let [x, y, z] = [(); 3].map(|()| self.within(-1.0, 1.0));
        Vec3::new(x, y, z).clamp_length_max(1.0) * radius
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_same_one_is_never_taken_twice_in_a_row() {
        let mut dice = Dice::default();
        let mut last = None;
        for _ in 0..500 {
            let next = dice.other(5, last);
            assert!(next < 5 && last != Some(next));
            last = Some(next);
        }
        assert_eq!(dice.other(1, Some(0)), 0);
    }
}
