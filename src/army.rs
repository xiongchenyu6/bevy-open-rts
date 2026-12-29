//! What everything on the battlefield looks like: each thing of the simulation has a figure that
//! follows it and moves its parts the way it moves. When it falls, the figure becomes a wreck.

use std::f32::consts::{PI, TAU};

use bevy::math::{EulerRot, vec2};
use registry::{Armour, EntityDef, MoveDomain, WeaponKind};

use crate::*;

mod soldiers;
mod wrecks;
use soldiers::*;
pub(crate) use wrecks::Wreck;
use wrecks::*;

/// Light on the outline of what is selected, and of what the pointer is on.
const SELECTED_OUTLINE: f32 = 0.35;
const HOVERED_OUTLINE: f32 = 0.8;
/// Seconds after which a figure without a thing goes away, if nobody said that it fell.
const MISSING_SECONDS: f32 = 0.4;

/// Models by their names. Each is loaded once.
#[derive(Resource, Default)]
pub(crate) struct ModelShelf(HashMap<String, Handle<Model>>);

impl ModelShelf {
    pub(crate) fn get(&mut self, name: &str, assets: &AssetServer) -> Handle<Model> {
        if let Some(model) = self.0.get(name) {
            return model.clone();
        }
        let model = assets.load(format!("units/{name}.model"));
        self.0.insert(name.to_string(), model.clone());
        model
    }
}

/// Who plays whom: figures by the names of their things.
#[derive(Resource, Default)]
pub(crate) struct Cast(HashMap<StableId, Entity>);

impl Cast {
    pub(crate) fn figure(&self, thing: StableId) -> Option<Entity> {
        self.0.get(&thing).copied()
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Gait {
    /// On wheels, tracks or a cushion: lies on the ground.
    Rolls,
    /// Upright on legs.
    Walks,
    Flies,
    Stands,
}

/// What a worker does at a place.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Work {
    Digs,
    Builds,
    Repairs,
}

/// What happened to a figure in this frame, for those who listen.
#[derive(Clone, Copy, Debug, Default)]
pub(crate) struct Moment {
    /// It has put down a foot.
    pub(crate) stepped: bool,
    /// Its gate begins to open or has closed.
    pub(crate) gate_moved: bool,
    pub(crate) unloaded: bool,
}

/// The figure of a thing.
#[derive(Component)]
pub(crate) struct Actor {
    pub(crate) thing: Entity,
    pub(crate) def: Option<&'static EntityDef>,
    pub(crate) faction: Option<SkirmishFaction>,
    name: StableId,
    gait: Gait,
    /// Length of a walking cycle.
    stride: f32,
    yaw: f32,
    velocity: Vec2,
    up: Vec3,
    /// How the body leans on its springs (forwards, to the right), and how fast.
    lean: Vec2,
    swing: Vec2,
    /// Share of the health when it was last looked at.
    health: f32,
    /// The player sees it now and does not only remember it.
    is_seen: bool,
    /// It works at the moment.
    is_busy: bool,
    work: Option<Work>,
    moment: Moment,
    /// Share of its hold that is full.
    load: f32,
    /// Seconds for which its thing has been gone.
    missing: f32,
}

impl Actor {
    /// Metres per second over the ground.
    pub(crate) fn speed(&self) -> f32 {
        self.velocity.length()
    }

    pub(crate) fn health(&self) -> f32 {
        self.health
    }

    pub(crate) fn is_seen(&self) -> bool {
        self.is_seen
    }

    pub(crate) fn is_busy(&self) -> bool {
        self.is_busy
    }

    pub(crate) fn work(&self) -> Option<Work> {
        self.work
    }

    pub(crate) fn moment(&self) -> Moment {
        self.moment
    }

    pub(crate) fn rolls(&self) -> bool {
        self.gait == Gait::Rolls
    }

    pub(crate) fn flies(&self) -> bool {
        self.gait == Gait::Flies
    }
}

type NewcomerItem<'a> = (
    Entity,
    &'a StableId,
    &'a Transform,
    Option<&'a Unit>,
    Option<&'a Structure>,
    Option<&'a ResourceNode>,
    Has<SupplyCrate>,
    Option<&'a VisualFaction>,
);

/// Name of the model of a thing.
fn model_of(id: Id, faction: Option<SkirmishFaction>) -> Option<&'static str> {
    registry::appearance(id, faction).map(|appearance| appearance.model)
}

