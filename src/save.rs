//! Saved games: quicksave and quickload, and jumping back in a running match.
//!
//! A saved game is the settings of the match and its [`Battlefield`]. Loading starts a new match
//! with these settings and puts the battlefield in place. Every half minute of a match a copy is
//! kept in memory, so that a player can go back.

use crate::*;

/// Saves of another version are refused.
const SAVE_VERSION: u32 = 6;
const STORE: &str = "quicksave";

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub(crate) struct SaveGame {
    version: u32,
    pub(crate) settings: MatchSetupSettings,
    pub(crate) battlefield: Battlefield,
    mission: Option<(String, Vec<bool>)>,
    ai_waves: Vec<u32>,
    weather: WeatherState,
    /// What the player has seen of the map: lengths of runs, not seen first.
    explored: Vec<u32>,
    /// Foreign buildings that the player remembers.
    remembered: Vec<StableId>,
}

/// The save that the match which starts now continues.
#[derive(Resource, Default)]
pub(crate) struct PendingLoadedSave(pub(crate) Option<SaveGame>);

/// What a player wants to do with saved games.
#[derive(Message, Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum SaveRequest {
    Save,
    Load,
    /// To an earlier moment of this match.
    Back,
    Forward,
}

pub(crate) fn press_save_keys(
    keyboard: Res<ButtonInput<KeyCode>>,
    mut requests: MessageWriter<SaveRequest>,
) {
    let ctrl = keyboard.any_pressed([KeyCode::ControlLeft, KeyCode::ControlRight]);
    let keys = [
        (KeyCode::KeyS, true, SaveRequest::Save),
        (KeyCode::KeyL, true, SaveRequest::Load),
        (KeyCode::PageUp, false, SaveRequest::Back),
        (KeyCode::PageDown, false, SaveRequest::Forward),
    ];
    for (key, needs_ctrl, request) in keys {
        if keyboard.just_pressed(key) && ctrl == needs_ctrl {
            requests.write(request);
        }
    }
}

pub(crate) fn serve_save_requests(world: &mut World) {
    let requests = world
        .resource_mut::<Messages<SaveRequest>>()
        .drain()
        .collect::<Vec<_>>();
    if is_online_match(world.get_resource::<OnlineSession>()) {
        return;
    }
    for request in requests {
        let answer = match request {
            SaveRequest::Save => quicksave(world),
            SaveRequest::Load => read_quicksave().map(|save| {
                continue_from(world, save);
                t("正在读档", "Loading").to_string()
            }),
            SaveRequest::Back => jump_in_time(world, true),
            SaveRequest::Forward => jump_in_time(world, false),
        };
        let (tone, text) = match answer {
            Ok(done) => (Tone::Plain, done),
            Err(problem) => (Tone::Bad, problem),
        };
        world.resource_mut::<BattleLog>().say(tone, text, None);
    }
}

/// Writes down the running match. None when there is nothing to save.
pub(crate) fn collect_save_game(world: &mut World) -> Option<SaveGame> {
    if !world.resource::<MatchState>().is_running() {
        return None;
    }
    let mut remembered = world.query_filtered::<&StableId, With<FogMemoryVisible>>();
    let mut remembered = remembered.iter(world).copied().collect::<Vec<_>>();
    remembered.sort_unstable();
    let mission = world.resource::<ActiveMission>().def();
    let fired = &world.resource::<MissionTriggerState>().fired;
    Some(SaveGame {
        version: SAVE_VERSION,
        mission: mission.map(|mission| (mission.id.to_string(), fired.clone())),
        settings: world.resource::<MatchSetupSettings>().clone(),
        ai_waves: world.resource::<AiDirector>().waves(),
        weather: world.resource::<WeatherState>().clone(),
        explored: run_lengths(world.resource::<FogOfWar>().explored()),
        remembered,
        battlefield: take_battlefield(world),
    })
}

fn run_lengths(cells: &[bool]) -> Vec<u32> {
    let mut runs = Vec::new();
    let mut value = false;
    let mut length = 0;
    for cell in cells {
        if *cell != value {
            runs.push(length);
            (value, length) = (*cell, 0);
        }
        length += 1;
    }
    runs.push(length);
    runs
}

fn cells_from_runs(runs: &[u32]) -> Vec<bool> {
    let cells = runs.iter().enumerate().flat_map(|(i, length)| {
        std::iter::repeat_n(i % 2 == 1, (*length as usize).min(FOG_TEXELS * FOG_TEXELS))
    });
    cells.take(FOG_TEXELS * FOG_TEXELS).collect()
}

impl SaveGame {
    fn is_sound(&self) -> bool {
        let mission = self.mission.as_ref().is_none_or(|(id, fired)| {
            CAMPAIGN_MISSIONS
                .iter()
                .any(|mission| mission.id == id && mission.triggers.len() == fired.len())
        });
        mission
            && self.settings.is_sound()
            && self.battlefield.is_sound()
            && self.weather.is_valid()
    }
}

/// Starts the match again from a save.
pub(crate) fn continue_from(world: &mut World, save: SaveGame) {
    *world.resource_mut::<MatchSetupSettings>() = save.settings.clone();
    let mission = save.mission.as_ref().and_then(|(id, _)| {
        CAMPAIGN_MISSIONS
            .iter()
            .position(|mission| mission.id == id)
    });
    world.resource_mut::<ActiveMission>().0 = mission;
    world.resource_mut::<PendingLoadedSave>().0 = Some(save);
    world
        .resource_mut::<NextState<AppScreen>>()
        .set(AppScreen::RestartingMatch);
}

