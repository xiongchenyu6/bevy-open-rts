//! What support powers look like, from the first sign in the sky to the last hit.

use super::*;
use SupportPowerKind as Power;

/// Height from which things come down.
const SKY_M: f32 = 26.0;
/// Seconds that somebody hangs on a parachute.
const DROP_SECONDS: f32 = 2.4;

pub(super) fn show_powers(
    time: Res<Time>,
    field: Res<TerrainField>,
    visible: Res<VisiblePlayer>,
    relations: Res<TeamRelations>,
    mut effects: ResMut<Effects>,
    mut sprites: ResMut<Sprites>,
    powers: Query<(&Transform, &PowerInAction)>,
) {
    let dt = time.delta_secs();
    let effects = &mut *effects;
    let sprites = &mut *sprites;
    for (transform, power) in &powers {
        let target = transform
            .translation
            .with_y(field.height_at(transform.translation));
        let def = power.kind.definition();
        let is_friend = relations.are_allied(visible.team, power.team);
        // Everybody is warned of the great ones; friends see where they have aimed the others.
        if power.age < def.delay && (is_friend || power.kind.is_superweapon()) {
            let colour = if is_friend {
                Vec3::new(0.35, 0.85, 1.0)
            } else {
                Vec3::new(1.0, 0.16, 0.08)
            };
            let beat = 0.65 + 0.35 * (power.age * 9.0).sin();
            let (right, ahead) = on_ground(field.normal_at(target), 0.0, Vec2::splat(def.radius));
            sprites.ground.push(
                Quad::new(Paint::Disc, target, right, ahead, colour.extend(beat)).with_measure(1.0),
            );
        }
        // Hits of this frame, as the rules count them.
        let hits = (0..def.hits).filter(|hit| {
            let when = power.hit_time(*hit);
            when > power.age - dt && when <= power.age
        });
        for hit in hits {
            let place = power.hit_place(transform.translation, hit);
            let place = place.with_y(field.height_at(place));
            effects.strike(&field, power.kind, place, def.hit_radius);
        }
        match power.kind {
            Power::OrbitalStrike => ray_from_orbit(power, target, effects, sprites),
            Power::StrategicMissile => doom_rocket(power, target, effects, sprites),
            Power::WeatherStorm => rift(power, &field, transform.translation, effects, sprites),
            Power::NaniteRepairSwarm => swarm(power, target, effects, dt),
            Power::Paradrop => drop_troops(power, target, sprites),
            Power::RadarSweep if is_friend => {
                let left = 1.0 - power.age / power.end();
                let turn = power.age * 2.2;
                let (right, ahead) = on_ground(Vec3::Y, turn, Vec2::splat(def.radius));
                let colour = Vec3::new(0.25, 0.8, 1.0).extend(0.55 * left.sqrt());
                sprites
                    .ground
                    .push(Quad::new(Paint::Disc, target, right, ahead, colour).with_measure(0.35));
                if (power.age % 1.6) < dt {
                    effects.add(
                        Particle::new(Speck::GroundWave(0.06), target, 1.6)
                            .sized(0.4, def.radius)
                            .painted(Vec3::new(0.25, 0.8, 1.0), 0.8)
                            .over(target.y),
                    );
                }
            }
            _ => {}
        }
    }
}

