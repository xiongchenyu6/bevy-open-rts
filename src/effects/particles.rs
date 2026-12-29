//! One thing that flies, glows or drifts for a while.

use super::*;

#[derive(Clone, Copy, Debug)]
pub(super) enum Speck {
    /// Plays once.
    Film((f32, f32)),
    /// Goes round from a frame of its own.
    Flame(f32),
    /// Stands upright in a fire.
    Tongue(f32),
    Glow(f32),
    Star(f32),
    /// Seconds of its way that it is long.
    Spark(f32),
    Chip(f32),
    /// Runs outwards along the ground.
    GroundWave(f32),
    Dome,
}

/// The fire of a film goes out in this share of its life. The rest is smoke.
const FIRE_SHARE: f32 = 0.42;

#[derive(Clone, Copy, Debug)]
pub(super) struct Particle {
    speck: Speck,
    at: Vec3,
    velocity: Vec3,
    /// Acceleration upwards.
    lift: f32,
    /// How fast the air slows it down, per second.
    drag: f32,
    /// Negative until it begins.
    age: f32,
    lasts: f32,
    /// Half of its size at the start and at the end.
    size: Vec2,
    turn: f32,
    spin: f32,
    colour: Vec3,
    opacity: f32,
    /// Share of its life in which it appears, and in which it fades.
    fade: Vec2,
    heat: f32,
    ground: f32,
    bounces: bool,
}

impl Particle {
    pub(super) fn new(speck: Speck, at: Vec3, lasts: f32) -> Self {
        Self {
            speck,
            at,
            velocity: Vec3::ZERO,
            lift: 0.0,
            drag: 0.0,
            age: 0.0,
            lasts,
            size: Vec2::ONE,
            turn: 0.0,
            spin: 0.0,
            colour: Vec3::ONE,
            opacity: 1.0,
            fade: vec2(0.0, 1.0),
            heat: 0.0,
            ground: -100.0,
            bounces: false,
        }
    }

    pub(super) fn sized(mut self, from: f32, to: f32) -> Self {
        self.size = vec2(from, to);
        self
    }

    pub(super) fn moving(mut self, velocity: Vec3, drag: f32) -> Self {
        self.velocity = velocity;
        self.drag = drag;
        self
    }

    pub(super) fn lifted(mut self, lift: f32) -> Self {
        self.lift = lift;
        self
    }

    pub(super) fn painted(mut self, colour: Vec3, opacity: f32) -> Self {
        self.colour = colour;
        self.opacity = opacity;
        self
    }

    pub(super) fn hot(mut self, heat: f32) -> Self {
        self.heat = heat;
        self
    }

    pub(super) fn turned(mut self, turn: f32, spin: f32) -> Self {
        self.turn = turn;
        self.spin = spin;
        self
    }

    /// Begins later.
    pub(super) fn after(mut self, seconds: f32) -> Self {
        self.age = -seconds;
        self
    }

    /// Appears within the first share of its life and fades during the last.
    pub(super) fn fading(mut self, rise: f32, fall: f32) -> Self {
        self.fade = vec2(rise, fall);
        self
    }

    pub(super) fn over(mut self, ground: f32) -> Self {
        self.ground = ground;
        self
    }

    pub(super) fn bouncing(mut self) -> Self {
        self.bounces = true;
        self
    }

    /// False when it is over.
    pub(super) fn advance(&mut self, dt: f32) -> bool {
        self.age += dt;
        if self.age < 0.0 {
            return true;
        }
        let dt = dt.min(self.age);
        self.velocity.y += self.lift * dt;
        self.velocity *= (-self.drag * dt).exp();
        self.at += self.velocity * dt;
        self.turn += self.spin * dt;
        if self.bounces && self.at.y < self.ground + 0.04 {
            self.at.y = self.ground + 0.04;
            self.velocity *= Vec3::new(0.45, -0.32, 0.45);
            self.spin *= 0.4;
        }
        self.age < self.lasts
    }

    pub(super) fn sprite(&self, sprites: &Sprites) -> Option<Quad> {
        if self.age < 0.0 {
            return None;
        }
        let t = (self.age / self.lasts).clamp(0.0, 1.0);
        let grown = 1.0 - (1.0 - t) * (1.0 - t);
        let half = self.size.x + (self.size.y - self.size.x) * grown;
        let rise = if self.fade.x > 0.0 {
            (t / self.fade.x).min(1.0)
        } else {
            1.0
        };
        let fall = if self.fade.y > 0.0 {
            ((1.0 - t) / self.fade.y).min(1.0)
        } else {
            1.0
        };
        let colour = self.colour.extend(self.opacity * rise * fall);
        let burning = self.heat * (1.0 - t / FIRE_SHARE).max(0.0);
        let flat = |paint: Paint, measure: f32| {
            let (right, up) = sprites.facing(Vec2::splat(half), self.turn);
            Quad::new(paint, self.at, right, up, colour)
                .with_measure(measure)
                .above(self.ground)
        };
        Some(match self.speck {
            Speck::Film((first, count)) => {
                let frame = first + (t * (count - 1.0)).min(count - 1.001);
                flat(Paint::Film(frame), burning)
            }
            Speck::Flame(own) => {
                let (first, count) = films::FLAME;
                let frame = first + (own * count + self.age * 22.0).rem_euclid(count);
                flat(Paint::Film(frame), self.heat)
            }
            Speck::Tongue(own) => {
                let (right, up) = sprites.facing(vec2(0.75, 1.0) * half, self.turn);
                let colour = Vec3::splat(self.heat).extend(colour.w);
                Quad::new(Paint::Tongue, self.at, right, up, colour)
                    .with_measure(own)
                    .above(self.ground)
            }
            Speck::Glow(middle) => flat(Paint::Glow, middle),
            Speck::Star(own) => flat(Paint::Star, own),
            Speck::Chip(own) => flat(Paint::Chip, own),
            Speck::Dome => flat(Paint::Dome, 0.0),
            Speck::Spark(seconds) => {
                let tail = self.velocity * seconds;
                let tail = tail.clamp_length_min(half * 2.5);
                let (middle, side, along) = sprites.between(self.at - tail, self.at, half);
                Quad::new(Paint::Spark, middle, side, along, colour)
            }
            Speck::GroundWave(width) => {
                let at = self.at.with_y(self.ground + 0.12);
                let (right, ahead) = on_ground(Vec3::Y, 0.0, Vec2::splat(half));
                Quad::new(Paint::Wave, at, right, ahead, colour).with_measure(width)
            }
        })
    }
}
