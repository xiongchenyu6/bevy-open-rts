//! What the battlefield sounds like: shots, hits, engines, work, powers, wind and weather. Only
//! what the player can see is heard.

use super::*;
use SupportPowerKind as Power;
use registry::{EntityDef, WeaponKind};

/// Seconds that a stream of fire is heard after each of its shots.
const FLAME_SECONDS: f32 = 0.32;

/// Whether the player hears what happens at a place.
#[derive(SystemParam)]
struct Hearing<'w> {
    fog: Res<'w, FogOfWar>,
    bounds: Res<'w, MapBounds>,
    ear: Res<'w, Ear>,
}

impl Hearing<'_> {
    fn knows(&self, at: Vec3) -> bool {
        self.fog.is_seen(at, *self.bounds)
    }
}

fn hear_shots(
    time: Res<Time>,
    hearing: Hearing,
    cast: Res<Cast>,
    actors: Query<(&Actor, &Transform)>,
    mut fired: MessageReader<Fired>,
    mut flames: Local<Vec<(Vec3, f32)>>,
    mut mixer: ResMut<Mixer>,
) {
    for shot in fired.read() {
        let shooter = cast
            .figure(shot.shooter)
            .and_then(|figure| actors.get(figure).ok());
        let Some((actor, transform)) = shooter else {
            continue;
        };
        let at = transform.translation;
        if !hearing.knows(at) {
            continue;
        }
        let damage = actor
            .def
            .and_then(|def| def.weapon)
            .map_or(40.0, |weapon| weapon.damage);
        let sound = match shot.kind {
            WeaponKind::Bullet => Sound::Bullet,
            WeaponKind::Shell if damage >= 70.0 => Sound::Howitzer,
            WeaponKind::Shell => Sound::Shell,
            WeaponKind::Mortar => Sound::Mortar,
            WeaponKind::Rocket => Sound::Rocket,
            WeaponKind::Flak => Sound::Flak,
            WeaponKind::Beam if damage >= 160.0 => Sound::Rail,
            WeaponKind::Beam => Sound::Beam,
            WeaponKind::Arc => Sound::Arc,
            WeaponKind::Bolt => Sound::Bolt,
            WeaponKind::Bomb => Sound::Bomb,
            WeaponKind::Flame => {
                flames.push((at, FLAME_SECONDS));
                continue;
            }
            WeaponKind::Drill => continue,
        };
        mixer.play_at(sound, at, 1.0);
    }
    let dt = time.delta_secs();
    flames.retain_mut(|(at, left)| {
        *left -= dt;
        if dt > 0.0 {
            mixer.hum_at(Sound::Flame, *at, 0.8, &hearing.ear);
        }
        *left > 0.0
    });
}

fn hear_hits(
    hearing: Hearing,
    field: Res<TerrainField>,
    mut struck: MessageReader<Struck>,
    mut mixer: ResMut<Mixer>,
) {
    for hit in struck.read().filter(|hit| hearing.knows(hit.at)) {
        let sound = match (hit.kind, hit.on) {
            (WeaponKind::Bullet, Surface::Metal) => Sound::HitArmour,
            (WeaponKind::Bullet, Surface::Soldier) => continue,
            (WeaponKind::Bullet, Surface::Shield) => Sound::HitEnergy,
            (WeaponKind::Bullet, _) => Sound::HitGround,
            (WeaponKind::Flak | WeaponKind::Flame | WeaponKind::Drill, _) => continue,
            (WeaponKind::Beam | WeaponKind::Arc | WeaponKind::Bolt, _) => Sound::HitEnergy,
            _ if field.ground_at(hit.at) == Ground::Water => Sound::Splash,
            _ if hit.splash_radius > 1.6 => Sound::BlastMid,
            _ => Sound::BlastSmall,
        };
        mixer.play_at(sound, hit.at, 1.0);
    }
}