impl Effects {
    fn strike(&mut self, field: &TerrainField, kind: Power, place: Vec3, radius: f32) {
        match kind {
            Power::OrbitalStrike => {
                let at = place + self.dice.around() * radius * 0.7 * self.dice.unit();
                self.explosion(field, at, 1.5, true);
                self.shake = (self.shake + 0.05).min(1.0);
            }
            Power::StrategicMissile => {
                self.scorch(field, place, radius * 1.1, 0.95, FOR_EVER);
                self.wave(place, place.y, radius * 2.4, Vec3::new(1.0, 0.75, 0.5), 0.9);
                self.fireball(place + Vec3::Y * 0.6, place.y, 6.5, 0.0);
                for i in 0..14 {
                    let far = self.dice.unit().sqrt() * radius * 0.85;
                    let at = place + self.dice.around() * far;
                    let size = self.dice.within(1.6, 3.2);
                    let delay = 0.05 + far / radius * 0.35 + i as f32 * 0.012;
                    self.fireball(at + Vec3::Y * 0.4, place.y, size, delay);
                }
                for i in 0..9 {
                    // The stem and the cap of the cloud.
                    let high = i as f32 * 0.75;
                    let lasts = self.dice.within(3.5, 5.0);
                    let size = vec2(0.9, 1.5 + 0.18 * high);
                    let velocity = Vec3::Y * (0.8 + 0.25 * high);
                    self.puff(
                        place + Vec3::Y * high,
                        velocity,
                        size,
                        lasts,
                        Vec3::splat(0.16),
                        0.8,
                    );
                }
                self.chips(place + Vec3::Y, place.y, 40, 11.0, 0.14, Vec3::splat(0.09));
                self.sparks(
                    place + Vec3::Y,
                    Vec3::Y,
                    50,
                    15.0,
                    Vec3::new(1.0, 0.6, 0.25),
                );
                self.flash(place + Vec3::Y * 2.0, blasts::FIRELIGHT, 7.0, 1.4);
                self.shake = 1.0;
            }
            Power::WeatherStorm => {
                let violet = Vec3::new(0.55, 0.38, 1.0);
                self.explosion(field, place, 1.25, true);
                self.wave(place, place.y, radius * 1.3, violet, 1.6);
                self.flash(place, violet, 2.4, 0.3);
                self.shake = (self.shake + 0.08).min(1.0);
            }
            Power::EmpPulse => {
                let blue = Vec3::new(0.35, 0.65, 1.0);
                self.wave(place, place.y, radius * 1.5, blue, 3.0);
                self.add(
                    Particle::new(Speck::Dome, place + Vec3::Y * 0.4, 0.55)
                        .sized(radius * 0.2, radius * 1.05)
                        .painted(blue, 3.0),
                );
                self.sparks(place + Vec3::Y * 0.6, Vec3::ZERO, 40, 12.0, blue);
                self.flash(place + Vec3::Y, blue, 4.0, 0.5);
            }
            Power::ChronoRelay => {
                for i in 0..3 {
                    self.add(
                        Particle::new(Speck::GroundWave(0.12), place, 0.8)
                            .sized(0.4, radius)
                            .painted(Vec3::new(1.0, 0.22, 0.05), 2.4)
                            .over(place.y)
                            .after(i as f32 * 0.22),
                    );
                }
                self.flash(place, Vec3::new(1.0, 0.3, 0.08), 1.6, 0.6);
            }
            Power::ShieldOverdrive => {
                let teal = Vec3::new(0.16, 1.0, 0.72);
                self.add(
                    Particle::new(Speck::Dome, place + Vec3::Y * 0.4, 0.9)
                        .sized(radius * 0.3, radius)
                        .painted(teal, 2.2),
                );
                self.wave(place, place.y, radius, teal, 1.8);
                self.flash(place, teal, 1.6, 0.6);
            }
            Power::RadarSweep | Power::Paradrop | Power::NaniteRepairSwarm => {}
        }
    }
}

/// A beam that burns its way through the area.
fn ray_from_orbit(
    power: &PowerInAction,
    target: Vec3,
    effects: &mut Effects,
    sprites: &mut Sprites,
) {
    let start = power.hit_time(0);
    let end = power.hit_time(power.kind.definition().hits - 1) + 0.3;
    let blue = Vec3::new(0.36, 0.72, 1.0);
    if power.age < start {
        // Thin rays come together over the target.
        let t = (power.age / start).clamp(0.0, 1.0);
        for i in 0..5 {
            let angle = i as f32 / 5.0 * TAU + power.age * 1.1;
            let far = 3.6 * (1.0 - t * t);
            let foot = target + Vec3::new(angle.cos(), 0.0, angle.sin()) * far;
            let (middle, side, along) =
                sprites.between(foot + Vec3::Y * SKY_M, foot, 0.05 + 0.05 * t);
            let sprite = Quad::new(Paint::Beam, middle, side, along, blue.extend(0.6 + 2.0 * t));
            sprites.air.push(sprite.with_measure(0.4));
            shots::glow(sprites, foot + Vec3::Y * 0.1, 0.3, blue, 1.0 + 2.0 * t);
        }
    } else if power.age < end {
        let t = (power.age - start) / (end - start);
        let wide = 0.75 * (1.0 - t * t) * (0.92 + 0.08 * (power.age * 60.0).sin());
        let (middle, side, along) =
            sprites.between(target + Vec3::Y * SKY_M, target, wide.max(0.05));
        let sprite = Quad::new(Paint::Beam, middle, side, along, blue.extend(9.0));
        sprites.air.push(sprite.with_measure(1.0));
        shots::glow(sprites, target + Vec3::Y * 0.4, 2.6, blue, 5.0);
        effects.flash(target + Vec3::Y, blue, 3.0, 0.05);
        effects.sparks(target, Vec3::Y, 4, 9.0, blue.lerp(Vec3::ONE, 0.4));
    }
}

/// One huge rocket that falls out of the sky.
fn doom_rocket(power: &PowerInAction, target: Vec3, effects: &mut Effects, sprites: &mut Sprites) {
    let left = power.hit_time(0) - power.age;
    if !(0.0..1.5).contains(&left) {
        return;
    }
    let from = target + Vec3::new(-7.0, SKY_M, 5.0);
    let t = 1.0 - left / 1.5;
    let at = from.lerp(target, t * t * 0.6 + t * 0.4);
    let way = (target - from).normalize();
    let (middle, side, along) = sprites.between(at - way * 1.5, at, 0.34);
    let steel = Vec3::new(0.32, 0.10, 0.07).extend(1.0);
    sprites
        .air
        .push(Quad::new(Paint::Dart, middle, side, along, steel));
    let tail = at - way * 1.5;
    shots::glow(sprites, tail, 1.3, blasts::FIRELIGHT, 5.0);
    for i in 0..3 {
        let place = tail - way * i as f32 * 0.5;
        let drift = effects.dice.jitter(0.5);
        let lasts = effects.dice.within(1.4, 2.4);
        effects.puff(
            place,
            drift,
            vec2(0.35, 0.95),
            lasts,
            Vec3::splat(0.4),
            0.75,
        );
    }
    effects.flash(tail, blasts::FIRELIGHT, 1.8, 0.06);
}

