//! Everything that is heard. The rules and the interface say with a [`Cue`] what they want to be
//! heard; shots, engines, work and weather are listened to where they are shown.

use bevy::audio::{AudioSource, SpatialAudioSink, SpatialListener, Volume};

use crate::*;

mod catalogue;
mod mixer;
mod music;
mod voices;
mod world;

pub(crate) use catalogue::{Line, Sound};
pub(crate) use mixer::SoundBook;
use mixer::*;

/// A wish of the rules or the interface to be heard.
#[derive(Message, Clone, Copy, Debug, PartialEq)]
pub(crate) enum Cue {
    Sound(Sound),
    /// Said by the announcer.
    Line(Line),
}

/// Steps of a sound: who wants to be heard, and who is.
#[derive(SystemSet, Clone, Copy, Debug, Eq, Hash, PartialEq)]
enum SoundPhase {
    Listen,
    Play,
}

fn take_cues(mut cues: MessageReader<Cue>, mut mixer: ResMut<Mixer>) {
    for cue in cues.read() {
        if let Cue::Sound(sound) = cue {
            mixer.play(*sound);
        }
    }
}

pub(crate) struct SoundPlugin;

impl Plugin for SoundPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<Mixer>()
            .init_resource::<Ear>()
            .configure_sets(
                Update,
                (SoundPhase::Listen, SoundPhase::Play)
                    .chain()
                    .after(ViewPhase::Marks)
                    .after(SimulationPhase::PostCombat),
            )
            .add_systems(Startup, set_up_listener)
            .add_systems(
                Update,
                (take_cues, listen_from_camera).in_set(SoundPhase::Listen),
            )
            .add_systems(
                Update,
                (start_sounds, tend_hums).chain().in_set(SoundPhase::Play),
            )
            .add_plugins((world::WorldSounds, voices::Voices, music::Music));
    }
}