fn hear_falls(
    hearing: Hearing,
    mut bursts: MessageReader<Burst>,
    mut fallen: MessageReader<Fell>,
    mut mixer: ResMut<Mixer>,
) {
    for burst in bursts.read().filter(|burst| hearing.knows(burst.at)) {
        let mut play = |sound, gain| mixer.play_at(sound, burst.at, gain);
        match burst.kind {
            BurstKind::Hull if burst.size > 1.05 => play(Sound::BlastBig, 0.8),
            BurstKind::Hull => play(Sound::BlastMid, 1.0),
            BurstKind::Aircraft => play(Sound::BlastSmall, 1.2),
            BurstKind::Crash => play(Sound::Crash, 1.0),
            BurstKind::Building => {
                play(Sound::BlastBig, 1.0);
                play(Sound::Collapse, 1.0);
            }
        }
    }
    for fell in fallen.read().filter(|fell| hearing.knows(fell.place)) {
        let armour = registry::entity(fell.id).map(|def| def.armour);
        if armour == Some(registry::Armour::Infantry) {
            mixer.play_at(Sound::Down, fell.place, 1.0);
        }
    }
}

/// What drives a machine.
fn engine_of(def: &EntityDef, model: &Model, faction: Option<SkirmishFaction>) -> Option<Sound> {
    let is_chaos = faction == Some(SkirmishFaction::Chaos);
    match def.domain {
        registry::MoveDomain::Air if is_chaos => Some(Sound::Glider),
        registry::MoveDomain::Air if model.has(PartKind::Spin) => Some(Sound::Rotor),
        registry::MoveDomain::Air => Some(Sound::Jet),
        _ if model.has(PartKind::Leg) => None,
        _ if model.has(PartKind::Track) => Some(Sound::Tracks),
        _ if model.has(PartKind::Wheel) => Some(Sound::Wheels),
        _ => Some(Sound::Cushion),
    }
}

/// Engines, steps and work of everything in sight.
fn hear_machines(
    time: Res<Time>,
    hearing: Hearing,
    models: Res<Assets<Model>>,
    actors: Query<(&Actor, &Figure, &Transform)>,
    mut mixer: ResMut<Mixer>,
) {
    let dt = time.delta_secs();
    if dt <= 0.0 {
        return;
    }
    for (actor, figure, transform) in &actors {
        let Some(def) = actor.def.filter(|_| actor.is_seen()) else {
            continue;
        };
        let at = transform.translation;
        let ear = &*hearing.ear;
        if figure.built < 1.0 {
            continue;
        }
        let moment = actor.moment();
        if moment.gate_moved {
            mixer.play_at(Sound::Gate, at, 1.0);
        }
        if moment.unloaded {
            mixer.play_at(Sound::Unload, at, 1.0);
        }
        if moment.stepped {
            let is_soldier = def.armour == registry::Armour::Infantry;
            let sound = if is_soldier {
                Sound::Boots
            } else {
                Sound::Step
            };
            mixer.play_at(
                sound,
                at,
                if is_soldier {
                    1.0
                } else {
                    def.radius.clamp(0.5, 1.3)
                },
            );
        }
        match actor.work() {
            // A bite about every second.
            Some(Work::Digs) if mixer.chance(1.1 * dt) => mixer.play_at(Sound::Ore, at, 1.0),
            Some(Work::Builds) => mixer.hum_at(Sound::Build, at, 0.7, ear),
            Some(Work::Repairs) => mixer.hum_at(Sound::Repair, at, 0.7, ear),
            _ => {}
        }
        let drills = def
            .weapon
            .is_some_and(|weapon| weapon.kind == WeaponKind::Drill);
        if drills && actor.is_busy() {
            mixer.hum_at(Sound::Drill, at, 0.9, ear);
        }
        if def.speed <= 0.0 {
            continue;
        }
        let engine = models
            .get(&figure.model)
            .and_then(|m| engine_of(def, m, actor.faction));
        if let Some(engine) = engine {
            let pace = (actor.speed() / def.speed).clamp(0.0, 1.0);
            let idle = if actor.flies() { 0.30 } else { 0.06 };
            let gain = (idle + (0.5 - idle) * pace) * def.radius.clamp(0.4, 1.4);
            mixer.hum_at(engine, at, gain, ear);
        }
    }
}

