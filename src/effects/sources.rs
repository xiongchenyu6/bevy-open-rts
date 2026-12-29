//! What smokes, steams and stirs up dust all the time.

use super::*;

/// Smoke rises below this share of the health. Buildings burn below the other; vehicles only when
/// they are wrecks.
const SMOKES_BELOW: f32 = 0.62;
const BURNS_BELOW: f32 = 0.34;
/// Air that everything drifts with.
const WIND: Vec3 = Vec3::new(0.55, 0.0, 0.18);

type Shown<'a> = (
    &'a Actor,
    &'a Figure,
    &'a Transform,
    &'a InheritedVisibility,
);

/// Dust behind vehicles, exhausts, chimneys, welding, and the smoke of what is damaged.
pub(super) fn smoke_and_dust(
    time: Res<Time>,
    field: Res<TerrainField>,
    models: Res<Assets<Model>>,
    mut effects: ResMut<Effects>,
    mut sprites: ResMut<Sprites>,
    actors: Query<Shown>,
) {
    let dt = time.delta_secs();
    if dt <= 0.0 {
        return;
    }
    let effects = &mut *effects;
    let (dust, rises) = dust_of(field.spec().biome);
    for (actor, figure, transform, is_shown) in &actors {
        let Some(def) = actor.def.filter(|_| is_shown.get() && actor.is_seen()) else {
            continue;
        };
        let Some(model) = models.get(&figure.model) else {
            continue;
        };
        let marks = |kind: MarkKind| {
            model.marks(kind).map(|mark| {
                let (at, aim) = model.place(mark, &figure.pose);
                (transform.transform_point(at), transform.rotation * *aim)
            })
        };
        let speed = actor.speed();
        let is_dark = figure.charge < 0.0;
        let is_ground_vehicle = actor.rolls();

        if is_ground_vehicle && speed > 0.6 {
            let rate = speed * 2.4 * rises * (def.radius + 0.3);
            for _ in 0..effects.dice.times(rate, dt) {
                let side = if effects.dice.chance(0.5) { 1.0 } else { -1.0 };
                let local = Vec3::new(side * def.radius * 0.62, 0.10, def.radius * 0.9);
                let at = transform.transform_point(local) + effects.dice.jitter(0.15);
                let velocity = WIND * 0.5 + Vec3::Y * 0.30 + effects.dice.jitter(0.3);
                let size = vec2(0.14, 0.24 + 0.24 * def.radius) * effects.dice.within(0.7, 1.2);
                let lasts = effects.dice.within(0.8, 1.6);
                let thick = (0.06 + 0.03 * speed).min(0.16) * rises;
                effects.puff(at, velocity, size, lasts, dust, thick);
            }
        }

        if actor.flies() {
            for (at, aim) in marks(MarkKind::Exhaust) {
                let strength = 1.6 + speed * 0.5;
                let energy = energy_of(actor.faction);
                shots::glow(&mut sprites, at, 0.20 + 0.02 * speed, energy, strength);
                let (middle, side, along) =
                    sprites.between(at + aim * (0.35 + speed * 0.05), at, 0.075);
                let colour = energy.lerp(Vec3::ONE, 0.25).extend(strength * 1.6);
                sprites
                    .air
                    .push(Quad::new(Paint::Spark, middle, side, along, colour));
            }
        } else if is_ground_vehicle && !is_dark {
            let rate = if speed > 0.3 { 5.0 } else { 1.0 };
            for (at, aim) in marks(MarkKind::Exhaust) {
                for _ in 0..effects.dice.times(rate, dt) {
                    let velocity = aim * 0.9 + Vec3::Y * 0.5 + WIND * 0.4;
                    let lasts = effects.dice.within(0.5, 0.9);
                    effects.puff(
                        at,
                        velocity,
                        vec2(0.05, 0.20),
                        lasts,
                        Vec3::splat(0.16),
                        0.38,
                    );
                }
            }
        }

        if !is_dark && figure.built >= 1.0 {
            for (at, _) in marks(MarkKind::Chimney) {
                for _ in 0..effects.dice.times(2.4, dt) {
                    let velocity = Vec3::Y * effects.dice.within(0.8, 1.2) + WIND;
                    let size = vec2(0.16, 0.62) * effects.dice.within(0.8, 1.2);
                    let lasts = effects.dice.within(2.2, 3.4);
                    effects.puff(at, velocity, size, lasts, Vec3::splat(0.62), 0.42);
                }
            }
        }

        if actor.is_busy() && !is_dark {
            for (at, aim) in marks(MarkKind::Spark) {
                if effects.dice.chance(0.55) {
                    let bright = energy_of(actor.faction).lerp(Vec3::ONE, 0.45);
                    let strength = effects.dice.within(1.5, 6.0);
                    shots::glow(&mut sprites, at, 0.26, bright, strength);
                    effects.flash(at, bright, 0.12, 0.05);
                }
                for _ in 0..effects.dice.times(14.0, dt) {
                    let towards = -aim * 0.4 + Vec3::Y * 0.6;
                    effects.sparks(at, towards, 1, 2.6, Vec3::new(1.0, 0.78, 0.45));
                }
            }
        }

        let health = actor.health();
        if figure.built >= 1.0 && health < SMOKES_BELOW && def.armour != registry::Armour::Infantry
        {
            let ill = 1.0 - health / SMOKES_BELOW;
            let mut wounds = marks(MarkKind::Smoke).collect::<Vec<_>>();
            if wounds.is_empty() {
                wounds.push((
                    transform.translation + Vec3::Y * model.height * 0.7,
                    Vec3::Y,
                ));
            }
            let burns = health < BURNS_BELOW && def.armour == registry::Armour::Structure;
            let open = if burns { wounds.len() } else { 1 };
            let big = def.radius.sqrt();
            for (at, _) in wounds.into_iter().take(open) {
                for _ in 0..effects.dice.times(2.0 + 2.0 * ill, dt) {
                    let grey = Vec3::splat(0.34 - 0.24 * ill);
                    let velocity = Vec3::Y * effects.dice.within(0.8, 1.4) + WIND * 0.8;
                    let size = vec2(0.10, 0.28 + 0.24 * ill) * big;
                    let lasts = effects.dice.within(1.0, 1.8);
                    effects.puff(at, velocity, size, lasts, grey, 0.24 + 0.22 * ill);
                }
                if burns {
                    effects.flames(at, 0.24 * big, 6.0, dt);
                }
            }
        }
    }
}

