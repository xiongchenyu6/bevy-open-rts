//! Decides which of all sounds are heard, how loud and from which side.

use super::*;

/// Sounds at one time. The most important ones may go a little beyond.
const MOST_VOICES: usize = 26;
const MOST_IMPORTANT_VOICES: usize = 34;
/// What is quieter than this is not worth a voice.
const FAINT: f32 = 0.02;
/// Seconds after which a sound is given up that never began, on a machine that has no loudspeaker.
const GIVE_UP_SECONDS: f32 = 12.0;
/// How far emitters stand from the listener. Closer than a metre, only the side matters.
const STAGE_M: f32 = 0.8;

struct Wish {
    sound: Sound,
    at: Option<Vec3>,
    gain: f32,
}

/// Something that goes on, as strong as all who do it together.
#[derive(Clone, Copy, Default)]
struct Bed {
    power: f32,
    side: f32,
}

/// Collects what wants to be heard in a frame.
#[derive(Resource, Default)]
pub(super) struct Mixer {
    wishes: Vec<Wish>,
    beds: HashMap<Sound, Bed>,
    shelf: HashMap<Sound, Vec<Handle<AudioSource>>>,
    last_take: HashMap<Sound, usize>,
    last_start: HashMap<Sound, f32>,
    dice: Dice,
}

impl Mixer {
    pub(super) fn play(&mut self, sound: Sound) {
        self.wishes.push(Wish {
            sound,
            at: None,
            gain: 1.0,
        });
    }

    pub(super) fn play_at(&mut self, sound: Sound, at: Vec3, gain: f32) {
        self.wishes.push(Wish {
            sound,
            at: Some(at),
            gain,
        });
    }

    /// Somebody at `at` hums along in this frame.
    pub(super) fn hum_at(&mut self, sound: Sound, at: Vec3, gain: f32, ear: &Ear) {
        if let Some((near, side)) = ear.hear(at, sound.def().carries) {
            let power = (gain * near).powi(2);
            let bed = self.beds.entry(sound).or_default();
            bed.power += power;
            bed.side += side * power;
        }
    }

    /// The same from everywhere.
    pub(super) fn hum(&mut self, sound: Sound, gain: f32) {
        self.beds.entry(sound).or_default().power += gain * gain;
    }

    pub(super) fn chance(&mut self, share: f32) -> bool {
        self.dice.chance(share)
    }

    /// The recordings of a sound. They are kept from the first use on.
    pub(super) fn takes(&mut self, sound: Sound, assets: &AssetServer) -> &[Handle<AudioSource>] {
        self.shelf.entry(sound).or_insert_with(|| {
            let def = sound.def();
            (0..def.takes)
                .map(|take| assets.load(def.path(take)))
                .collect()
        })
    }
}

/// Where the player listens from.
#[derive(Resource, Clone, Copy)]
pub(super) struct Ear {
    focus: Vec3,
    right: Vec3,
    /// Half of the width that is in view.
    reach: f32,
}

impl Default for Ear {
    fn default() -> Self {
        Self {
            focus: Vec3::ZERO,
            right: Vec3::X,
            reach: 20.0,
        }
    }
}

impl Ear {
    /// How loud something is that happens there, and from which side it comes, -1..1.
    pub(super) fn hear(&self, at: Vec3, carries: f32) -> Option<(f32, f32)> {
        let way = (at - self.focus).with_y(0.0);
        let beyond = (way.length() / self.reach - 0.8).max(0.0) / carries;
        // A wide view is quieter: everything is further away.
        let near = (16.0 / self.reach).clamp(0.55, 1.15);
        let gain = near / (1.0 + 2.2 * beyond).powi(3);
        let side = (way.dot(self.right) / self.reach).clamp(-1.0, 1.0);
        (gain > FAINT).then_some((gain, side))
    }
}

pub(super) fn listen_from_camera(
    camera: Res<RtsCamera>,
    cameras: Query<(&Camera, &Transform), With<MainCamera>>,
    mut ear: ResMut<Ear>,
) {
    let Ok((lens, transform)) = cameras.single() else {
        return;
    };
    let shape = lens
        .logical_viewport_size()
        .map_or(1.6, |size| size.x / size.y.max(1.0));
    let view = camera.view();
    ear.focus = view.focus;
    ear.right = transform.right().with_y(0.0).normalize_or(Vec3::X);
    ear.reach = (view.distance * (CAMERA_FOV * 0.5).tan() * shape).max(6.0);
}

