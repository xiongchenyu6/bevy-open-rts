//! Shots from the muzzle to where they land.

use super::*;

/// Where figures are, for everything that starts or ends at one.
#[derive(SystemParam)]
pub(super) struct Stage<'w, 's> {
    cast: Res<'w, Cast>,
    models: Res<'w, Assets<Model>>,
    figures: Query<'w, 's, (&'static Actor, &'static Figure, &'static Transform)>,
    pub(super) field: Res<'w, TerrainField>,
}

/// Mouth of a gun: place and direction.
struct Muzzle {
    at: Vec3,
    towards: Vec3,
    /// How big its flash is.
    size: f32,
    energy: Vec3,
}

impl Stage<'_, '_> {
    /// The mouth that fires at `target`: the next one of a gun with several barrels, or the one on
    /// the right side of a body that has some on all sides.
    fn muzzle(&self, shooter: StableId, barrel: u8, target: Vec3) -> Option<Muzzle> {
        let (actor, figure, transform) = self.figures.get(self.cast.figure(shooter)?).ok()?;
        let damage = actor
            .def
            .and_then(|def| def.weapon)
            .map_or(40.0, |weapon| weapon.damage);
        let size = (damage / 55.0).cbrt().clamp(0.6, 1.7);
        let energy = energy_of(actor.faction);
        let ahead = transform.rotation * Vec3::NEG_Z;
        let model = self.models.get(&figure.model)?;
        let pose = Pose {
            recoil: 0.0,
            ..figure.pose
        };
        let way = (target - transform.translation).normalize_or(ahead);
        let mouths = model
            .marks(MarkKind::Muzzle)
            .map(|mark| {
                let (at, towards) = model.place(mark, &pose);
                (transform.transform_point(at), transform.rotation * *towards)
            })
            .collect::<Vec<_>>();
        let best = mouths
            .iter()
            .map(|(_, aim)| aim.dot(way))
            .fold(-1.0, f32::max);
        let facing = mouths.iter().filter(|(_, aim)| aim.dot(way) > best - 0.3);
        let facing = facing.copied().collect::<Vec<_>>();
        let (at, towards) = match facing.len() {
            0 => (
                transform.translation + ahead * 0.4 + Vec3::Y * model.height * 0.6,
                ahead,
            ),
            count => facing[barrel as usize % count],
        };
        Some(Muzzle {
            at,
            towards,
            size,
            energy,
        })
    }

