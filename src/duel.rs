//! Matches between computer players without a picture, to measure the balance and the pace.

use std::time::Duration;

use bevy::time::TimeUpdateStrategy;

use crate::*;

/// One side of a duel.
#[derive(Clone, Debug)]
pub struct DuelSide {
    /// alliance, demon or chaos.
    pub faction: String,
    /// beginner, easy, normal or hard.
    pub difficulty: String,
    /// The start on the map.
    pub start: usize,
}

/// State of both sides at one moment.
#[derive(Clone, Debug, Default, Serialize)]
pub struct DuelMoment {
    pub minute: f32,
    /// Ore in store.
    pub ore: [i32; 2],
    pub workers: [usize; 2],
    pub buildings: [usize; 2],
    /// Price of all armed units.
    pub army: [i32; 2],
    /// Attacks sent out so far.
    pub waves: [u32; 2],
}

#[derive(Clone, Debug, Default, Serialize)]
pub struct DuelResult {
    /// 0 or 1. None when the time was over.
    pub winner: Option<usize>,
    /// The loser gave up before its last building fell.
    pub is_surrender: bool,
    pub seconds: f32,
    /// Seconds of the first loss of a unit or building by enemy fire.
    pub first_blood: Option<f32>,
    pub units_made: [u32; 2],
    pub units_lost: [u32; 2],
    pub buildings_lost: [u32; 2],
    pub ore_gathered: [i32; 2],
    /// How many of each kind were trained.
    pub trained: [std::collections::BTreeMap<String, u32>; 2],
    /// Units in each attack.
    pub attacks: [Vec<usize>; 2],
    pub moments: Vec<DuelMoment>,
}

#[derive(Resource, Default)]
struct Trained([std::collections::BTreeMap<String, u32>; 2]);

impl std::str::FromStr for DuelSide {
    type Err = String;

    /// Reads faction:difficulty:start, like demon:hard:1.
    fn from_str(text: &str) -> Result<Self, String> {
        let words = text.split(':').collect::<Vec<_>>();
        let [faction, difficulty, start] = words.as_slice() else {
            return Err(format!("{text}: expected faction:difficulty:start"));
        };
        Ok(Self {
            faction: faction.to_string(),
            difficulty: difficulty.to_string(),
            start: start.parse().map_err(|error| format!("{start}: {error}"))?,
        })
    }
}

/// The rules of a match between two computer players.
pub(crate) fn duel_setup(map: &str, sides: &[DuelSide; 2]) -> Result<MatchSetupSettings, String> {
    let map = skirmish_map(map).ok_or_else(|| format!("{map}: no such map"))?;
    let mut factions = Vec::new();
    let mut controllers = Vec::new();
    for side in sides {
        factions.push(match side.faction.as_str() {
            "alliance" => SkirmishFaction::Alliance,
            "demon" => SkirmishFaction::Demon,
            "chaos" => SkirmishFaction::Chaos,
            other => return Err(format!("{other}: no such faction")),
        });
        controllers.push(SkirmishPlayerController::Ai(
            match side.difficulty.as_str() {
                "beginner" => AiDifficulty::Beginner,
                "easy" => AiDifficulty::Easy,
                "normal" => AiDifficulty::Normal,
                "hard" => AiDifficulty::Hard,
                other => return Err(format!("{other}: no such difficulty")),
            },
        ));
        if side.start >= map.spawn_points.len() {
            return Err(format!("{}: no start {}", map.id, side.start));
        }
    }
    let active_teams = vec![true, true];
    let settings = MatchSetupSettings {
        map_id: map.id,
        starting_resources: STARTING_RESOURCES[STANDARD_STARTING_RESOURCES],
        visible_player: VisiblePlayer::all_players(Team::Player(0)),
        ai_difficulties: skirmish_ai_difficulties_from_controllers(&controllers),
        team_relations: skirmish_team_relations_from_team_ids(&active_teams, &[0, 1]),
        active_teams,
        player_factions: factions,
        player_color_slots: vec![0, 1],
        player_controllers: controllers,
        player_spawn_slots: sides.iter().map(|side| side.start).collect(),
        ..default()
    };
    if !settings.is_sound() {
        return Err("these sides cannot meet".to_string());
    }
    Ok(settings)
}