/// The ears stand still; sounds come from around them.
pub(super) fn set_up_listener(mut commands: Commands) {
    commands.spawn((
        Name::new("Ears"),
        Transform::default(),
        SpatialListener::new(0.2),
    ));
}

fn stage_place(side: f32) -> Transform {
    let angle = side * 1.35;
    Transform::from_xyz(angle.sin() * STAGE_M, 0.0, -angle.cos() * STAGE_M)
}

/// A sound that is heard now.
#[derive(Component)]
pub(super) struct Playing {
    sound: Sound,
    age: f32,
}

pub(super) fn start_sounds(
    mut commands: Commands,
    time: Res<Time<Real>>,
    assets: Res<AssetServer>,
    preferences: Res<Preferences>,
    ear: Res<Ear>,
    mut mixer: ResMut<Mixer>,
    mut playing: Query<(Entity, &mut Playing)>,
    mut book: Option<ResMut<SoundBook>>,
) {
    let now = time.elapsed_secs();
    let mut voices = HashMap::<Sound, usize>::default();
    let mut total = 0;
    for (entity, mut playing) in &mut playing {
        playing.age += time.delta_secs();
        if playing.age > GIVE_UP_SECONDS {
            commands.entity(entity).try_despawn();
            continue;
        }
        *voices.entry(playing.sound).or_default() += 1;
        total += 1;
    }

    let mixer = &mut *mixer;
    let slider = preferences.master_volume * preferences.sfx_volume;
    let mut wishes = std::mem::take(&mut mixer.wishes)
        .into_iter()
        .filter_map(|wish| {
            let def = wish.sound.def();
            let (near, side) = match wish.at {
                Some(at) => ear.hear(at, def.carries)?,
                None => (1.0, 0.0),
            };
            let gain = wish.gain * near;
            (gain > FAINT).then_some((def, wish.sound, gain, side))
        })
        .collect::<Vec<_>>();
    wishes.sort_by(|a, b| (b.0.rank, b.2).partial_cmp(&(a.0.rank, a.2)).unwrap());
    for (def, sound, gain, side) in wishes {
        let room = if def.rank >= 2 {
            MOST_IMPORTANT_VOICES
        } else {
            MOST_VOICES
        };
        let same = voices.entry(sound).or_default();
        let is_too_soon = mixer
            .last_start
            .get(&sound)
            .is_some_and(|last| now - last < def.gap);
        if total >= room || *same >= def.most || is_too_soon {
            continue;
        }
        *same += 1;
        total += 1;
        mixer.last_start.insert(sound, now);
        let take = mixer
            .dice
            .other(def.takes, mixer.last_take.get(&sound).copied());
        mixer.last_take.insert(sound, take);
        let speed = 1.0 + mixer.dice.within(-def.spread, def.spread);
        let handle = mixer.takes(sound, &assets)[take].clone();
        let volume = def.gain * gain;
        if let Some(book) = &mut book {
            book.note(now, &def.path(take), volume, side, speed);
        }
        commands.spawn((
            AudioPlayer::new(handle),
            PlaybackSettings::DESPAWN
                .with_volume(Volume::Linear(volume * slider))
                .with_speed(speed)
                .with_spatial(true),
            stage_place(side),
            Playing { sound, age: 0.0 },
        ));
    }
}

/// The loop of something that goes on.
#[derive(Component)]
pub(super) struct Hum {
    sound: Sound,
    level: f32,
    side: f32,
}

