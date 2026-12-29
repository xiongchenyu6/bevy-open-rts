//! Explosions.

use super::*;

/// Something big has blown up. Shots tell of themselves with [`Struck`].
#[derive(Message, Clone, Copy, Debug)]
pub(crate) struct Burst {
    pub(crate) kind: BurstKind,
    pub(crate) at: Vec3,
    /// Radius of what blew up.
    pub(crate) size: f32,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum BurstKind {
    /// A vehicle on the ground.
    Hull,
    /// An aircraft that begins to fall.
    Aircraft,
    /// The same when it hits the ground.
    Crash,
    Building,
}

const SPARK: Vec3 = Vec3::new(1.0, 0.62, 0.24);
pub(super) const FIRELIGHT: Vec3 = Vec3::new(1.0, 0.52, 0.18);
const SOOT: Vec3 = Vec3::new(0.10, 0.095, 0.09);

impl Effects {
    /// Glowing splinters that fly away from a point.
    pub(super) fn sparks(
        &mut self,
        at: Vec3,
        towards: Vec3,
        count: usize,
        speed: f32,
        colour: Vec3,
    ) {
        for _ in 0..count {
            let away = (towards + self.dice.jitter(1.0)).normalize_or(Vec3::Y);
            let velocity = away * speed * self.dice.within(0.35, 1.0);
            let lasts = self.dice.within(0.18, 0.5);
            self.add(
                Particle::new(Speck::Spark(0.045), at, lasts)
                    .sized(0.022, 0.012)
                    .moving(velocity, 1.6)
                    .lifted(-9.0)
                    .painted(colour, 7.0)
                    .fading(0.0, 0.6),
            );
        }
    }

    /// Splinters and lumps that come down again.
    pub(super) fn chips(
        &mut self,
        at: Vec3,
        ground: f32,
        count: usize,
        speed: f32,
        size: f32,
        colour: Vec3,
    ) {
        for _ in 0..count {
            let velocity = self.dice.upwards() * speed * self.dice.within(0.4, 1.0);
            let half = size * self.dice.within(0.4, 1.2);
            let (own, turn) = (self.dice.unit(), self.dice.within(0.0, TAU));
            let spin = self.dice.within(-14.0, 14.0);
            let shade = self.dice.within(0.6, 1.2);
            let lasts = self.dice.within(0.9, 1.9);
            self.add(
                Particle::new(Speck::Chip(own), at, lasts)
                    .sized(half, half * 0.9)
                    .moving(velocity, 0.3)
                    .lifted(-9.8)
                    .turned(turn, spin)
                    .painted(colour * shade, 1.0)
                    .fading(0.0, 0.2)
                    .over(ground)
                    .bouncing(),
            );
        }
    }

    /// A cloud that drifts away. `size` is its radius in the beginning and at the end.
    pub(super) fn puff(
        &mut self,
        at: Vec3,
        velocity: Vec3,
        size: Vec2,
        lasts: f32,
        colour: Vec3,
        opacity: f32,
    ) {
        // The gas fills a fifth of its frame at first, and then half of it.
        let size = size * vec2(3.6, 2.1);
        let turn = self.dice.within(-2.0, 2.0);
        let spin = self.dice.within(-0.25, 0.25);
        self.add(
            Particle::new(Speck::Film(films::PUFF), at, lasts)
                .sized(size.x, size.y)
                .moving(velocity, 1.1)
                .turned(turn, spin)
                .painted(colour, opacity)
                .fading(0.06, 0.55),
        );
    }

    /// A ball of fire that turns into smoke, about `size` metres across at its largest.
    pub(super) fn fireball(&mut self, at: Vec3, ground: f32, size: f32, delay: f32) {
        let turn = self.dice.within(-0.3, 0.3);
        let half = size * self.dice.within(0.8, 1.0);
        let lasts = 0.9 + 0.35 * size.min(4.0);
        self.add(
            Particle::new(Speck::Film(films::BLAST), at + Vec3::Y * half * 0.35, lasts)
                .sized(half * 0.7, half)
                .turned(turn, 0.0)
                .painted(SOOT * 1.3, 0.85)
                .hot(2.6)
                .fading(0.0, 0.6)
                .over(ground)
                .after(delay),
        );
        self.add(
            Particle::new(Speck::Glow(1.0), at + Vec3::Y * 0.3, 0.12)
                .sized(half * 0.7, half * 1.2)
                .painted(FIRELIGHT, 1.2)
                .after(delay),
        );
        self.flash(
            at,
            FIRELIGHT,
            (0.4 + 0.35 * size).min(1.2),
            0.22 + 0.06 * size,
        );
    }

    /// Earth thrown up by something that hit the ground.
    pub(super) fn dirt(&mut self, at: Vec3, ground: f32, size: f32, (dust, amount): (Vec3, f32)) {
        let turn = self.dice.within(-0.2, 0.2);
        self.add(
            Particle::new(
                Speck::Film(films::DIRT),
                at.with_y(ground + size * 0.55),
                0.5 + 0.3 * size,
            )
            .sized(size * 0.6, size * 0.8)
            .turned(turn, 0.0)
            .painted(dust, 0.40 + 0.25 * amount)
            .fading(0.0, 0.5)
            .over(ground),
        );
        let lumps = (size * 7.0) as usize;
        self.chips(
            at.with_y(ground + 0.1),
            ground,
            lumps,
            3.2 + size,
            0.05 + 0.02 * size,
            dust * 0.45,
        );
    }

