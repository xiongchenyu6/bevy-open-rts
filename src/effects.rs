//! Everything that flies, burns, smokes and flashes. The rules say what happened ([`Fired`],
//! [`Struck`], [`Fell`]); this only shows it.

use std::f32::consts::TAU;

use bevy::math::vec2;
use registry::WeaponKind;

use crate::*;

mod blasts;
mod particles;
mod powers;
mod shots;
mod sources;
pub(crate) use blasts::{Burst, BurstKind};
use particles::*;

/// Point lights that flashes share.
const LAMPS: usize = 10;
/// Marks on the ground at one time. The oldest give way, those that stay for the whole match last.
const MAX_MARKS: usize = 3400;
const FOR_EVER: f32 = f32::INFINITY;
/// Shots leave smaller ones that wear off.
const SCORCH_SECONDS: f32 = 50.0;
const MAX_PARTICLES: usize = 3800;

/// All effects at work.
#[derive(Resource, Default)]
pub(crate) struct Effects {
    particles: Vec<Particle>,
    marks: std::collections::VecDeque<GroundMark>,
    flashes: Vec<Flash>,
    rays: Vec<shots::Ray>,
    flying: Vec<shots::Flying>,
    dice: Dice,
    /// Seconds of the match that have been shown.
    clock: f32,
    /// How much the ground shakes, 0..1.
    shake: f32,
}

/// Something printed on the ground.
struct GroundMark {
    paint: Paint,
    measure: f32,
    at: Vec3,
    right: Vec3,
    ahead: Vec3,
    colour: Vec3,
    strength: f32,
    age: f32,
    lasts: f32,
}

/// A light that is gone in a moment.
#[derive(Clone, Copy)]
struct Flash {
    at: Vec3,
    colour: Vec3,
    /// Of the light in the scene, 1 for the shot of a tank.
    strength: f32,
    age: f32,
    lasts: f32,
}

impl Effects {
    fn add(&mut self, particle: Particle) {
        if self.particles.len() < MAX_PARTICLES {
            self.particles.push(particle);
        }
    }

    fn mark(&mut self, mark: GroundMark) {
        if self.marks.len() >= MAX_MARKS {
            let passing = self.marks.iter().position(|mark| mark.lasts < FOR_EVER);
            self.marks.remove(passing.unwrap_or(0));
        }
        self.marks.push_back(mark);
    }

    fn flash(&mut self, at: Vec3, colour: Vec3, strength: f32, lasts: f32) {
        self.flashes.push(Flash {
            at,
            colour,
            strength,
            age: 0.0,
            lasts,
        });
    }

    /// Burnt ground of this radius.
    fn scorch(&mut self, field: &TerrainField, at: Vec3, radius: f32, strength: f32, lasts: f32) {
        let ground = at.with_y(field.height_at(at));
        let yaw = self.dice.within(0.0, TAU);
        let (right, ahead) = on_ground(field.normal_at(at), yaw, Vec2::splat(radius));
        let measure = self.dice.unit();
        self.mark(GroundMark {
            paint: Paint::Scorch,
            measure,
            at: ground,
            right,
            ahead,
            colour: Vec3::new(0.034, 0.027, 0.021),
            strength,
            age: 0.0,
            lasts,
        });
    }

    pub(crate) fn shake(&self) -> f32 {
        self.shake
    }
}

/// Colour of the dust of a biome, and how easily it rises.
fn dust_of(biome: Biome) -> (Vec3, f32) {
    match biome {
        Biome::Desert => (Vec3::new(0.66, 0.46, 0.29), 1.0),
        Biome::Highland => (Vec3::new(0.34, 0.27, 0.18), 0.45),
        Biome::Snow => (Vec3::new(0.60, 0.66, 0.77), 0.55),
        Biome::Ash => (Vec3::new(0.19, 0.16, 0.15), 0.9),
    }
}