/// Plays a match to its end or for `limit` seconds of game time. In every `variation` the players
/// have other tastes, and the same ones when it is played again.
pub fn run_duel(
    map: &str,
    sides: &[DuelSide; 2],
    limit: f32,
    variation: u32,
) -> Result<DuelResult, String> {
    let settings = duel_setup(map, sides)?;
    let luck = format!("{map} {sides:?} {variation}")
        .bytes()
        .fold(0u32, |sum, byte| {
            sum.wrapping_mul(31).wrapping_add(byte as u32)
        });
    let mut app = build_game_app(GameAppMode::Headless);
    app.insert_resource(TimeUpdateStrategy::ManualDuration(Duration::from_secs_f32(
        1.0 / 20.0,
    )))
    .insert_resource(settings)
    .init_resource::<Trained>()
    .add_systems(
        Last,
        |mut news: MessageReader<News>, mut trained: ResMut<Trained>| {
            for news in news.read() {
                if let (Happening::UnitReady(id), Some(count)) = (
                    news.what,
                    news.team.economy_index().and_then(|i| trained.0.get_mut(i)),
                ) {
                    *count.entry(id.to_string()).or_default() += 1;
                }
            }
        },
    );
    app.world_mut()
        .resource_mut::<NextState<AppScreen>>()
        .set(AppScreen::InMatch);
    app.update();
    app.world_mut().resource_mut::<AiDirector>().luck = luck;

    let mut result = DuelResult::default();
    loop {
        app.update();
        let state = app.world().resource::<MatchState>();
        let clock = state.clock;
        let lost = state
            .tallies
            .iter()
            .any(|tally| tally.units_lost + tally.buildings_lost > 0);
        if lost && result.first_blood.is_none() {
            result.first_blood = Some(clock);
        }
        let is_over = !state.is_running() || clock >= limit;
        let director = app.world().resource::<AiDirector>();
        for (sizes, (waves, units)) in result.attacks.iter_mut().zip(director.attacks()) {
            if waves as usize > sizes.len() {
                sizes.push(units);
            }
        }
        if is_over || clock >= result.moments.len() as f32 * 60.0 {
            let moment = moment(&mut app);
            result.moments.push(moment);
        }
        if is_over {
            break;
        }
    }
    let state = app.world().resource::<MatchState>();
    result.seconds = state.clock;
    if !state.is_running() {
        result.winner = (0..2).find(|index| state.is_in(Team::Player(*index)));
        result.is_surrender = state.fates.contains(&Fate::Surrendered);
    }
    for (i, tally) in state.tallies.iter().enumerate().take(2) {
        result.units_made[i] = tally.units_made;
        result.units_lost[i] = tally.units_lost;
        result.buildings_lost[i] = tally.buildings_lost;
        result.ore_gathered[i] = tally.ore_gathered;
    }
    result.trained = app.world().resource::<Trained>().0.clone();
    Ok(result)
}

fn moment(app: &mut App) -> DuelMoment {
    let world = app.world_mut();
    let mut moment = DuelMoment {
        minute: world.resource::<MatchState>().clock / 60.0,
        ..default()
    };
    for (i, economy) in world
        .resource::<Economies>()
        .players
        .iter()
        .enumerate()
        .take(2)
    {
        moment.ore[i] = economy.ore;
    }
    for (i, waves) in world
        .resource::<AiDirector>()
        .waves()
        .into_iter()
        .enumerate()
        .take(2)
    {
        moment.waves[i] = waves;
    }
    let mut bodies = world.query::<(&Team, Option<&Unit>, Has<Structure>)>();
    for (team, unit, is_building) in bodies.iter(world) {
        let Some(i) = team.economy_index().filter(|i| *i < 2) else {
            continue;
        };
        moment.buildings[i] += usize::from(is_building);
        let Some(def) = unit.and_then(|unit| registry::entity(unit.id)) else {
            continue;
        };
        moment.workers[i] += usize::from(def.resource_capacity > 0);
        if def.weapon.is_some() {
            moment.army[i] += def.cost.ore + 2 * def.cost.crystal;
        }
    }
    moment
}
