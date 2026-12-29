//! What is left when something falls: burning hulls, turrets that fly off, buildings that come
//! down. Wrecks are only a picture. Vehicles push hulls out of their way. After a while they sink
//! into the ground; of buildings flat rubble stays until the end of the match.

use super::*;

const GRAVITY: f32 = 11.0;
/// Seconds until the remains sink, and how long that takes.
const HULL_SECONDS: f32 = 13.0;
const RUIN_SECONDS: f32 = 26.0;
const BODY_SECONDS: f32 = 8.0;
const SINKING_SECONDS: f32 = 2.6;
/// A building comes down in this time.
const COLLAPSE_SECONDS: f32 = 1.3;
/// A burnt hull lies this much lower than it stood, so that shots pass above it.
const SAG_M: f32 = 0.22;
/// The heap of a building sinks by this much and stays.
const RUBBLE_DEPTH_M: f32 = 0.16;
/// Vehicles push hulls so fast, and keep so much room for their gun in front and at the sides.
const SHOVE_SPEED: f32 = 4.0;
const GUN_ROOM_M: f32 = 1.0;
const SIDE_ROOM_M: f32 = 0.15;

#[derive(Clone, Copy, PartialEq, Eq)]
enum Remains {
    Hull,
    Ruin,
    /// A soldier.
    Body,
}

#[derive(Component)]
pub(crate) struct Wreck {
    age: f32,
    /// When it begins to sink.
    lasts: f32,
    /// Radius of a disc of about its size.
    pub(crate) size: f32,
    pub(crate) height: f32,
    body: Footprint,
    remains: Remains,
    flight: Option<Flight>,
}

impl Wreck {
    pub(crate) fn is_flying(&self) -> bool {
        self.flight.is_some()
    }

    /// How much it still burns, 1 at the beginning.
    pub(crate) fn heat(&self) -> f32 {
        match self.remains {
            Remains::Body => 0.0,
            _ => 1.0 - self.age / (self.lasts * 0.7),
        }
    }
}

/// On its way through the air.
struct Flight {
    velocity: Vec3,
    /// Axis and radians per second.
    spin: Vec3,
    /// It explodes where it comes down.
    explodes: bool,
}

/// A building that has fallen while nobody was looking. The player learns it on the next visit.
#[derive(Component)]
pub(super) struct Rumour;