/// Colour of the energy a faction shoots with.
fn energy_of(faction: Option<SkirmishFaction>) -> Vec3 {
    match faction {
        Some(SkirmishFaction::Demon) => Vec3::new(1.0, 0.34, 0.07),
        Some(SkirmishFaction::Chaos) => Vec3::new(0.20, 1.0, 0.66),
        _ => Vec3::new(0.26, 0.66, 1.0),
    }
}

/// Moves everything on and drops what is over.
fn pass_time(time: Res<Time>, mut effects: ResMut<Effects>) {
    let dt = time.delta_secs();
    let effects = &mut *effects;
    effects.clock += dt;
    effects
        .particles
        .retain_mut(|particle| particle.advance(dt));
    effects.flashes.retain_mut(|flash| {
        flash.age += dt;
        flash.age < flash.lasts
    });
    effects.marks.retain_mut(|mark| {
        mark.age += dt;
        mark.age < mark.lasts
    });
    effects.shake *= (-5.0 * dt).exp();
}

/// Puts everything on the sheet.
fn draw_effects(effects: Res<Effects>, mut sprites: ResMut<Sprites>) {
    let sprites = &mut *sprites;
    for mark in &effects.marks {
        let left = 1.0 - mark.age / mark.lasts;
        let strength = mark.strength * (left * 3.0).min(1.0) * (mark.age * 12.0).min(1.0);
        let colour = mark.colour.extend(strength);
        sprites.ground.push(
            Quad::new(mark.paint, mark.at, mark.right, mark.ahead, colour)
                .with_measure(mark.measure),
        );
    }
    for particle in &effects.particles {
        if let Some(sprite) = particle.sprite(sprites) {
            sprites.air.push(sprite);
        }
    }
}

#[derive(Component)]
struct Lamp;

fn hang_up_lamps(mut commands: Commands) {
    for _ in 0..LAMPS {
        commands.spawn((
            Name::new("Flash"),
            Lamp,
            PointLight {
                intensity: 0.0,
                range: 9.0,
                shadow_maps_enabled: false,
                ..default()
            },
            Visibility::Hidden,
        ));
    }
}

/// The strongest flashes get a real light.
fn light_lamps(
    effects: Res<Effects>,
    fog: Res<FogOfWar>,
    bounds: Res<MapBounds>,
    mut lamps: Query<(&mut PointLight, &mut Transform, &mut Visibility), With<Lamp>>,
) {
    let mut flashes = effects
        .flashes
        .iter()
        .filter(|flash| fog.is_seen(flash.at, *bounds))
        .map(|flash| {
            (
                flash,
                flash.strength * (1.0 - flash.age / flash.lasts).powi(2),
            )
        })
        .collect::<Vec<_>>();
    flashes.sort_by(|a, b| b.1.total_cmp(&a.1));
    let mut flashes = flashes.into_iter();
    for (mut lamp, mut transform, mut visibility) in &mut lamps {
        let Some((flash, strength)) = flashes.next() else {
            visibility.set_if_neq(Visibility::Hidden);
            continue;
        };
        visibility.set_if_neq(Visibility::Inherited);
        transform.translation = flash.at + Vec3::Y * 1.1;
        lamp.color = LinearRgba::from_vec3(flash.colour).into();
        lamp.intensity = 1_000_000.0 * strength;
        lamp.range = 5.0 + 4.0 * strength.sqrt();
    }
}

fn forget_effects(mut effects: ResMut<Effects>) {
    *effects = Effects::default();
}

pub(crate) struct EffectsPlugin;

impl Plugin for EffectsPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<Effects>()
            .add_message::<Burst>()
            .add_systems(Startup, hang_up_lamps)
            .add_systems(
                Update,
                (
                    pass_time,
                    shots::launch,
                    shots::fly,
                    shots::land,
                    blasts::burst,
                    sources::smoke_and_dust,
                    sources::leave_tracks,
                    sources::burn_wrecks,
                    powers::show_powers,
                    draw_effects,
                    light_lamps,
                )
                    .chain()
                    .in_set(ViewPhase::Effects),
            )
            .add_systems(
                OnExit(AppScreen::InMatch),
                (forget_effects, light_lamps).chain(),
            );
    }
}