impl Effects {
    /// A fire at a place, for as long as somebody asks for it.
    fn flames(&mut self, at: Vec3, size: f32, rate: f32, dt: f32) {
        for _ in 0..self.dice.times(rate, dt) {
            let own = self.dice.unit();
            let half = size * self.dice.within(0.8, 1.2);
            let place = at + self.dice.jitter(size * 0.9) + Vec3::Y * half * 0.6;
            let lasts = self.dice.within(0.55, 0.95);
            self.add(
                Particle::new(Speck::Tongue(own), place, lasts)
                    .sized(half * 0.8, half * 1.25)
                    .moving(Vec3::Y * 0.35 + WIND * 0.2, 0.0)
                    .hot(1.15)
                    .fading(0.2, 0.45),
            );
        }
        if self.dice.chance(0.15) {
            self.flash(at, blasts::FIRELIGHT, 0.22, 0.12);
        }
    }
}

/// Fire and smoke over what is left.
pub(super) fn burn_wrecks(
    time: Res<Time>,
    mut effects: ResMut<Effects>,
    wrecks: Query<(&Wreck, &Transform, &InheritedVisibility)>,
) {
    let dt = time.delta_secs();
    if dt <= 0.0 {
        return;
    }
    let effects = &mut *effects;
    for (wreck, transform, is_shown) in &wrecks {
        if !is_shown.get() {
            continue;
        }
        let at = transform.translation + Vec3::Y * wreck.height * 0.45;
        if wreck.is_flying() {
            for _ in 0..effects.dice.times(28.0, dt) {
                let lasts = effects.dice.within(0.9, 1.8);
                let place = at + effects.dice.jitter(0.12);
                effects.puff(place, WIND, vec2(0.14, 0.5), lasts, Vec3::splat(0.07), 0.7);
            }
            effects.flames(at, 0.28, 22.0, dt);
            continue;
        }
        let heat = wreck.heat();
        if heat <= 0.0 {
            continue;
        }
        let reach = wreck.size * 0.55;
        let size = wreck.size.sqrt();
        for _ in 0..effects.dice.times((1.5 + 3.0 * heat) * size, dt) {
            let place = at + effects.dice.around() * reach * effects.dice.unit();
            let velocity = Vec3::Y * effects.dice.within(0.9, 1.5) + WIND * 0.8;
            let grown = vec2(0.2, 0.55) * size;
            let lasts = effects.dice.within(1.5, 2.6);
            effects.puff(
                place,
                velocity,
                grown,
                lasts,
                Vec3::splat(0.075),
                0.18 + 0.30 * heat,
            );
        }
        // It burns at a few places, which go out one after the other.
        let seats = (wreck.size * 1.2).ceil().clamp(1.0, 4.0) as usize;
        let turn = at.x * 3.7 + at.z * 9.1;
        for seat in 0..seats {
            let left = heat - 0.2 - 0.15 * seat as f32;
            if left <= 0.0 {
                break;
            }
            let way = Vec2::from_angle(turn + seat as f32 * 2.4) * reach * 0.3 * seat as f32;
            let place = at + Vec3::new(way.x, 0.0, way.y);
            let strength = (left * 4.0).min(1.0);
            effects.flames(place, 0.32 * size * (0.4 + 0.6 * strength), 9.0, dt);
        }
    }
}