/// Turns the figures of the fallen into wrecks.
pub(super) fn wreck_figures(
    mut commands: Commands,
    mut fell: MessageReader<Fell>,
    mut bursts: MessageWriter<Burst>,
    mut cast: ResMut<Cast>,
    models: Res<Assets<Model>>,
    mut actors: Query<(
        &Actor,
        &mut Figure,
        &Transform,
        &InheritedVisibility,
        Option<&mut Soldier>,
    )>,
) {
    for fallen in fell.read() {
        let Some(entity) = cast.0.remove(&fallen.thing) else {
            continue;
        };
        let Ok((actor, mut figure, transform, is_shown, soldier)) = actors.get_mut(entity) else {
            continue;
        };
        if !is_shown.get() {
            commands.entity(entity).try_despawn();
            continue;
        }
        if !actor.is_seen {
            commands
                .entity(entity)
                .try_remove::<Actor>()
                .try_insert(Rumour);
            continue;
        }
        let model = models.get(&figure.model);
        let height = model.map_or(1.0, |model| model.height);
        let has_turret = model.is_some_and(|model| model.has(PartKind::Turret));
        figure.burnt = if soldier.is_some() { 0.0 } else { 1.0 };
        figure.flash = 0.5;
        figure.outline = 0.0;
        figure.charge = 0.0;
        figure.built = 1.0;
        let at = transform.translation;
        let own = |salt: i32| hash01(fallen.thing.0 as i32, salt, 0xb1);
        let around = Quat::from_rotation_y(own(1) * TAU) * Vec3::X;
        let burst = |kind| Burst {
            kind,
            at,
            size: fallen.size,
        };
        let mut wreck = Wreck {
            age: 0.0,
            lasts: HULL_SECONDS + own(2) * 3.0,
            size: fallen.size,
            height,
            body: actor
                .def
                .map_or(Footprint::disc(fallen.size), Footprint::of),
            remains: Remains::Hull,
            flight: None,
        };
        match actor.gait {
            Gait::Walks => {
                let bones = model.and_then(|model| model.bones.as_ref());
                let (Some(mut soldier), Some(bones)) = (soldier, bones) else {
                    commands.entity(entity).try_despawn();
                    continue;
                };
                let falls = [Stance::FallTurning, Stance::FallBackwards, Stance::Collapse];
                soldier.take(falls[(own(8) * 2.999) as usize], bones);
                wreck.remains = Remains::Body;
                wreck.lasts = BODY_SECONDS + own(2) * 3.0;
            }
            Gait::Rolls => {
                bursts.write(burst(BurstKind::Hull));
                if has_turret {
                    let mut turret = figure.clone();
                    turret.pieces = Pieces::Turret;
                    figure.pieces = Pieces::WithoutTurret;
                    let velocity = around * (0.8 + own(3) * 1.4) + Vec3::Y * (4.5 + own(4) * 2.5);
                    let spin = around.cross(Vec3::Y) * -(2.0 + own(5) * 4.0) + Vec3::Y * 2.0;
                    commands.spawn((
                        turret,
                        *transform,
                        Wreck {
                            flight: Some(Flight {
                                velocity,
                                spin,
                                explodes: false,
                            }),
                            lasts: wreck.lasts - 2.0,
                            body: Footprint::disc(fallen.size * 0.5),
                            ..wreck
                        },
                        MatchScopedEntity,
                    ));
                }
            }
            Gait::Flies => {
                bursts.write(burst(BurstKind::Aircraft));
                let velocity = actor.velocity.extend(0.0).xzy() * 0.8 + Vec3::Y * 0.8;
                let ahead = transform.rotation * Vec3::NEG_Z;
                let spin = ahead * (own(6) - 0.5) * 9.0 + Vec3::Y * (own(7) - 0.5) * 7.0;
                wreck.flight = Some(Flight {
                    velocity,
                    spin,
                    explodes: true,
                });
            }
            Gait::Stands => {
                bursts.write(burst(BurstKind::Building));
                wreck.remains = Remains::Ruin;
                wreck.lasts = RUIN_SECONDS;
            }
        }
        commands
            .entity(entity)
            .try_remove::<Actor>()
            .try_insert(wreck);
    }
}

/// Which way a vehicle pushes a hull: ahead and to the side.
fn shove(vehicle: &Plot, hull: &Plot) -> Option<Vec2> {
    let (room, way) = vehicle.parting(hull);
    let is_in_front = vehicle.ahead.dot(way) > 0.5;
    let wanted = if is_in_front { GUN_ROOM_M } else { SIDE_ROOM_M };
    if room >= wanted {
        return None;
    }
    let side = vehicle.ahead.perp();
    let offset = (hull.at - vehicle.at).xz();
    let aside = side * if side.dot(offset) < 0.0 { -0.8 } else { 0.8 };
    Some((way + if is_in_front { aside } else { Vec2::ZERO }) * (wanted - room))
}

