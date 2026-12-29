//! The announcer, and the answers of the units.

use super::*;

/// A line that has waited longer than this is no news any more.
const OLD_NEWS_SECONDS: f32 = 5.0;
const PAUSE_SECONDS: f32 = 0.35;
/// An answer may be cut off by the next one after this time.
const ANSWER_SECONDS: f32 = 0.7;
/// No voice at all lasts longer. For machines without a loudspeaker.
const LONGEST_SECONDS: f32 = 6.0;
const ANNOUNCER_GAIN: f32 = 0.95;
const ANSWER_GAIN: f32 = 0.8;

/// What a unit says.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
enum Answer {
    Select,
    Move,
    Attack,
    Build,
}

impl Answer {
    const ALL: [Self; 4] = [Self::Select, Self::Move, Self::Attack, Self::Build];

    fn file(self) -> (&'static str, usize) {
        match self {
            Self::Select => ("select", 3),
            Self::Move => ("move", 3),
            Self::Attack => ("attack", 2),
            Self::Build => ("build", 1),
        }
    }

    fn path(self, language: Language, faction: SkirmishFaction, take: usize) -> String {
        let folder = match faction {
            SkirmishFaction::Alliance => "alliance",
            SkirmishFaction::Demon => "demon",
            SkirmishFaction::Chaos => "chaos",
        };
        format!(
            "{}/units/{folder}/{}_{}.ogg",
            folder_of(language),
            self.file().0,
            take + 1
        )
    }
}

fn folder_of(language: Language) -> &'static str {
    match language {
        Language::En => "voice/english",
        Language::Zh => "voice/chinese",
    }
}

fn line_path(line: Line, language: Language) -> String {
    format!("{}/announcer/{}.ogg", folder_of(language), line.def().file)
}

/// What is still to be said.
#[derive(Resource, Default)]
struct Speeches {
    waiting: Vec<(Line, f32)>,
    /// When a line was said last.
    said: HashMap<Line, f32>,
    pause: f32,
    answer: Option<Answer>,
    last_answer: HashMap<Answer, usize>,
    dice: Dice,
    /// Lines that have been fetched before they are needed.
    shelf: Vec<Handle<AudioSource>>,
}

impl Speeches {
    fn wish(&mut self, line: Line, now: f32) {
        let was_said = self
            .said
            .get(&line)
            .is_some_and(|last| now - last < line.def().silence);
        if !was_said && !self.waiting.iter().any(|(waiting, _)| *waiting == line) {
            self.waiting.push((line, now));
        }
    }

    /// The most important line that is still news.
    fn next(&mut self, now: f32) -> Option<Line> {
        self.waiting
            .retain(|(line, since)| line.def().rank >= 5 || now - since < OLD_NEWS_SECONDS);
        let (index, _) = self.waiting.iter().enumerate().max_by(|(_, a), (_, b)| {
            let rank = |line: &(Line, f32)| (line.0.def().rank, -line.1);
            rank(a).partial_cmp(&rank(b)).unwrap()
        })?;
        let (line, _) = self.waiting.remove(index);
        self.said.insert(line, now);
        Some(line)
    }
}

/// The announcer speaks. The music steps back meanwhile.
#[derive(Component, Default)]
pub(super) struct Announcing(f32);

#[derive(Component, Default)]
struct Answering(f32);