/// Loops swell and fade with those who make them.
pub(super) fn tend_hums(
    mut commands: Commands,
    time: Res<Time<Real>>,
    assets: Res<AssetServer>,
    preferences: Res<Preferences>,
    mut mixer: ResMut<Mixer>,
    mut hums: Query<(
        Entity,
        &mut Hum,
        &mut Transform,
        Option<&mut SpatialAudioSink>,
    )>,
    mut book: Option<ResMut<SoundBook>>,
) {
    let slider = preferences.master_volume * preferences.sfx_volume;
    let step = 1.0 - (-5.0 * time.delta_secs()).exp();
    let mut beds = std::mem::take(&mut mixer.beds);
    for (entity, mut hum, mut place, sink) in &mut hums {
        let bed = beds.remove(&hum.sound).unwrap_or_default();
        // Ten engines are louder than one, but not ten times.
        let goal = bed.power.sqrt().min(1.0);
        hum.level += (goal - hum.level) * step;
        if goal > 0.0 {
            let side = bed.side / bed.power;
            hum.side += (side - hum.side) * step;
            *place = stage_place(hum.side);
        }
        if hum.level < FAINT * 0.5 && goal == 0.0 {
            commands.entity(entity).try_despawn();
            continue;
        }
        let volume = hum.sound.def().gain * hum.level;
        if let Some(mut sink) = sink {
            sink.set_volume(Volume::Linear(volume * slider));
        }
        if let Some(book) = &mut book {
            book.level(
                time.elapsed_secs(),
                &hum.sound.def().path(0),
                volume,
                hum.side,
            );
        }
    }
    for (sound, bed) in beds {
        if bed.power < FAINT * FAINT {
            continue;
        }
        let side = bed.side / bed.power;
        let handle = mixer.takes(sound, &assets)[0].clone();
        if let Some(book) = &mut book {
            book.begin(time.elapsed_secs(), &sound.def().path(0));
        }
        commands.spawn((
            AudioPlayer::new(handle),
            PlaybackSettings::LOOP
                .with_volume(Volume::SILENT)
                .with_spatial(true),
            stage_place(side),
            Hum {
                sound,
                level: 0.0,
                side,
            },
        ));
    }
}

/// What was heard and when, for films with sound. Only the capture tool keeps one.
#[derive(Resource, Default)]
pub(crate) struct SoundBook(pub(crate) String);

impl SoundBook {
    /// A sound that begins.
    pub(super) fn note(&mut self, at: f32, file: &str, gain: f32, side: f32, speed: f32) {
        self.0 += &format!("start {at:.4} {file} {gain:.4} {side:.3} {speed:.4}\n");
    }

    /// A loop or a piece of music that begins.
    pub(super) fn begin(&mut self, at: f32, file: &str) {
        self.0 += &format!("begin {at:.4} {file}\n");
    }

    /// How loud it is from now on.
    pub(super) fn level(&mut self, at: f32, file: &str, gain: f32, side: f32) {
        self.0 += &format!("level {at:.4} {file} {gain:.4} {side:.3}\n");
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn what_happens_far_away_is_quiet_and_comes_from_its_side() {
        let ear = Ear {
            focus: Vec3::X * 10.0,
            right: Vec3::X,
            reach: 16.0,
        };
        let (near, side) = ear.hear(Vec3::X * 14.0, 1.0).unwrap();
        let (edge, right) = ear.hear(Vec3::X * 30.0, 1.0).unwrap();
        assert!(near == 1.0 && edge < 0.4);
        assert!(side > 0.0 && right == 1.0);
        assert!(ear.hear(Vec3::X * 90.0, 1.0).is_none());
        assert!(ear.hear(Vec3::X * 90.0, 6.0).is_some());
    }

    fn started(wishes: &[(Sound, usize)]) -> Vec<Sound> {
        let mut app = App::new();
        app.add_plugins((MinimalPlugins, AssetPlugin::default()))
            .init_asset::<AudioSource>()
            .init_resource::<Mixer>()
            .init_resource::<Ear>()
            .init_resource::<Preferences>()
            .add_systems(Update, start_sounds);
        for (sound, count) in wishes {
            for _ in 0..*count {
                app.world_mut()
                    .resource_mut::<Mixer>()
                    .play_at(*sound, Vec3::ZERO, 1.0);
            }
        }
        app.update();
        let mut playing = app.world_mut().query::<&Playing>();
        playing
            .iter(app.world())
            .map(|playing| playing.sound)
            .collect()
    }

    #[test]
    fn a_volley_in_one_moment_is_one_sound() {
        assert_eq!(started(&[(Sound::Bullet, 30)]), [Sound::Bullet]);
    }

    #[test]
    fn great_explosions_come_first() {
        let heard = started(&[(Sound::Bullet, 1), (Sound::BlastHuge, 1), (Sound::Shell, 1)]);
        assert_eq!(heard[0], Sound::BlastHuge);
    }
}
