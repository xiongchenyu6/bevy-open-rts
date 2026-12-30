//! Saved games: by hand, by themselves, and jumping back in a running match.
//!
//! A saved game is the settings of the match and its [`Battlefield`], with what the player and the
//! computer players have in mind. Loading starts a new match with these settings and puts the
//! battlefield in place. Every half minute a copy is kept in memory, so that a player can go back,
//! and written down, so that whoever leaves the game finds the battle again.

use std::collections::HashMap;

use crate::*;

#[cfg(target_arch = "wasm32")]
pub(crate) mod on_page;

/// Saves of another version are refused.
const SAVE_VERSION: u32 = 7;
/// What the player saves, and what the game writes down by itself.
const BY_HAND: &str = "quicksave";
const BY_ITSELF: &str = "autosave";
/// A battle that has only begun does not take the place of the one before.
pub(crate) const WORTH_KEEPING_SECONDS: f32 = 10.0;

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub(crate) struct SaveGame {
    version: u32,
    pub(crate) settings: MatchSetupSettings,
    pub(crate) battlefield: Battlefield,
    mission: Option<(String, Vec<bool>)>,
    minds: AiMemories,
    weather: WeatherState,
    /// What the player has seen of the map: lengths of runs, not seen first.
    explored: Vec<u32>,
    /// Foreign buildings that the player remembers.
    remembered: Vec<StableId>,
    view: CameraView,
    bookmarks: [Option<CameraView>; 4],
    groups: [Vec<StableId>; 9],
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
    let is_online = is_online_match(world.get_resource::<OnlineSession>());
    for request in requests {
        let answer = match request {
            _ if is_online => Err(t(
                "联机对战不能存档或读档",
                "Online battles cannot be saved or loaded",
            )
            .to_string()),
            SaveRequest::Save => save_by_hand(world),
            SaveRequest::Load => read_save_by_hand(world.resource::<Storage>()).map(|save| {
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
    let state = world.resource::<MatchState>();
    if !state.is_running() || state.ending.is_some() {
        return None;
    }
    let mut remembered = world.query_filtered::<&StableId, With<FogMemoryVisible>>();
    let mut remembered = remembered.iter(world).copied().collect::<Vec<_>>();
    remembered.sort_unstable();
    let names = world
        .query::<(Entity, &StableId)>()
        .iter(world)
        .map(|(entity, id)| (entity, *id))
        .collect::<HashMap<_, _>>();
    let name = |entity: Entity| names.get(&entity).copied();
    let groups = &world.resource::<UnitGroups>().slots;
    let mission = world.resource::<ActiveMission>().def();
    let fired = &world.resource::<MissionTriggerState>().fired;
    Some(SaveGame {
        version: SAVE_VERSION,
        mission: mission.map(|mission| (mission.id.to_string(), fired.clone())),
        settings: world.resource::<MatchSetupSettings>().clone(),
        minds: world.resource::<AiDirector>().memories(name),
        weather: world.resource::<WeatherState>().clone(),
        explored: run_lengths(world.resource::<FogOfWar>().explored()),
        remembered,
        view: world.resource::<RtsCamera>().goal,
        bookmarks: world.resource::<CameraBookmarks>().slots,
        groups: groups
            .each_ref()
            .map(|group| group.iter().filter_map(|unit| name(*unit)).collect()),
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
    fn mission_index(&self) -> Option<usize> {
        let (id, _) = self.mission.as_ref()?;
        CAMPAIGN_MISSIONS.iter().position(|def| def.id == id)
    }

    /// The mission, or the map of a skirmish.
    pub(crate) fn name(&self) -> &'static str {
        let mission = self.mission_index().and_then(mission_by_index);
        let map = SelectedSkirmishMap {
            id: self.settings.map_id,
        };
        mission.map_or(localized_map_name(map.definition()), MissionDef::name)
    }

    fn is_sound(&self) -> bool {
        let mission = self.mission.as_ref().is_none_or(|(id, fired)| {
            CAMPAIGN_MISSIONS
                .iter()
                .any(|mission| mission.id == id && mission.triggers.len() == fired.len())
        });
        let mut views = self.bookmarks.iter().flatten().chain([&self.view]);
        mission
            && self.settings.is_sound()
            && self.battlefield.is_sound()
            && self.minds.is_sound()
            && self.weather.is_valid()
            && views.all(CameraView::is_finite)
    }
}

/// Starts the match again from a save.
pub(crate) fn continue_from(world: &mut World, save: SaveGame) {
    *world.resource_mut::<MatchSetupSettings>() = save.settings.clone();
    world.resource_mut::<ActiveMission>().0 = save.mission_index();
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
    let things = world
        .query::<(Entity, &StableId)>()
        .iter(world)
        .map(|(entity, id)| (*id, entity))
        .collect::<HashMap<_, _>>();
    let find = |id: StableId| things.get(&id).copied();
    let director = AiDirector::recalled(&save.minds, world, find);
    world.insert_resource(director);
    if let Some((_, fired)) = save.mission {
        world.resource_mut::<MissionTriggerState>().fired = fired;
    }
    *world.resource_mut::<WeatherState>() = save.weather;
    world
        .resource_mut::<FogOfWar>()
        .remember(cells_from_runs(&save.explored));
    for building in save.remembered.into_iter().filter_map(find) {
        world.entity_mut(building).insert(FogMemoryVisible);
    }
    let bounds = *world.resource::<MapBounds>();
    world
        .resource_mut::<RtsCamera>()
        .jump_to(save.view.clamped(bounds));
    world.resource_mut::<CameraBookmarks>().slots = save.bookmarks;
    world.resource_mut::<UnitGroups>().slots = save
        .groups
        .map(|group| group.into_iter().filter_map(find).collect());
    // Whoever has to begin the battle sees that it is there.
    if !world.resource::<TacticalPause>().is_on() {
        let text = t("读档完成", "Game loaded");
        world
            .resource_mut::<BattleLog>()
            .say(Tone::Plain, text, None);
    }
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
    if clock < world.resource::<ReplayTimeline>().next
        || is_online_match(world.get_resource::<OnlineSession>())
    {
        return;
    }
    let Some(save) = collect_save_game(world) else {
        return;
    };
    keep(&mut world.resource_mut::<Storage>(), &save);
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

/// The game writes down a battle that may be left at any moment.
fn keep(storage: &mut Storage, save: &SaveGame) {
    if save.battlefield.clock < WORTH_KEEPING_SECONDS {
        return;
    }
    if let Err(problem) = text_of(save).and_then(|text| storage.write(BY_ITSELF, &text)) {
        warn!("The battle cannot be written down: {problem}");
    }
}

/// Whoever leaves a battle before its end finds it again.
pub(crate) fn keep_left_battle(world: &mut World) {
    let is_another_coming = world.resource::<PendingLoadedSave>().0.is_some();
    if is_another_coming || is_online_match(world.get_resource::<OnlineSession>()) {
        return;
    }
    if let Some(save) = collect_save_game(world) {
        keep(&mut world.resource_mut::<Storage>(), &save);
    }
}

/// Nobody goes on with a battle that is decided.
pub(crate) fn forget_decided_battle(
    state: Res<MatchState>,
    session: Option<Res<OnlineSession>>,
    mut storage: ResMut<Storage>,
    mut was_decided: Local<bool>,
) {
    let is_decided = state.ending.is_some() || !state.is_running();
    if std::mem::replace(&mut *was_decided, is_decided) == is_decided
        || !is_decided
        || is_online_match(session.as_deref())
    {
        return;
    }
    #[cfg(target_arch = "wasm32")]
    on_page::forget();
    if let Err(problem) = storage.remove(BY_ITSELF) {
        warn!("The decided battle is still written down: {problem}");
    }
}

/// The battle to go on with: the one that the game wrote down last, or else what the player saved.
/// What cannot be used is thrown away, and the error tells the player so.
pub(crate) fn unfinished_battle(storage: &mut Storage) -> Result<Option<SaveGame>, String> {
    let mut problem = None;
    for store in [BY_ITSELF, BY_HAND] {
        // Without a storage nothing was saved either.
        let Ok(Some(text)) = storage.read(store) else {
            continue;
        };
        match read_save(&text) {
            Ok(save) => return Ok(Some(save)),
            Err(reason) => {
                storage.remove(store)?;
                problem = Some(reason);
            }
        }
    }
    problem.map_or(Ok(None), Err)
}

fn save_by_hand(world: &mut World) -> Result<String, String> {
    let save = collect_save_game(world)
        .ok_or_else(|| t("当前无法存档", "Can't save right now").to_string())?;
    let mut storage = world.resource_mut::<Storage>();
    // It is the newest one, so it is also the one to go on with.
    text_of(&save)
        .and_then(|text| {
            storage.write(BY_HAND, &text)?;
            storage.write(BY_ITSELF, &text)
        })
        .map(|()| t("已存档 (Ctrl+L 读档)", "Game saved (Ctrl+L to load)").to_string())
        .map_err(|problem| format!("{}: {problem}", t("存档失败", "Save failed")))
}

/// Whether the player has saved a game.
pub(crate) fn has_save_by_hand(storage: &Storage) -> bool {
    storage.read(BY_HAND).is_ok_and(|text| text.is_some())
}

fn text_of(save: &SaveGame) -> Result<String, String> {
    ron::to_string(save).map_err(|error| error.to_string())
}

fn read_save(text: &str) -> Result<SaveGame, String> {
    #[derive(Deserialize)]
    struct Header {
        version: u32,
    }
    let damaged = || t("存档已损坏", "The saved battle is damaged").to_string();
    let header: Header = ron::from_str(text).map_err(|_| damaged())?;
    if header.version != SAVE_VERSION {
        let message = t(
            "存档来自游戏的另一个版本，无法继续",
            "The saved battle is from another version of the game and cannot be continued",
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

fn read_save_by_hand(storage: &Storage) -> Result<SaveGame, String> {
    let text = storage.read(BY_HAND).map_err(|error| {
        format!(
            "{}: {error}",
            t("无法读取存档", "Couldn't read the saved game")
        )
    })?;
    let text = text.ok_or_else(|| t("还没有存档", "No saved game yet").to_string())?;
    read_save(&text)
}

#[cfg(test)]
mod tests;