fn announce(
    mut commands: Commands,
    time: Res<Time<Real>>,
    assets: Res<AssetServer>,
    preferences: Res<Preferences>,
    mut cues: MessageReader<Cue>,
    mut speeches: ResMut<Speeches>,
    mut speaking: Query<(Entity, &mut Announcing)>,
    mut book: Option<ResMut<SoundBook>>,
) {
    let now = time.elapsed_secs();
    for cue in cues.read() {
        if let Cue::Line(line) = cue {
            speeches.wish(*line, now);
        }
    }
    for (entity, mut speaking) in &mut speaking {
        speaking.0 += time.delta_secs();
        speeches.pause = PAUSE_SECONDS;
        if speaking.0 > LONGEST_SECONDS {
            commands.entity(entity).try_despawn();
        }
    }
    if !speaking.is_empty() {
        return;
    }
    speeches.pause -= time.delta_secs();
    if speeches.pause > 0.0 {
        return;
    }
    let Some(line) = speeches.next(now) else {
        return;
    };
    let path = line_path(line, preferences.language);
    if let Some(book) = &mut book {
        book.note(now, &path, ANNOUNCER_GAIN, 0.0, 1.0);
    }
    let volume = ANNOUNCER_GAIN * preferences.master_volume * preferences.voice_volume;
    commands.spawn((
        AudioPlayer::<AudioSource>(assets.load(path)),
        PlaybackSettings::DESPAWN.with_volume(Volume::Linear(volume)),
        Announcing::default(),
    ));
}

/// The first and the last word of a battle.
fn frame_the_battle(
    flow: Res<MatchFlow>,
    battle: Res<MatchState>,
    mission: Res<ActiveMission>,
    mut was_covered: Local<bool>,
    mut before: Local<Option<MatchPhase>>,
    mut speeches: ResMut<Speeches>,
    mut mixer: ResMut<Mixer>,
    time: Res<Time<Real>>,
) {
    let now = time.elapsed_secs();
    let is_covered = flow.is_behind_curtain();
    if std::mem::replace(&mut *was_covered, is_covered) && !is_covered {
        mixer.play(Sound::Start);
        let line = if mission.def().is_some() {
            Line::NewObjective
        } else {
            Line::BattleBegins
        };
        speeches.wish(line, now);
    }
    let outcome = battle.outcome();
    if before.replace(outcome) != Some(outcome) {
        match outcome {
            MatchPhase::HumanVictory => speeches.wish(Line::Victory, now),
            MatchPhase::HumanDefeat => speeches.wish(Line::Defeat, now),
            _ => {}
        }
    }
}

/// Units that are selected say that they listen; buildings give a sign.
fn greet_the_chosen(
    visible_player: Res<VisiblePlayer>,
    chosen: Query<(&Team, Option<&Unit>), Added<Selected>>,
    mut speeches: ResMut<Speeches>,
    mut mixer: ResMut<Mixer>,
) {
    let Some(player) = controlled_player_team(Some(&*visible_player)) else {
        return;
    };
    let mut own = chosen
        .iter()
        .filter(|(team, _)| **team == player)
        .peekable();
    if own.peek().is_none() {
        return;
    }
    mixer.play(Sound::Select);
    if own.any(|(_, unit)| unit.is_some()) {
        speeches.answer = Some(Answer::Select);
    }
}

/// Units say that they have understood.
fn confirm_orders(
    mut orders: MessageReader<OrderGiven>,
    chosen: Query<&Unit, With<Selected>>,
    mut speeches: ResMut<Speeches>,
    mut mixer: ResMut<Mixer>,
) {
    let Some(order) = orders.read().last() else {
        return;
    };
    if chosen.is_empty() {
        mixer.play(Sound::Rally);
        return;
    }
    let (sound, answer) = match order.mark {
        OrderMark::Attack => (Sound::Attack, Answer::Attack),
        OrderMark::Work if chosen.iter().any(is_worker) => (Sound::Order, Answer::Build),
        _ => (Sound::Order, Answer::Move),
    };
    mixer.play(sound);
    speeches.answer = Some(answer);
}