/// Where a vehicle has left its last print.
#[derive(Component, Default)]
pub(super) struct Trail {
    last: Vec3,
    way: f32,
}

/// Metres between two prints.
const PRINT_M: f32 = 0.42;

/// Prints of belts and tyres.
pub(super) fn leave_tracks(
    mut commands: Commands,
    field: Res<TerrainField>,
    models: Res<Assets<Model>>,
    mut effects: ResMut<Effects>,
    mut actors: Query<(
        Entity,
        &Actor,
        &Figure,
        &Transform,
        &InheritedVisibility,
        Option<&mut Trail>,
    )>,
) {
    let (colour, strength, lasts) = match field.spec().biome {
        Biome::Desert => (Vec3::new(0.16, 0.095, 0.05), 0.42, 20.0),
        Biome::Highland => (Vec3::new(0.055, 0.042, 0.026), 0.36, 16.0),
        Biome::Snow => (Vec3::new(0.22, 0.27, 0.36), 0.62, 34.0),
        Biome::Ash => (Vec3::new(0.022, 0.018, 0.017), 0.6, 26.0),
    };
    for (entity, actor, figure, transform, is_shown, trail) in &mut actors {
        if !actor.rolls() {
            continue;
        }
        let at = transform.translation;
        let Some(mut trail) = trail else {
            commands
                .entity(entity)
                .try_insert(Trail { last: at, way: 0.0 });
            continue;
        };
        let step = xz_distance(at, trail.last);
        if step < PRINT_M {
            continue;
        }
        let from = trail.last;
        trail.last = at;
        trail.way += step;
        if step > PRINT_M * 4.0 || !is_shown.get() || !actor.is_seen() {
            continue;
        }
        let Some(model) = models.get(&figure.model) else {
            continue;
        };
        let belt = model
            .pivot(PartKind::Track)
            .map(|pivot| (pivot.x.abs(), 0.27));
        let wheel = model
            .pivot(PartKind::Wheel)
            .or(model.pivot(PartKind::Steer));
        let Some((aside, width)) = belt.or(wheel.map(|pivot| (pivot.x.abs(), 0.13))) else {
            continue;
        };
        if aside < 0.05 {
            continue;
        }
        let half_width = aside * width;
        let way = (at - from).with_y(0.0).normalize_or(Vec3::NEG_Z);
        let right = way.cross(Vec3::Y);
        for side in [-1.0, 1.0] {
            let place = (at + from) * 0.5 + right * side * aside;
            let ground = place.with_y(field.height_at(place));
            let normal = field.normal_at(place);
            let along = (way - normal * way.dot(normal)).normalize_or(way);
            effects.mark(GroundMark {
                paint: Paint::Tread,
                measure: trail.way,
                at: ground,
                right: along.cross(normal) * half_width,
                ahead: along * step * 0.52,
                colour,
                strength,
                age: 0.0,
                lasts,
            });
        }
    }
}