    /// Everything that a shell or rocket does where it goes off.
    pub(super) fn explosion(&mut self, field: &TerrainField, at: Vec3, size: f32, on_ground: bool) {
        let ground = field.height_at(at);
        self.fireball(at, ground, size, 0.0);
        self.sparks(
            at,
            Vec3::Y * 0.6,
            (5.0 + size * 5.0) as usize,
            5.0 + size * 2.0,
            SPARK,
        );
        if on_ground {
            self.dirt(at, ground, size * 0.8, dust_of(field.spec().biome));
            self.scorch(field, at, size * 0.8, 0.5, SCORCH_SECONDS);
        }
        for _ in 0..(1.0 + size) as usize {
            let velocity = self.dice.jitter(0.5) + Vec3::Y * self.dice.within(0.5, 1.1);
            let place = at + self.dice.jitter(size * 0.3);
            let lasts = self.dice.within(1.3, 2.4);
            self.puff(
                place,
                velocity,
                vec2(0.2, 0.55) * size.sqrt(),
                lasts,
                SOOT * 1.6,
                0.4,
            );
        }
    }
}

pub(super) fn burst(
    mut bursts: MessageReader<Burst>,
    field: Res<TerrainField>,
    camera: Res<RtsCamera>,
    mut effects: ResMut<Effects>,
) {
    let effects = &mut *effects;
    for burst in bursts.read() {
        let ground = field.height_at(burst.at);
        let (dust, _) = dust_of(field.spec().biome);
        let size = burst.size;
        let steel = Vec3::splat(0.11);
        let near = 1.0 - (xz_distance(camera.goal.focus, burst.at) / 30.0).min(1.0);
        match burst.kind {
            BurstKind::Hull => {
                let at = burst.at + Vec3::Y * 0.35;
                effects.fireball(at, ground, size * 1.9, 0.0);
                let aside = effects.dice.around() * size * 0.4;
                effects.fireball(at + aside, ground, size * 1.2, 0.16);
                effects.sparks(at, Vec3::Y, 16, 8.0, SPARK);
                effects.chips(at, ground, 12, 6.5, 0.085, steel);
                effects.scorch(&field, burst.at, size * 1.7, 0.62, FOR_EVER);
                effects.wave(burst.at, ground, size * 3.0, dust, 0.16);
                effects.shake = (effects.shake + 0.12 * near).min(1.0);
            }
            BurstKind::Aircraft => {
                effects.fireball(burst.at, -100.0, size * 1.7, 0.0);
                effects.sparks(burst.at, Vec3::ZERO, 14, 8.0, SPARK);
                effects.chips(burst.at, ground, 7, 4.0, 0.07, steel);
            }
            BurstKind::Crash => {
                effects.explosion(&field, burst.at, size * 1.9, true);
                effects.scorch(&field, burst.at, size * 1.5, 0.5, FOR_EVER);
                effects.chips(burst.at, ground, 10, 5.5, 0.08, steel);
                effects.shake = (effects.shake + 0.12 * near).min(1.0);
            }
            BurstKind::Building => {
                let count = 3 + size.min(2.0) as usize;
                for i in 0..count {
                    let far = effects.dice.unit().sqrt() * size * 0.8;
                    let place = burst.at + effects.dice.around() * far;
                    let high = effects.dice.within(0.2, 1.4) * size.min(2.0) * 0.6;
                    let ball = effects.dice.within(0.8, 1.2) * size.sqrt();
                    let delay = i as f32 * 0.17 + effects.dice.unit() * 0.08;
                    effects.fireball(place + Vec3::Y * high, ground, ball, delay);
                }
                effects.sparks(burst.at + Vec3::Y, Vec3::Y, 26, 10.0, SPARK);
                let rubble = dust * 0.4 + steel * 0.5;
                effects.chips(burst.at + Vec3::Y * 0.5, ground, 30, 7.5, 0.13, rubble);
                effects.scorch(&field, burst.at, size * 1.5, 0.7, FOR_EVER);
                effects.wave(burst.at, ground, size * 3.2, dust, 0.22);
                // Dust that rolls away on all sides.
                for i in 0..12 {
                    let angle = i as f32 / 12.0 * TAU + effects.dice.unit() * 0.4;
                    let away = Vec3::new(angle.cos(), 0.0, angle.sin());
                    let place = burst.at + away * size * 0.6 + Vec3::Y * 0.35;
                    let speed = effects.dice.within(1.8, 3.4);
                    let lasts = effects.dice.within(1.8, 3.2);
                    effects.puff(
                        place,
                        away * speed + Vec3::Y * 0.3,
                        vec2(0.4, 1.0),
                        lasts,
                        dust * 0.8,
                        0.32,
                    );
                }
                effects.shake = (effects.shake + 0.35 * near).min(1.0);
            }
        }
    }
}

impl Effects {
    /// A ring of pressure along the ground.
    pub(super) fn wave(&mut self, at: Vec3, ground: f32, radius: f32, colour: Vec3, strength: f32) {
        self.add(
            Particle::new(Speck::GroundWave(0.35), at, 0.32 + radius * 0.03)
                .sized(radius * 0.15, radius)
                .painted(colour, strength)
                .over(ground),
        );
    }
}