/// Lets wrecks fly, burn out and sink.
pub(super) fn age_wrecks(
    mut commands: Commands,
    time: Res<Time>,
    field: Res<TerrainField>,
    grid: Res<NavGrid>,
    mut bursts: MessageWriter<Burst>,
    drivers: Query<(&Transform, &Footprint, &MovementDomain), With<Unit>>,
    mut wrecks: Query<(Entity, &mut Wreck, &mut Figure, &mut Transform), Without<Unit>>,
) {
    let dt = time.delta_secs();
    for (entity, mut wreck, mut figure, mut transform) in &mut wrecks {
        wreck.age += dt;
        figure.flash *= (-9.0 * dt).exp();
        if wreck.remains != Remains::Body {
            figure.burnt = 1.0 + (wreck.age / (wreck.lasts * 0.7)).min(1.0);
        }
        if wreck.remains == Remains::Ruin {
            let t = (wreck.age / COLLAPSE_SECONDS).min(1.0);
            figure.crumble = t * t;
        }
        if let Some(flight) = &mut wreck.flight {
            flight.velocity.y -= GRAVITY * dt;
            transform.translation += flight.velocity * dt;
            transform.rotation = Quat::from_scaled_axis(flight.spin * dt) * transform.rotation;
            let ground = field.height_at(transform.translation);
            if transform.translation.y <= ground && flight.velocity.y < 0.0 {
                transform.translation.y = ground;
                if flight.explodes {
                    let at = transform.translation;
                    let size = wreck.size;
                    bursts.write(Burst {
                        kind: BurstKind::Crash,
                        at,
                        size,
                    });
                    wreck.flight = None;
                } else if flight.velocity.y < -2.5 {
                    flight.velocity *= Vec3::new(0.5, -0.28, 0.5);
                    flight.spin *= 0.45;
                } else {
                    wreck.flight = None;
                }
                if wreck.flight.is_none() {
                    // It comes to lie on the ground, a little askew.
                    let yaw = yaw_of(transform.rotation);
                    let askew = Quat::from_euler(EulerRot::XYZ, 0.16, 0.0, -0.12);
                    transform.rotation = Quat::from_rotation_y(yaw) * askew;
                }
            }
            continue;
        }
        let mut drivers = drivers
            .iter()
            .filter(|(_, body, domain)| **domain == MovementDomain::Terrain && !body.is_person())
            .map(|(place, body, _)| body.plot(place))
            .filter(|driver| xz_distance(driver.at, transform.translation) < 6.0);
        let is_done = match wreck.remains {
            Remains::Hull => {
                let plot = wreck.body.plot(&transform);
                let push = drivers
                    .filter_map(|driver| shove(&driver, &plot))
                    .sum::<Vec2>();
                let step = push.clamp_length_max(SHOVE_SPEED * dt);
                let place = plot.at + Vec3::new(step.x, 0.0, step.y);
                let fits = grid.fits(place, wreck.body.half_width());
                if fits {
                    transform.translation = place;
                }
                !fits && step != Vec2::ZERO
            }
            Remains::Body => {
                drivers.any(|driver| driver.gap(transform.translation) < wreck.size * 0.6)
            }
            Remains::Ruin => false,
        };
        if is_done && wreck.age < wreck.lasts {
            wreck.lasts = wreck.age;
        }
        let sinking = ((wreck.age - wreck.lasts) / SINKING_SECONDS).max(0.0);
        let depth = match wreck.remains {
            Remains::Hull => (wreck.age * 2.0).min(1.0) * SAG_M + sinking * (wreck.height + 0.2),
            Remains::Body => sinking * 0.5,
            Remains::Ruin => sinking.min(1.0) * RUBBLE_DEPTH_M,
        };
        transform.translation.y = field.height_at(transform.translation) - depth;
        if sinking > 1.0 && wreck.remains != Remains::Ruin {
            commands.entity(entity).try_despawn();
        }
    }
}

/// Whoever comes back to the place of a fallen building sees that it is gone.
pub(super) fn disprove_rumours(
    mut commands: Commands,
    fog: Res<FogOfWar>,
    bounds: Res<MapBounds>,
    rumours: Query<(Entity, &Transform), With<Rumour>>,
) {
    for (entity, transform) in &rumours {
        if fog.is_seen(transform.translation, *bounds) {
            commands.entity(entity).try_despawn();
        }
    }
}