/// Gives everything that has no figure one.
fn cast_figures(
    mut commands: Commands,
    mut cast: ResMut<Cast>,
    mut shelf: ResMut<ModelShelf>,
    assets: Res<AssetServer>,
    things: Query<NewcomerItem>,
) {
    for (thing, name, transform, unit, structure, deposit, is_crate, faction) in &things {
        if cast.0.contains_key(name) {
            continue;
        }
        let id = unit
            .map(|unit| unit.id)
            .or(structure.map(|structure| structure.id));
        let def = id.and_then(registry::entity);
        let faction = faction.map(|faction| faction.0);
        let own = hash01(name.0 as i32, 3, 0x51);
        let variant = 1 + (own * 2.999) as usize;
        let model = match (id, deposit) {
            (Some(id), _) => match model_of(id, faction) {
                Some(model) => model.to_string(),
                None => continue,
            },
            (
                _,
                Some(ResourceNode {
                    kind: ResourceKind::Ore,
                    ..
                }),
            ) => format!("ne_ore_{variant}"),
            (_, Some(_)) => format!("ne_crystal_{variant}"),
            _ if is_crate => "ne_crate".to_string(),
            _ => continue,
        };
        let gait = match def {
            Some(def) if def.domain == MoveDomain::Air => Gait::Flies,
            Some(def) if def.speed <= 0.0 => Gait::Stands,
            Some(def) if def.armour == Armour::Infantry => Gait::Walks,
            Some(_) => Gait::Rolls,
            None => Gait::Stands,
        };
        let mut figure = Figure::new(shelf.get(&model, &assets), LinearRgba::WHITE);
        figure.seed = own;
        figure.pose.work = own * 40.0;
        figure.pose.gait = 0.25;
        figure.craft = match faction {
            Some(SkirmishFaction::Demon) => Craft::Cast,
            Some(SkirmishFaction::Chaos) => Craft::Grown,
            _ => Craft::Projected,
        };
        let yaw = if def.is_some() {
            yaw_of(transform.rotation)
        } else {
            own * TAU
        };
        let mut spawned = commands.spawn((
            figure,
            Actor {
                thing,
                def,
                faction,
                name: *name,
                gait,
                stride: 1.0,
                yaw,
                velocity: Vec2::ZERO,
                up: Vec3::Y,
                lean: Vec2::ZERO,
                swing: Vec2::ZERO,
                health: 1.0,
                is_seen: false,
                is_busy: false,
                work: None,
                moment: Moment::default(),
                load: 0.0,
                missing: 0.0,
            },
            Transform::from_translation(transform.translation)
                .with_rotation(Quat::from_rotation_y(yaw)),
            Visibility::Hidden,
            MatchScopedEntity,
        ));
        if gait == Gait::Walks {
            spawned.insert(Soldier::new(own));
        }
        cast.0.insert(*name, spawned.id());
    }
}

fn yaw_of(rotation: Quat) -> f32 {
    rotation.to_euler(EulerRot::YXZ).0
}

/// The same angle between -PI and PI.
fn wrapped(angle: f32) -> f32 {
    (angle + PI).rem_euclid(TAU) - PI
}

/// How far something moves towards its goal in this frame at this pace.
fn share(pace: f32, dt: f32) -> f32 {
    1.0 - (-pace * dt).exp()
}

type ThingItem<'a> = (
    (
        &'a Transform,
        &'a Team,
        &'a VisibilityState,
        Has<FogMemoryVisible>,
        Has<Selected>,
    ),
    Option<&'a Health>,
    Option<&'a Motion>,
    Option<(&'a Aim, &'a Weapon)>,
    Option<&'a AttackOrder>,
    Option<&'a UnderConstruction>,
    Option<&'a ResourceCargo>,
    Option<&'a HarvestOrder>,
    (Has<ConstructOrder>, Has<RepairOrder>, Has<MoveOrder>),
    Has<EmpDisabled>,
    Option<&'a ResourceNode>,
);

/// What surrounds the figures.
#[derive(SystemParam)]
struct Backdrop<'w> {
    time: Res<'w, Time>,
    field: Res<'w, TerrainField>,
    models: Res<'w, Assets<Model>>,
    colours: Res<'w, PlayerColorSlots>,
    economies: Res<'w, Economies>,
    fog: Res<'w, FogOfWar>,
    bounds: Res<'w, MapBounds>,
    hovered: Res<'w, Hovered>,
}