    /// The middle of somebody, where shots go.
    fn middle(&self, thing: Option<StableId>) -> Option<Vec3> {
        let (_, _, transform) = self.figures.get(self.cast.figure(thing?)?).ok()?;
        Some(transform.translation + Vec3::Y * BODY_HEIGHT_M)
    }
}

/// A shot in the air.
pub(super) struct Flying {
    kind: WeaponKind,
    from: Vec3,
    to: Vec3,
    target: Option<StableId>,
    age: f32,
    flight: f32,
    /// How high it goes above the straight line.
    arc: f32,
    size: f32,
    energy: Vec3,
}

/// A beam or lightning that joins a gun and its target for a moment.
pub(super) struct Ray {
    is_jagged: bool,
    shooter: StableId,
    barrel: u8,
    from: Vec3,
    to: Vec3,
    target: Option<StableId>,
    age: f32,
    lasts: f32,
    size: f32,
    energy: Vec3,
}

const GUN: Vec3 = Vec3::new(1.0, 0.68, 0.34);
const SMOKE: Vec3 = Vec3::new(0.55, 0.53, 0.50);

pub(super) fn launch(mut fired: MessageReader<Fired>, stage: Stage, mut effects: ResMut<Effects>) {
    let effects = &mut *effects;
    for shot in fired.read() {
        let Some(gun) = stage.muzzle(shot.shooter, shot.barrel, shot.to) else {
            continue;
        };
        let Muzzle {
            at,
            towards,
            size,
            energy,
        } = gun;
        let flying = |effects: &mut Effects, arc: f32| {
            effects.flying.push(Flying {
                kind: shot.kind,
                from: at,
                to: shot.to,
                target: shot.target,
                age: 0.0,
                flight: shot.flight.max(0.02),
                arc,
                size,
                energy,
            });
        };
        let far = at.distance(shot.to);
        match shot.kind {
            WeaponKind::Bullet | WeaponKind::Flak => {
                effects.muzzle_flash(at, towards, 0.17 + 0.05 * size, GUN, 0.18);
                flying(effects, 0.0);
            }
            WeaponKind::Shell | WeaponKind::Mortar => {
                effects.muzzle_flash(at, towards, 0.48 * size, GUN, 1.0 * size);
                effects.sparks(at, towards * 1.6, 5, 7.0, GUN);
                for i in 0..4 {
                    let speed = effects.dice.within(1.2, 4.2) * size;
                    let aside = effects.dice.jitter(0.5);
                    let lasts = effects.dice.within(0.6, 1.3);
                    effects.puff(
                        at + towards * 0.12 * i as f32,
                        towards * speed + aside,
                        vec2(0.13, 0.5) * size,
                        lasts,
                        SMOKE,
                        0.55,
                    );
                }
                let ground = stage.field.height_at(at);
                if at.y - ground < 1.4 * size {
                    // The shot blows dust off the ground.
                    let (dust, amount) = dust_of(stage.field.spec().biome);
                    effects.wave(at.with_y(ground), ground, 1.5 * size, dust, 0.22 * amount);
                }
                let arc = if shot.kind == WeaponKind::Mortar {
                    far * 0.42
                } else {
                    far * 0.015
                };
                flying(effects, arc);
            }
            WeaponKind::Rocket => {
                effects.muzzle_flash(at, towards, 0.3 * size, GUN, 0.4 * size);
                for _ in 0..4 {
                    let speed = effects.dice.within(1.0, 3.5);
                    let aside = effects.dice.jitter(0.5);
                    let lasts = effects.dice.within(0.5, 1.1);
                    effects.puff(
                        at,
                        -towards * speed + aside,
                        vec2(0.12, 0.45),
                        lasts,
                        SMOKE * 1.3,
                        0.6,
                    );
                }
                flying(effects, far * 0.09);
            }
            WeaponKind::Flame => {
                let way = (shot.to - at).normalize_or(towards);
                for i in 0..7 {
                    let speed = effects.dice.within(8.5, 11.5);
                    let lasts = (far / speed + 0.10) * effects.dice.within(0.85, 1.15);
                    let own = effects.dice.unit();
                    let aside = effects.dice.jitter(0.9);
                    let turn = effects.dice.within(-3.0, 3.0);
                    effects.add(
                        Particle::new(Speck::Flame(own), at, lasts)
                            .sized(0.08, 0.62)
                            .moving(way * speed + aside, 0.4)
                            .lifted(1.6)
                            .turned(turn, aside.x * 3.0)
                            .painted(Vec3::splat(0.12), 0.9)
                            .hot(2.8)
                            .fading(0.05, 0.4)
                            .after(i as f32 * 0.03),
                    );
                }
                effects.flash(at + way * far * 0.5, blasts::FIRELIGHT, 0.55, 0.3);
            }
            WeaponKind::Bolt => {
                effects.muzzle_flash(at, towards, 0.3 * size, energy, 0.5 * size);
                flying(effects, 0.0);
            }
            WeaponKind::Bomb => flying(effects, 0.0),
            WeaponKind::Beam | WeaponKind::Arc => {
                let is_jagged = shot.kind == WeaponKind::Arc;
                effects.muzzle_flash(at, towards, 0.34 * size, energy, 0.9 * size);
                effects.rays.push(Ray {
                    is_jagged,
                    shooter: shot.shooter,
                    barrel: shot.barrel,
                    from: at,
                    to: shot.to,
                    target: shot.target,
                    age: 0.0,
                    lasts: if is_jagged { 0.30 } else { 0.42 },
                    size,
                    energy,
                });
            }
            WeaponKind::Drill => {
                let ground = stage.field.height_at(shot.to);
                effects.sparks(shot.to, -towards + Vec3::Y, 7, 6.0, GUN);
                effects.chips(shot.to, ground, 2, 3.0, 0.05, Vec3::splat(0.12));
                effects.flash(shot.to, GUN, 0.25, 0.12);
            }
        }
    }
}

impl Effects {
    /// A tongue of fire out of the barrel, a ragged star around the mouth and their light.
    fn muzzle_flash(&mut self, at: Vec3, towards: Vec3, size: f32, colour: Vec3, light: f32) {
        let (own, turn) = (self.dice.unit(), self.dice.within(0.0, TAU));
        let long = size * self.dice.within(2.6, 3.4);
        self.add(
            // Its bright end is at the barrel.
            Particle::new(Speck::Spark(-long), at, 0.075)
                .sized(size * 0.52, size * 0.30)
                .moving(towards, 0.0)
                .painted(colour, 9.0),
        );
        self.add(
            Particle::new(Speck::Star(own), at + towards * size * 0.3, 0.06)
                .sized(size * 0.7, size * 0.9)
                .turned(turn, 0.0)
                .painted(colour, 5.0),
        );
        self.add(
            Particle::new(Speck::Glow(0.6), at, 0.10)
                .sized(size * 1.9, size * 2.2)
                .painted(colour, 0.9),
        );
        self.flash(at, colour, light, 0.12);
    }
}

/// Moves shots on their way and draws them.
pub(super) fn fly(
    time: Res<Time>,
    stage: Stage,
    mut effects: ResMut<Effects>,
    mut sprites: ResMut<Sprites>,
) {
    let dt = time.delta_secs();
    let effects = &mut *effects;
    let mut flying = std::mem::take(&mut effects.flying);
    flying.retain_mut(|shot| {
        if let Some(place) = stage.middle(shot.target) {
            shot.to = place;
        }
        let before = shot.place((shot.age / shot.flight).min(1.0));
        shot.age += dt;
        if shot.age >= shot.flight {
            return false;
        }
        let at = shot.place(shot.age / shot.flight);
        let way = (at - before).normalize_or((shot.to - shot.from).normalize_or(Vec3::Y));
        shot.draw(at, way, before, effects, &mut sprites);
        true
    });
    effects.flying = flying;

    let mut rays = std::mem::take(&mut effects.rays);
    rays.retain_mut(|ray| {
        ray.age += dt;
        if ray.age >= ray.lasts {
            return false;
        }
        if let Some(gun) = stage.muzzle(ray.shooter, ray.barrel, ray.to) {
            ray.from = gun.at;
        }
        if let Some(place) = stage.middle(ray.target) {
            ray.to = place;
        }
        ray.draw(effects, &mut sprites);
        true
    });
    effects.rays = rays;
}

impl Flying {
    fn place(&self, t: f32) -> Vec3 {
        if self.kind == WeaponKind::Bomb {
            // It keeps the pace of the aircraft and falls faster and faster.
            return self
                .from
                .lerp(self.to, t)
                .with_y(self.from.y + (self.to.y - self.from.y) * t * t);
        }
        self.from.lerp(self.to, t) + Vec3::Y * self.arc * 4.0 * t * (1.0 - t)
    }