fn answer(
    mut commands: Commands,
    time: Res<Time<Real>>,
    assets: Res<AssetServer>,
    preferences: Res<Preferences>,
    visible_player: Res<VisiblePlayer>,
    factions: Res<PlayerFactions>,
    mut speeches: ResMut<Speeches>,
    mut speaking: Query<(Entity, &mut Answering)>,
    mut book: Option<ResMut<SoundBook>>,
) {
    let wish = speeches.answer.take();
    let mut is_free = true;
    for (entity, mut speaking) in &mut speaking {
        speaking.0 += time.delta_secs();
        let is_replaced = wish.is_some() && speaking.0 > ANSWER_SECONDS;
        if is_replaced || speaking.0 > LONGEST_SECONDS {
            commands.entity(entity).try_despawn();
        } else {
            is_free = false;
        }
    }
    let Some(wish) = wish.filter(|_| is_free) else {
        return;
    };
    let faction = factions
        .faction(visible_player.team)
        .unwrap_or(SkirmishFaction::Alliance);
    let last = speeches.last_answer.get(&wish).copied();
    let take = speeches.dice.other(wish.file().1, last);
    speeches.last_answer.insert(wish, take);
    let path = wish.path(preferences.language, faction, take);
    if let Some(book) = &mut book {
        book.note(time.elapsed_secs(), &path, ANSWER_GAIN, 0.0, 1.0);
    }
    let volume = ANSWER_GAIN * preferences.master_volume * preferences.voice_volume;
    commands.spawn((
        AudioPlayer::<AudioSource>(assets.load(path)),
        PlaybackSettings::DESPAWN.with_volume(Volume::Linear(volume)),
        Answering::default(),
    ));
}

/// Fetches what will be said in this battle, so that the first word does not come late.
fn learn_lines(
    assets: Res<AssetServer>,
    preferences: Res<Preferences>,
    visible_player: Res<VisiblePlayer>,
    factions: Res<PlayerFactions>,
    mut speeches: ResMut<Speeches>,
) {
    let language = preferences.language;
    let faction = factions
        .faction(visible_player.team)
        .unwrap_or(SkirmishFaction::Alliance);
    let lines = Line::ALL.iter().map(|line| line_path(*line, language));
    let answers = Answer::ALL.into_iter().flat_map(|answer| {
        (0..answer.file().1).map(move |take| answer.path(language, faction, take))
    });
    speeches.shelf = lines.chain(answers).map(|path| assets.load(path)).collect();
    speeches.waiting.clear();
    speeches.said.clear();
}

pub(super) struct Voices;

impl Plugin for Voices {
    fn build(&self, app: &mut App) {
        app.init_resource::<Speeches>()
            .add_systems(OnEnter(AppScreen::InMatch), learn_lines)
            .add_systems(
                Update,
                (frame_the_battle, greet_the_chosen, confirm_orders)
                    .in_set(SoundPhase::Listen)
                    .run_if(in_state(AppScreen::InMatch)),
            )
            .add_systems(Update, (announce, answer).in_set(SoundPhase::Play));
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::Path;

    #[test]
    fn every_line_exists_in_both_languages() {
        let folder = Path::new(env!("CARGO_MANIFEST_DIR")).join("assets");
        for language in [Language::En, Language::Zh] {
            for line in Line::ALL {
                let path = line_path(*line, language);
                assert!(folder.join(&path).exists(), "{path}");
            }
            for faction in SkirmishFaction::ALL {
                for answer in Answer::ALL {
                    for take in 0..answer.file().1 {
                        let path = answer.path(language, faction, take);
                        assert!(folder.join(&path).exists(), "{path}");
                    }
                }
            }
        }
    }

    #[test]
    fn the_most_important_line_comes_first_and_old_ones_are_dropped() {
        let mut speeches = Speeches::default();
        speeches.wish(Line::UnitReady, 0.0);
        speeches.wish(Line::BaseUnderAttack, 0.5);
        speeches.wish(Line::BaseUnderAttack, 0.6);
        assert_eq!(speeches.next(1.0), Some(Line::BaseUnderAttack));
        assert_eq!(speeches.next(9.0), None);
        speeches.wish(Line::BaseUnderAttack, 9.0);
        assert_eq!(speeches.next(9.0), None, "said a moment ago");
        speeches.wish(Line::BaseUnderAttack, 20.0);
        assert_eq!(speeches.next(20.0), Some(Line::BaseUnderAttack));
    }
}