/// Lets every figure do what its thing does.
fn follow_things(
    back: Backdrop,
    things: Query<ThingItem, With<StableId>>,
    places: Query<&Transform, With<StableId>>,
    leaving: Query<&Transform, (With<StableId>, With<LeavingGate>)>,
    mut actors: Query<
        (
            &mut Actor,
            &mut Figure,
            &mut Transform,
            &mut Visibility,
            Option<&mut Soldier>,
        ),
        Without<StableId>,
    >,
) {
    let dt = back.time.delta_secs();
    let gates = leaving
        .iter()
        .map(|transform| transform.translation)
        .collect::<Vec<_>>();
    for (mut actor, mut figure, mut transform, mut visibility, soldier) in &mut actors {
        let actor = &mut *actor;
        let Ok(thing) = things.get(actor.thing) else {
            actor.missing += dt;
            continue;
        };
        let (
            (place, team, sight, is_remembered, is_selected),
            health,
            motion,
            gun,
            attack,
            site,
            cargo,
            harvest,
            (constructs, repairs, moves),
            is_stunned,
            deposit,
        ) = thing;
        actor.missing = 0.0;
        actor.moment = Moment::default();
        let is_known = deposit.is_some() && back.fog.is_explored(place.translation, *back.bounds);
        let shown = if sight.visible || is_remembered || is_known {
            Visibility::Inherited
        } else {
            Visibility::Hidden
        };
        visibility.set_if_neq(shown);
        actor.is_seen = sight.visible;
        // Of what it only remembers, a player sees the last state.
        if shown == Visibility::Hidden || (is_remembered && !sight.visible) {
            continue;
        }

        let [red, green, blue] = back.colours.color_rgb(*team);
        figure.team = Color::srgb(red, green, blue).into();
        figure.outline = if back.hovered.0 == Some(actor.thing) {
            HOVERED_OUTLINE
        } else if is_selected {
            SELECTED_OUTLINE
        } else {
            0.0
        };
        figure.built = site.map_or(1.0, |site| site.progress().max(0.02));
        figure.flash *= (-9.0 * dt).exp();
        if let Some(health) = health {
            let now = health.ratio();
            let lost = actor.health - now;
            if lost > 0.002 && site.is_none() {
                figure.flash = (figure.flash + 0.22 + lost * 2.5).min(0.9);
            }
            actor.health = now;
            figure.damage = if site.is_some() {
                0.0
            } else {
                ((0.75 - now) / 0.75).max(0.0)
            };
        }
        if let Some(deposit) = deposit {
            let left = deposit.amount as f32 / 6000.0;
            transform.scale = Vec3::splat(0.55 + 0.45 * left.clamp(0.0, 1.0));
            transform.translation = place.translation;
            continue;
        }
        let Some(def) = actor.def else {
            transform.translation = place.translation;
            continue;
        };

        // Pace and direction.
        let velocity = motion.map_or(Vec2::ZERO, |motion| motion.velocity);
        let yaw = yaw_of(place.rotation);
        let soft = if actor.gait == Gait::Walks {
            share(16.0, dt)
        } else {
            1.0
        };
        let turned = wrapped(yaw - actor.yaw) * soft;
        actor.yaw = wrapped(actor.yaw + turned);
        let turning = if dt > 0.0 {
            (turned / dt).clamp(-8.0, 8.0)
        } else {
            0.0
        };
        let ahead = vec2(-actor.yaw.sin(), -actor.yaw.cos());
        let speed = velocity.dot(ahead);
        let gain = if dt > 0.0 {
            (velocity - actor.velocity) / dt
        } else {
            Vec2::ZERO
        };
        actor.velocity = velocity;

        // Wheels, tracks and legs.
        let model = back.models.get(&figure.model);
        if let Some(model) = model
            && let Some(hip) = model.pivot(PartKind::Leg)
        {
            // A leg swings 22 degrees to both sides.
            actor.stride = hip.y * 1.5 * transform.scale.y;
        }
        let pose = &mut figure.pose;
        let half_track = def.radius * 0.75;
        pose.way += vec2(speed - turning * half_track, speed + turning * half_track) * dt;
        let steer = (turning * def.radius * 1.3).atan2(speed.abs().max(0.6)) * speed.signum();
        pose.steer += (steer.clamp(-0.55, 0.55) - pose.steer) * share(9.0, dt);
        let steps = velocity.length() + turning.abs() * 0.25;
        if let Some(mut soldier) = soldier
            && let Some(bones) = model.and_then(|model| model.bones.as_ref())
        {
            let aims = gun.is_some_and(|(aim, _)| aim.engaged);
            actor.moment.stepped = soldier.follow(bones, pose, velocity.length(), aims, dt);
        } else if steps > 0.05 {
            let half_steps = (pose.gait * 2.0).floor();
            pose.gait += steps * dt / actor.stride.max(0.2);
            let has_legs = model.is_some_and(|model| model.has(PartKind::Leg));
            actor.moment.stepped = has_legs && (pose.gait * 2.0).floor() > half_steps;
        } else {
            // It comes to a stand with straight legs.
            let rest = (pose.gait * 2.0 - 0.5).round() * 0.5 + 0.25;
            pose.gait += (rest - pose.gait) * share(6.0, dt);
        }

        // The gun.
        if let Some((aim, weapon)) = gun {
            if aim.turret {
                let wanted = yaw_of(rotation_towards(aim.direction));
                pose.turret = wrapped(wanted - actor.yaw);
            }
            let target = attack.and_then(|attack| places.get(attack.target).ok());
            let raised = match target {
                Some(target) if aim.engaged => {
                    elevation(weapon, place, target) - model.map_or(0.0, Model::tilt)
                }
                _ => 0.0,
            };
            pose.gun += (raised - pose.gun) * share(7.0, dt);
            let nearly = 1.0 - weapon.cooldown_left / weapon.cooldown.clamp(0.1, 0.7);
            let glows = aim.engaged && matches!(weapon.kind, WeaponKind::Beam | WeaponKind::Arc);
            figure.charge = if glows { nearly.clamp(0.0, 1.0) } else { 0.0 };
        }
        let pose = &mut figure.pose;
        pose.recoil *= (-5.5 * dt).exp();

        // Work, doors and load.
        let is_dark = is_stunned
            || (def.power_delta < 0 && back.economies.get(*team).low_power())
            || site.is_some();
        let digs = harvest.is_some_and(|order| order.state == HarvestState::Collecting);
        actor.work = match (constructs, repairs) {
            _ if is_dark => None,
            _ if digs => Some(Work::Digs),
            (true, _) if !moves => Some(Work::Builds),
            (_, true) if !moves => Some(Work::Repairs),
            _ => None,
        };
        let is_busy = match gun {
            _ if is_dark => false,
            _ if is_worker_def(def) => actor.work.is_some(),
            Some((aim, weapon)) if weapon.kind == WeaponKind::Drill => aim.engaged,
            _ => true,
        };
        actor.is_busy = is_busy;
        if is_busy {
            pose.work += dt;
        }
        if is_dark && site.is_none() {
            figure.charge = -0.4;
        }
        let pose = &mut figure.pose;
        let is_open = match cargo {
            Some(cargo) => (cargo.ore + cargo.crystal) as f32 / cargo.capacity.max(1) as f32,
            None if actor.gait == Gait::Stands => {
                let near = |gate: &Vec3| xz_distance(*gate, place.translation) < def.radius + 1.6;
                f32::from(u8::from(gates.iter().any(near)))
            }
            None => 0.0,
        };
        let was_open = pose.open > 0.1;
        pose.open += (is_open - pose.open) * share(4.5, dt);
        if cargo.is_some() {
            actor.moment.unloaded = actor.load > 0.2 && is_open == 0.0;
            actor.load = is_open;
        } else {
            actor.moment.gate_moved = was_open != (pose.open > 0.1);
        }

        // The body.
        let ground = actor.settle(&back.field, place.translation, def.radius, dt);
        let sideways = vec2(-ahead.y, ahead.x);
        actor.sway(
            vec2(gain.dot(ahead), gain.dot(sideways)),
            speed,
            turning,
            dt,
        );
        let lean = Quat::from_euler(EulerRot::XZY, -actor.lean.x, -actor.lean.y, 0.0);
        let hover = if actor.gait == Gait::Flies && !is_stunned {
            (pose.work * 1.9).sin() * 0.05
        } else {
            0.0
        };
        transform.translation = ground + Vec3::Y * hover;
        transform.rotation =
            Quat::from_rotation_arc(Vec3::Y, actor.up) * Quat::from_rotation_y(actor.yaw) * lean;
    }
}