/// Support powers, from the first sign to the last hit.
fn hear_powers(
    time: Res<Time>,
    visible_player: Res<VisiblePlayer>,
    relations: Res<TeamRelations>,
    ear: Res<Ear>,
    powers: Query<(&Transform, Ref<PowerInAction>)>,
    mut mixer: ResMut<Mixer>,
) {
    let dt = time.delta_secs();
    if dt <= 0.0 {
        return;
    }
    for (transform, power) in &powers {
        let at = transform.translation;
        let def = power.kind.definition();
        let is_friend = relations.are_allied(visible_player.team, power.team);
        let comes = |moment: f32| moment > power.age - dt && moment <= power.age;
        let is_new = power.is_added();
        let lands = comes(def.delay);
        if is_new && power.kind.is_superweapon() && !is_friend {
            mixer.play(Sound::Siren);
        }
        match power.kind {
            Power::OrbitalStrike if is_new => mixer.play_at(Sound::OrbitalCharge, at, 1.0),
            Power::OrbitalStrike if lands => mixer.play_at(Sound::OrbitalStrike, at, 1.0),
            Power::StrategicMissile if is_new => mixer.play_at(Sound::DoomLaunch, at, 0.7),
            Power::StrategicMissile if comes(def.delay - 3.0) => {
                mixer.play_at(Sound::DoomFall, at, 1.0);
            }
            Power::StrategicMissile if lands => mixer.play_at(Sound::BlastHuge, at, 1.0),
            Power::WeatherStorm if is_new => mixer.play_at(Sound::RiftOpen, at, 1.0),
            Power::WeatherStorm => mixer.hum_at(Sound::Rift, at, 0.9, &ear),
            Power::EmpPulse if lands => mixer.play_at(Sound::Emp, at, 1.0),
            Power::ShieldOverdrive if lands => mixer.play_at(Sound::ShieldUp, at, 1.0),
            Power::ChronoRelay if lands => mixer.play_at(Sound::Drums, at, 1.0),
            Power::NaniteRepairSwarm if is_new => mixer.play_at(Sound::Swarm, at, 1.0),
            Power::Paradrop if is_new => mixer.play_at(Sound::Transport, at, 1.0),
            Power::RadarSweep if is_new && is_friend => mixer.play_at(Sound::Sweep, at, 1.0),
            _ => {}
        }
        // Every bolt of the rift hits.
        let hits = (0..def.hits).filter(|hit| comes(power.hit_time(*hit)));
        for hit in hits.filter(|_| power.kind == Power::WeatherStorm) {
            mixer.play_at(Sound::BlastMid, power.hit_place(at, hit), 0.9);
        }
    }
}

/// Wind over the land, and the storms.
fn hear_the_land(
    weather: Res<WeatherState>,
    field: Res<TerrainField>,
    time: Res<Time>,
    mut mixer: ResMut<Mixer>,
) {
    let dt = time.delta_secs();
    if dt <= 0.0 {
        return;
    }
    let biome = field.spec().biome;
    let wind = match biome {
        Biome::Desert => Sound::Desert,
        Biome::Highland => Sound::Meadow,
        Biome::Snow => Sound::Snow,
        Biome::Ash => Sound::Ash,
    };
    let storm = weather.amount(WeatherKind::Storm);
    mixer.hum(wind, 1.0 - 0.7 * storm);
    if storm > 0.02 {
        mixer.hum(Sound::Storm, storm);
    }
    // Rain and ash bring lightning.
    let thunders = matches!(biome, Biome::Highland | Biome::Ash);
    if thunders && mixer.chance(0.07 * storm * dt) {
        mixer.play(Sound::Thunder);
    }
}

pub(super) struct WorldSounds;

impl Plugin for WorldSounds {
    fn build(&self, app: &mut App) {
        app.add_systems(
            Update,
            (
                hear_shots,
                hear_hits,
                hear_falls,
                hear_machines,
                hear_powers,
                hear_the_land,
            )
                .in_set(SoundPhase::Listen)
                .run_if(in_state(AppScreen::InMatch)),
        );
    }
}
