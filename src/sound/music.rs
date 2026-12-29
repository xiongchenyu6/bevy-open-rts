//! The music: one piece for the menus, quiet ones while a base grows, loud ones while it is
//! fought over.

use super::*;

const MUSIC_GAIN: f32 = 0.42;
/// Share that is left while the announcer speaks.
const WHILE_SPEAKING: f32 = 0.55;
const FADE_SECONDS: f32 = 2.5;
/// How much fighting starts the loud music, and how little ends it.
const HOT: f32 = 9.0;
const COLD: f32 = 1.5;
/// Seconds after which half of a fight is forgotten.
const HALF_LIFE_SECONDS: f32 = 7.0;
const LONGEST_PIECE_SECONDS: f32 = 400.0;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
enum Mood {
    #[default]
    Silence,
    Menu,
    Calm,
    Battle,
    Victory,
    Defeat,
}

impl Mood {
    fn pieces(self) -> &'static [&'static str] {
        match self {
            Self::Silence => &[],
            Self::Menu => &["menu"],
            Self::Calm => &["calm_1", "calm_2"],
            Self::Battle => &["battle_1", "battle_2"],
            Self::Victory => &["victory"],
            Self::Defeat => &["defeat"],
        }
    }

    /// An end is played once.
    fn goes_on(self) -> bool {
        !matches!(self, Self::Victory | Self::Defeat)
    }
}

fn path_of(mood: Mood, piece: usize) -> String {
    format!("music/{}.ogg", mood.pieces()[piece])
}

#[derive(Resource, Default)]
struct Band {
    mood: Mood,
    /// How much has been fought in the last seconds.
    heat: f32,
    last_piece: HashMap<Mood, usize>,
    /// The end of this battle has been played.
    is_done: bool,
    dice: Dice,
}

/// A piece that plays.
#[derive(Component)]
struct Deck {
    mood: Mood,
    level: f32,
    age: f32,
}

/// Fights that the player sees or is part of.
fn feel_the_fight(
    time: Res<Time>,
    fog: Res<FogOfWar>,
    bounds: Res<MapBounds>,
    mut struck: MessageReader<Struck>,
    mut band: ResMut<Band>,
) {
    band.heat *= 0.5_f32.powf(time.delta_secs() / HALF_LIFE_SECONDS);
    let seen = struck
        .read()
        .filter(|hit| fog.is_seen(hit.at, *bounds))
        .count();
    band.heat = (band.heat + seen as f32).min(60.0);
}

fn choose_mood(
    screen: Res<State<AppScreen>>,
    flow: Res<MatchFlow>,
    battle: Res<MatchState>,
    mut band: ResMut<Band>,
) {
    let mood = match (screen.get(), battle.outcome()) {
        (AppScreen::InMatch, _) if flow.is_behind_curtain() => band.mood,
        (AppScreen::InMatch, MatchPhase::HumanVictory) => Mood::Victory,
        (AppScreen::InMatch, MatchPhase::HumanDefeat) => Mood::Defeat,
        (AppScreen::InMatch, MatchPhase::MatchFinished) => Mood::Silence,
        (AppScreen::InMatch, _) if band.heat > HOT => Mood::Battle,
        (AppScreen::InMatch, _) if band.mood == Mood::Battle && band.heat > COLD => Mood::Battle,
        (AppScreen::InMatch, _) => Mood::Calm,
        (AppScreen::AssetLoading | AppScreen::RestartingMatch, _) => band.mood,
        _ => Mood::Menu,
    };
    if mood != band.mood {
        band.mood = mood;
        band.is_done = false;
    }
}

fn play_music(
    mut commands: Commands,
    time: Res<Time<Real>>,
    assets: Res<AssetServer>,
    preferences: Res<Preferences>,
    speaking: Query<(), With<voices::Announcing>>,
    mut band: ResMut<Band>,
    mut duck: Local<f32>,
    mut decks: Query<(Entity, &mut Deck, Option<&mut AudioSink>)>,
    mut book: Option<ResMut<SoundBook>>,
) {
    let dt = time.delta_secs();
    let goal = if speaking.is_empty() { 0.0 } else { 1.0 };
    *duck += (goal - *duck) * (1.0 - (-6.0 * dt).exp());
    let gain = MUSIC_GAIN * (1.0 - (1.0 - WHILE_SPEAKING) * *duck);
    let slider = preferences.master_volume * preferences.music_volume;
    let mut plays = false;
    for (entity, mut deck, sink) in &mut decks {
        let is_wanted = deck.mood == band.mood;
        let step = dt / FADE_SECONDS;
        deck.level = (deck.level + if is_wanted { step } else { -step }).clamp(0.0, 1.0);
        deck.age += dt;
        plays |= is_wanted;
        if (deck.level == 0.0 && !is_wanted) || deck.age > LONGEST_PIECE_SECONDS {
            commands.entity(entity).try_despawn();
            continue;
        }
        if let Some(mut sink) = sink {
            sink.set_volume(Volume::Linear(gain * deck.level * slider));
        }
        if let Some(book) = &mut book {
            let last = band.last_piece.get(&deck.mood).copied().unwrap_or(0);
            book.level(
                time.elapsed_secs(),
                &path_of(deck.mood, last),
                gain * deck.level,
                0.0,
            );
        }
    }
    let mood = band.mood;
    let count = mood.pieces().len();
    if plays || count == 0 || band.is_done {
        return;
    }
    let last = band.last_piece.get(&mood).copied();
    let piece = band.dice.other(count, last);
    band.last_piece.insert(mood, piece);
    band.is_done = !mood.goes_on();
    // An end does not wait.
    let level = if mood.goes_on() { 0.0 } else { 1.0 };
    let path = path_of(mood, piece);
    if let Some(book) = &mut book {
        book.begin(time.elapsed_secs(), &path);
    }
    commands.spawn((
        AudioPlayer::<AudioSource>(assets.load(path)),
        PlaybackSettings::DESPAWN.with_volume(Volume::Linear(gain * level * slider)),
        Deck {
            mood,
            level,
            age: 0.0,
        },
    ));
}

fn calm_down(mut band: ResMut<Band>) {
    band.heat = 0.0;
}

pub(super) struct Music;

impl Plugin for Music {
    fn build(&self, app: &mut App) {
        app.init_resource::<Band>()
            .add_systems(OnEnter(AppScreen::InMatch), calm_down)
            .add_systems(
                Update,
                feel_the_fight
                    .in_set(SoundPhase::Listen)
                    .run_if(in_state(AppScreen::InMatch)),
            )
            .add_systems(
                Update,
                (choose_mood, play_music).chain().in_set(SoundPhase::Play),
            );
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::Path;

    #[test]
    fn every_piece_exists() {
        let folder = Path::new(env!("CARGO_MANIFEST_DIR")).join("assets");
        for mood in [
            Mood::Menu,
            Mood::Calm,
            Mood::Battle,
            Mood::Victory,
            Mood::Defeat,
        ] {
            for piece in 0..mood.pieces().len() {
                let path = path_of(mood, piece);
                assert!(folder.join(&path).exists(), "{path}");
            }
        }
    }
}