fn is_worker_def(def: &EntityDef) -> bool {
    def.resource_capacity > 0
}

/// How far a gun has to be raised to hit its target.
fn elevation(weapon: &Weapon, from: &Transform, target: &Transform) -> f32 {
    let away = xz_distance(from.translation, target.translation).max(0.5);
    match weapon.kind {
        WeaponKind::Mortar => 0.5 + 0.35 * (1.0 - away / weapon.range).clamp(0.0, 1.0),
        _ => {
            let up = target.translation.y - from.translation.y;
            (up / away).atan().clamp(-0.12, 1.2)
        }
    }
}

impl Actor {
    /// Lays the body on the ground below its corners.
    fn settle(&mut self, field: &TerrainField, place: Vec3, radius: f32, dt: f32) -> Vec3 {
        if self.gait != Gait::Rolls {
            return place;
        }
        let half = radius * 0.7;
        let ahead = Quat::from_rotation_y(self.yaw) * Vec3::NEG_Z;
        let right = ahead.cross(Vec3::Y);
        let height = |offset: Vec3| field.height_at(place + offset * half);
        let (front, back) = (height(ahead), height(-ahead));
        let (left, other) = (height(-right), height(right));
        let along = ahead * 2.0 * half + Vec3::Y * (front - back);
        let across = right * 2.0 * half + Vec3::Y * (other - left);
        let up = across.cross(along).normalize_or(Vec3::Y);
        self.up = self.up.lerp(up, share(14.0, dt)).normalize_or(Vec3::Y);
        place.with_y((front + back + left + other) * 0.25)
    }