/// Puts a loaded match in place of the fresh one.
pub(crate) fn apply_loaded_save(world: &mut World) {
    let Some(save) = world.resource_mut::<PendingLoadedSave>().0.take() else {
        return;
    };
    put_battlefield(world, &save.battlefield, None);
    if let Some((_, fired)) = save.mission {
        world.resource_mut::<MissionTriggerState>().fired = fired;
    }
    world.resource_mut::<AiDirector>().recall(&save.ai_waves);
    *world.resource_mut::<WeatherState>() = save.weather;
    world
        .resource_mut::<FogOfWar>()
        .remember(cells_from_runs(&save.explored));
    let known = world
        .query::<(Entity, &StableId)>()
        .iter(world)
        .filter(|(_, id)| save.remembered.contains(id))
        .map(|(entity, _)| entity)
        .collect::<Vec<_>>();
    for entity in known {
        world.entity_mut(entity).insert(FogMemoryVisible);
    }
    world
        .resource_mut::<BattleLog>()
        .say(Tone::Plain, t("读档完成", "Game loaded"), None);
}

/// Seconds between the moments one can go back to.
const MOMENT_SECONDS: f32 = 30.0;
/// A moment this close to now is not worth going back to.
const MOMENT_SLACK_SECONDS: f32 = 1.5;

/// Moments of this match that a player can go back to.
#[derive(Resource, Default)]
pub(crate) struct ReplayTimeline {
    moments: Vec<SaveGame>,
    next: f32,
}

/// Whoever goes back in a match keeps its moments. Any other match has no past.
pub(crate) fn reset_replay_timeline(
    pending: Res<PendingLoadedSave>,
    mut timeline: ResMut<ReplayTimeline>,
) {
    match &pending.0 {
        Some(save) if timeline.moments.contains(save) => {
            timeline.next = save.battlefield.clock + MOMENT_SECONDS;
        }
        _ => *timeline = ReplayTimeline::default(),
    }
}

pub(crate) fn record_moments(world: &mut World) {
    let clock = world.resource::<MatchState>().clock;
    if clock < world.resource::<ReplayTimeline>().next {
        return;
    }
    let Some(save) = collect_save_game(world) else {
        return;
    };
    let mut timeline = world.resource_mut::<ReplayTimeline>();
    // Whoever goes back and plays on has another future.
    timeline
        .moments
        .retain(|moment| moment.battlefield.clock < clock - MOMENT_SLACK_SECONDS);
    timeline.moments.push(save);
    timeline.next = clock + MOMENT_SECONDS;
}

fn jump_in_time(world: &mut World, back: bool) -> Result<String, String> {
    let now = world.resource::<MatchState>().clock;
    let moments = &world.resource::<ReplayTimeline>().moments;
    let clocks = moments
        .iter()
        .map(|moment| moment.battlefield.clock)
        .collect::<Vec<_>>();
    let moment = nearest_moment(&clocks, now, back).map(|index| moments[index].clone());
    let moment = moment.ok_or_else(|| {
        if back {
            t("没有更早的时刻", "Nothing earlier to rewind to").to_string()
        } else {
            t("没有更晚的时刻", "Nothing later to skip to").to_string()
        }
    })?;
    let clock = moment.battlefield.clock as u32;
    continue_from(world, moment);
    let to = t("回到", "Rewound to");
    Ok(format!("{to} {}:{:02}", clock / 60, clock % 60))
}

fn nearest_moment(clocks: &[f32], now: f32, back: bool) -> Option<usize> {
    if back {
        clocks
            .iter()
            .rposition(|clock| *clock < now - MOMENT_SLACK_SECONDS)
    } else {
        clocks
            .iter()
            .position(|clock| *clock > now + MOMENT_SLACK_SECONDS)
    }
}

fn quicksave(world: &mut World) -> Result<String, String> {
    let save = collect_save_game(world)
        .ok_or_else(|| t("当前无法存档", "Can't save right now").to_string())?;
    quicksave_text(&save)
        .and_then(|text| storage::write(STORE, &text))
        .map(|()| t("已存档 (Ctrl+L 读档)", "Game saved (Ctrl+L to load)").to_string())
        .map_err(|problem| format!("{}: {problem}", t("存档失败", "Save failed")))
}

/// Whether there is a saved game that can be continued.
pub(crate) fn has_quicksave() -> bool {
    read_quicksave().is_ok()
}

fn quicksave_text(save: &SaveGame) -> Result<String, String> {
    ron::to_string(save).map_err(|error| error.to_string())
}

fn read_save(text: &str) -> Result<SaveGame, String> {
    #[derive(Deserialize)]
    struct Header {
        version: u32,
    }
    let damaged = || t("存档已损坏", "The saved game is damaged").to_string();
    let header: Header = ron::from_str(text).map_err(|_| damaged())?;
    if header.version != SAVE_VERSION {
        let message = t(
            "存档来自其他版本",
            "This save is from a different version of the game",
        );
        return Err(message.to_string());
    }
    let save: SaveGame = ron::from_str(text).map_err(|_| damaged())?;
    if save.is_sound() {
        Ok(save)
    } else {
        Err(damaged())
    }
}

fn read_quicksave() -> Result<SaveGame, String> {
    let text = storage::read(STORE)
        .map_err(|error| {
            format!(
                "{}: {error}",
                t("无法读取存档", "Couldn't read the saved game")
            )
        })?
        .ok_or_else(|| t("还没有存档", "No saved game yet").to_string())?;
    read_save(&text)
}

#[cfg(test)]
mod tests;