/// A tear in the sky from which lightning strikes.
fn rift(
    power: &PowerInAction,
    field: &TerrainField,
    target: Vec3,
    effects: &mut Effects,
    sprites: &mut Sprites,
) {
    let violet = Vec3::new(0.55, 0.38, 1.0);
    let def = power.kind.definition();
    let opened =
        (power.age / def.delay).clamp(0.0, 1.0) * ((power.end() - power.age) / 1.2).clamp(0.0, 1.0);
    let sky = target.with_y(field.height_at(target) + 9.0);
    if effects.dice.chance(0.8 * opened) {
        let far = effects.dice.around() * def.radius * 0.8 * effects.dice.unit();
        let lasts = effects.dice.within(1.2, 2.2);
        let swirl = Vec3::new(-far.z, 0.0, far.x) * 0.5;
        effects.puff(
            sky + far,
            swirl,
            vec2(0.8, 1.9) * opened,
            lasts,
            Vec3::new(0.13, 0.10, 0.22),
            0.5,
        );
    }
    if effects.dice.chance(0.25 * opened) {
        effects.flash(sky, violet, 1.6, 0.12);
    }
    for hit in 0..def.hits {
        let since = power.age - power.hit_time(hit);
        if (0.0..0.22).contains(&since) {
            let foot = power.hit_place(target, hit);
            let foot = foot.with_y(field.height_at(foot));
            let from = sky + (foot - target).with_y(0.0) * 0.4;
            let strength = 7.0 * (1.0 - since / 0.22);
            for (branch, wide) in [(0, 0.16), (1, 0.08), (2, 0.06)] {
                shots::bolt(
                    from,
                    foot,
                    wide,
                    violet,
                    strength,
                    branch + hit as i32 * 3,
                    effects,
                    sprites,
                );
            }
            shots::glow(sprites, foot + Vec3::Y * 0.3, 1.6, violet, strength * 0.6);
        }
    }
}

/// Small lights that circle over what they repair.
fn swarm(power: &PowerInAction, target: Vec3, effects: &mut Effects, dt: f32) {
    let radius = power.kind.definition().radius;
    let left = power.end() - power.age;
    if left < 0.8 {
        return;
    }
    for _ in 0..effects.dice.times(90.0, dt) {
        let place = target + effects.dice.around() * radius * effects.dice.unit().sqrt();
        let high = effects.dice.within(0.2, 1.8);
        let aside = Vec3::new(-(place.z - target.z), 0.0, place.x - target.x).normalize_or(Vec3::X);
        let lasts = effects.dice.within(0.4, 0.9);
        effects.add(
            Particle::new(Speck::Glow(1.0), place + Vec3::Y * high, lasts)
                .sized(0.07, 0.05)
                .moving(aside * 1.8 + Vec3::Y * 0.4, 0.3)
                .painted(Vec3::new(0.3, 0.95, 0.75), 4.5)
                .fading(0.2, 0.4),
        );
    }
}

/// Soldiers on parachutes come down where they will stand.
fn drop_troops(power: &PowerInAction, target: Vec3, sprites: &mut Sprites) {
    let left = power.hit_time(0) - power.age;
    if !(0.0..DROP_SECONDS).contains(&left) {
        return;
    }
    let count = power.kind.definition().units.len();
    for i in 0..count {
        let angle = i as f32 / count as f32 * TAU;
        let foot = target + Vec3::new(angle.cos(), 0.0, angle.sin()) * 1.3;
        let own = i as f32 * 0.13;
        let high = 3.6 * left + own * left;
        let sway = Vec3::new((power.age * 2.0 + own * 9.0).sin(), 0.0, 0.0) * 0.12 * left;
        let at = foot + Vec3::Y * high + sway;
        let (right, up) = sprites.facing(vec2(0.62, 0.42), sway.x);
        let cloth = Vec3::new(0.62, 0.60, 0.52).extend(1.0);
        sprites.air.push(Quad::new(
            Paint::Canopy,
            at + Vec3::Y * 1.5,
            right,
            up,
            cloth,
        ));
        let (right, up) = sprites.facing(vec2(0.13, 0.36), sway.x);
        let man = Vec3::new(0.10, 0.11, 0.10).extend(1.0);
        sprites
            .air
            .push(Quad::new(Paint::Dart, at + Vec3::Y * 0.45, right, up, man));
    }
}