    /// Lets the body give way on its springs when it speeds up, brakes or turns.
    fn sway(&mut self, gain: Vec2, speed: f32, turning: f32, dt: f32) {
        let (goal, stiff, damp) = match self.gait {
            Gait::Rolls => {
                let goal = vec2(-gain.x * 0.012, turning * speed * 0.018);
                (
                    goal.clamp(Vec2::splat(-0.07), Vec2::splat(0.07)),
                    140.0,
                    11.0,
                )
            }
            Gait::Flies => {
                let goal = vec2(speed * 0.035, -turning * speed * 0.055);
                (goal.clamp(vec2(-0.2, -0.45), vec2(0.2, 0.45)), 16.0, 7.0)
            }
            _ => return,
        };
        // Short steps keep the spring stable when a frame takes long.
        let steps = (dt / 0.01).ceil().clamp(1.0, 12.0);
        let step = dt.min(0.12) / steps;
        for _ in 0..steps as usize {
            self.swing += ((goal - self.lean) * stiff - self.swing * damp) * step;
            self.lean += self.swing * step;
        }
    }
}

/// Guns jump back when they fire, and the body with them.
fn kick_guns(
    mut fired: MessageReader<Fired>,
    cast: Res<Cast>,
    mut actors: Query<(&mut Actor, &mut Figure)>,
) {
    for shot in fired.read() {
        let Some(figure) = cast.figure(shot.shooter) else {
            continue;
        };
        let Ok((mut actor, mut figure)) = actors.get_mut(figure) else {
            continue;
        };
        figure.pose.recoil = 1.0;
        let push = match shot.kind {
            WeaponKind::Shell => 0.75,
            WeaponKind::Mortar => 0.9,
            WeaponKind::Rocket => 0.35,
            WeaponKind::Bolt => 0.3,
            _ => 0.0,
        };
        if actor.gait == Gait::Rolls {
            let turret = figure.pose.turret;
            actor.swing += vec2(-turret.cos(), turret.sin()) * push;
        }
    }
}

/// Figures whose things are gone without having been destroyed: sold, picked up, gone inside.
fn dismiss_figures(
    mut commands: Commands,
    time: Res<Time>,
    mut cast: ResMut<Cast>,
    mut actors: Query<(Entity, &Actor, &mut Figure, &InheritedVisibility)>,
) {
    for (entity, actor, mut figure, is_shown) in &mut actors {
        if actor.missing < MISSING_SECONDS {
            continue;
        }
        cast.0.remove(&actor.name);
        // A building is taken apart.
        let is_building = actor.gait == Gait::Stands && actor.def.is_some();
        figure.built -= time.delta_secs() / 1.2;
        figure.outline = 0.0;
        if !is_building || !is_shown.get() || figure.built <= 0.0 {
            commands.entity(entity).try_despawn();
        }
    }
}

fn empty_cast(mut cast: ResMut<Cast>) {
    cast.0.clear();
}

pub(crate) struct ArmyPlugin;

impl Plugin for ArmyPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<ModelShelf>()
            .init_resource::<Cast>()
            .init_resource::<Hovered>()
            .add_systems(
                Update,
                (
                    cast_figures,
                    follow_things,
                    kick_guns,
                    wreck_figures,
                    dismiss_figures,
                    age_wrecks,
                    fall_down,
                    disprove_rumours,
                )
                    .chain()
                    .in_set(ViewPhase::Figures),
            )
            .add_systems(OnExit(AppScreen::InMatch), empty_cast);
    }
}