    fn draw(
        &self,
        at: Vec3,
        way: Vec3,
        before: Vec3,
        effects: &mut Effects,
        sprites: &mut Sprites,
    ) {
        let mut streak = |length: f32, half_width: f32, colour: Vec3, strength: f32| {
            let tail = at - way * length.min(at.distance(self.from));
            let (middle, side, along) = sprites.between(tail, at, half_width);
            sprites.air.push(Quad::new(
                Paint::Spark,
                middle,
                side,
                along,
                colour.extend(strength),
            ));
        };
        match self.kind {
            WeaponKind::Bullet => streak(1.1, 0.032, Vec3::new(1.0, 0.78, 0.42), 6.0),
            WeaponKind::Flak => streak(0.9, 0.045, Vec3::new(1.0, 0.50, 0.22), 6.5),
            WeaponKind::Shell => {
                streak(
                    0.9 * self.size,
                    0.075 * self.size,
                    Vec3::new(1.0, 0.66, 0.30),
                    8.0,
                );
                glow(
                    sprites,
                    at,
                    0.26 * self.size,
                    Vec3::new(1.0, 0.62, 0.28),
                    1.0,
                );
            }
            WeaponKind::Bolt => {
                streak(1.5 * self.size, 0.085 * self.size, self.energy, 9.0);
                glow(sprites, at, 0.42 * self.size, self.energy, 1.6);
            }
            WeaponKind::Mortar | WeaponKind::Rocket | WeaponKind::Bomb => {
                let half = match self.kind {
                    WeaponKind::Rocket => vec2(0.05, 0.24),
                    WeaponKind::Mortar => vec2(0.085, 0.20),
                    _ => vec2(0.12, 0.30),
                } * self.size;
                let (middle, side, along) =
                    sprites.between(at - way * half.y, at + way * half.y, half.x);
                let steel = Vec3::new(0.24, 0.25, 0.26).extend(1.0);
                sprites
                    .air
                    .push(Quad::new(Paint::Dart, middle, side, along, steel));
                if self.kind == WeaponKind::Rocket {
                    let tail = at - way * half.y;
                    glow(sprites, tail, 0.30, blasts::FIRELIGHT, 2.6);
                    let (middle, side, along) = sprites.between(tail - way * 0.45, tail, 0.07);
                    let flame = Vec3::new(1.0, 0.6, 0.25).extend(8.0);
                    sprites
                        .air
                        .push(Quad::new(Paint::Spark, middle, side, along, flame));
                }
                // A trail without gaps, no matter how long the frame was.
                let gap = if self.kind == WeaponKind::Rocket {
                    0.16
                } else {
                    0.42
                };
                let steps = (before.distance(at) / gap).ceil().clamp(1.0, 8.0) as usize;
                if self.kind != WeaponKind::Bomb {
                    for i in 0..steps {
                        let place = before.lerp(at, i as f32 / steps as f32) - way * half.y;
                        let drift = effects.dice.jitter(0.22);
                        let (size, lasts, opacity) = if self.kind == WeaponKind::Rocket {
                            (vec2(0.075, 0.30), effects.dice.within(0.6, 1.1), 0.62)
                        } else {
                            (vec2(0.05, 0.16), 0.5, 0.3)
                        };
                        effects.puff(place, drift, size, lasts, SMOKE * 1.4, opacity);
                    }
                }
            }
            _ => {}
        }
    }
}

pub(super) fn glow(sprites: &mut Sprites, at: Vec3, half: f32, colour: Vec3, strength: f32) {
    let (right, up) = sprites.facing(Vec2::splat(half), 0.0);
    let sprite = Quad::new(Paint::Glow, at, right, up, colour.extend(strength));
    sprites.air.push(sprite.with_measure(1.0));
}

impl Ray {
    fn draw(&self, effects: &mut Effects, sprites: &mut Sprites) {
        let t = self.age / self.lasts;
        let strength = (t * 12.0).min(1.0) * (1.0 - t).powf(0.7);
        let half = 0.17 * self.size;
        if self.is_jagged {
            for (branch, wide) in [(0, 1.0), (1, 0.6)] {
                bolt(
                    self.from,
                    self.to,
                    half * 0.8 * wide,
                    self.energy,
                    strength * 5.0 * wide,
                    branch,
                    effects,
                    sprites,
                );
            }
        } else {
            let (middle, side, along) =
                sprites.between(self.from, self.to, half * (1.15 - 0.5 * t));
            let colour = self.energy.extend(strength * 5.5);
            sprites
                .air
                .push(Quad::new(Paint::Beam, middle, side, along, colour).with_measure(1.0));
        }
        glow(
            sprites,
            self.from,
            0.42 * self.size,
            self.energy,
            strength * 2.6,
        );
        glow(
            sprites,
            self.to,
            0.62 * self.size,
            self.energy,
            strength * 3.4,
        );
        effects.flash(self.to, self.energy, 0.8 * strength, 0.05);
        if effects.dice.chance(0.5) {
            effects.sparks(
                self.to,
                Vec3::Y * 0.4,
                2,
                5.0,
                self.energy.lerp(Vec3::ONE, 0.4),
            );
        }
    }
}

/// Lightning between two points. It jumps to another way about twenty times a second.
#[allow(clippy::too_many_arguments)]
pub(super) fn bolt(
    from: Vec3,
    to: Vec3,
    half_width: f32,
    colour: Vec3,
    strength: f32,
    branch: i32,
    effects: &mut Effects,
    sprites: &mut Sprites,
) {
    let way = to - from;
    let length = way.length();
    if length < 0.05 {
        return;
    }
    let count = (length / 0.45).ceil().clamp(3.0, 26.0) as usize;
    let side = way.cross(sprites.back).normalize_or(sprites.right);
    let other = way.cross(side).normalize_or(sprites.up);
    let jump = (effects.clock * 22.0) as i32 * 7 + branch * 131;
    let swing = 0.13 * length.sqrt() * (1.0 + 0.7 * branch as f32);
    let mut last = from;
    for i in 1..=count {
        let t = i as f32 / count as f32;
        let calm = (t * (1.0 - t) * 4.0).sqrt();
        let own = |salt: u32| hash01(i as i32 + jump, jump, salt) * 2.0 - 1.0;
        let next = from + way * t + (side * own(0x71) + other * own(0x72) * 0.6) * swing * calm;
        let (middle, wide, along) = sprites.between(last, next, half_width);
        sprites.air.push(
            Quad::new(
                Paint::Beam,
                middle,
                wide,
                along * 1.06,
                colour.extend(strength),
            )
            .with_measure(1.0),
        );
        last = next;
    }
}

/// Shows what shots do where they land.
pub(super) fn land(
    mut struck: MessageReader<Struck>,
    field: Res<TerrainField>,
    factions: Res<PlayerFactions>,
    mut effects: ResMut<Effects>,
) {
    let effects = &mut *effects;
    let (dust, _) = dust_of(field.spec().biome);
    for hit in struck.read() {
        let at = hit.at;
        let ground = field.height_at(at);
        let energy = energy_of(factions.faction(hit.team));
        if hit.on == Surface::Shield {
            effects.add(
                Particle::new(Speck::Dome, at, 0.30)
                    .sized(0.95, 1.15)
                    .painted(Vec3::new(0.25, 0.95, 0.75), 2.2),
            );
        }
        match hit.kind {
            WeaponKind::Bullet => match hit.on {
                Surface::Metal => effects.sparks(at, Vec3::Y * 0.5, 3, 5.0, GUN),
                Surface::Shield => {}
                Surface::Soldier => {
                    effects.puff(at, Vec3::Y * 0.6, vec2(0.05, 0.16), 0.35, dust, 0.5);
                }
                _ => {
                    let velocity = effects.dice.upwards();
                    effects.puff(at, velocity, vec2(0.08, 0.30), 0.55, dust, 0.65);
                    effects.chips(at, ground, 1, 2.6, 0.03, dust * 0.5);
                }
            },
            WeaponKind::Flak => {
                let place = at + effects.dice.jitter(0.6);
                effects.puff(
                    place,
                    Vec3::Y * 0.2,
                    vec2(0.18, 0.55),
                    1.1,
                    SMOKE * 0.4,
                    0.75,
                );
                effects.add(
                    Particle::new(Speck::Glow(1.0), place, 0.09)
                        .sized(0.4, 0.6)
                        .painted(GUN, 3.0),
                );
                effects.sparks(place, Vec3::ZERO, 3, 5.0, GUN);
            }
            WeaponKind::Shell | WeaponKind::Rocket | WeaponKind::Mortar | WeaponKind::Bomb => {
                let size = if hit.splash_radius > 0.0 {
                    0.65 + 0.8 * hit.splash_radius
                } else {
                    0.85
                };
                let is_low = at.y - ground < 1.2;
                effects.explosion(&field, at, size, is_low && hit.on == Surface::Ground);
                if hit.on != Surface::Ground && is_low {
                    effects.scorch(&field, at, size * 0.6, 0.35, SCORCH_SECONDS);
                    effects.chips(at, ground, 4, 4.5, 0.05, Vec3::splat(0.12));
                }
            }
            WeaponKind::Flame => {
                let own = effects.dice.unit();
                let place = at.with_y(ground + 0.3) + effects.dice.jitter(0.4).with_y(0.0);
                let lasts = effects.dice.within(0.4, 0.9);
                effects.add(
                    Particle::new(Speck::Flame(own), place, lasts)
                        .sized(0.35, 0.55)
                        .lifted(0.6)
                        .painted(Vec3::splat(0.12), 0.9)
                        .hot(2.4)
                        .fading(0.1, 0.5)
                        .over(ground),
                );
                if effects.dice.chance(0.2) {
                    effects.scorch(&field, place, 0.55, 0.4, SCORCH_SECONDS);
                }
            }
            WeaponKind::Beam | WeaponKind::Arc | WeaponKind::Bolt => {
                let bright = energy.lerp(Vec3::ONE, 0.35);
                effects.sparks(at, Vec3::Y * 0.5, 7, 6.0, bright);
                effects.add(
                    Particle::new(Speck::Glow(1.0), at, 0.22)
                        .sized(0.7, 0.9)
                        .painted(energy, 3.0),
                );
                effects.puff(at, Vec3::Y * 0.8, vec2(0.12, 0.42), 0.8, SMOKE * 0.6, 0.4);
                effects.flash(at, energy, 0.6, 0.2);
                if hit.on == Surface::Ground {
                    effects.scorch(&field, at, 0.4, 0.5, SCORCH_SECONDS);
                }
            }
            WeaponKind::Drill => {}
        }
    }
}
