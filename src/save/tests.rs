use super::*;
use crate::SkirmishFaction::{Alliance, Demon};
use crate::testing::*;

fn people() -> [SkirmishPlayerController; 2] {
    [SkirmishPlayerController::Human; 2]
}

fn running() -> Battle {
    let mut battle = Battle::start(duel("dust_basin", [Alliance, Demon], people()));
    battle.run(3.0);
    battle
}

/// Through text, as it lies on the disk.
fn written(save: &SaveGame) -> SaveGame {
    read_save(&text_of(save).unwrap()).unwrap()
}

fn things(battle: &mut Battle) -> Vec<Thing> {
    take_battlefield(battle.app.world_mut()).things
}

#[test]
fn a_loaded_match_is_the_one_that_was_saved() {
    let mut battle = running();
    let save = written(&collect_save_game(battle.app.world_mut()).unwrap());
    battle.run(5.0);
    let tank = battle.unit("Tank", THEM, at(0.0, 0.0));
    battle.run(FRAME);
    continue_from(battle.app.world_mut(), save.clone());
    battle.run(0.1);
    let clock = battle.resource::<MatchState>().clock;
    assert!((clock - save.battlefield.clock).abs() < 0.2);
    assert!(!battle.is_alive(tank));
    let now = things(&mut battle);
    assert_eq!(now.len(), save.battlefield.things.len());
    for (before, after) in save.battlefield.things.iter().zip(&now) {
        assert!(
            before.place.distance(after.place) < 0.5,
            "{before:?} is at {}",
            after.place
        );
    }
}

#[test]
fn a_mission_goes_on_where_it_was() {
    let mission = &CAMPAIGN_MISSIONS[0];
    let mut battle = Battle::start(match_settings_for_mission(mission));
    battle.app.world_mut().resource_mut::<ActiveMission>().0 = Some(0);
    battle.app.world_mut().resource_mut::<MatchState>().clock = 95.0;
    battle.run(0.2);
    let fired = battle.resource::<MissionTriggerState>().fired.clone();
    assert!(fired[0] && fired[1] && !fired[2]);
    let enemies = battle.all(THEM, "LightRifleInfantry").len();
    let save = written(&collect_save_game(battle.app.world_mut()).unwrap());
    battle.app.world_mut().resource_mut::<ActiveMission>().0 = None;
    continue_from(battle.app.world_mut(), save);
    battle.run(0.3);
    assert_eq!(battle.resource::<ActiveMission>().0, Some(0));
    assert_eq!(battle.resource::<MissionTriggerState>().fired, fired);
    assert_eq!(
        battle.all(THEM, "LightRifleInfantry").len(),
        enemies,
        "no wave comes twice"
    );
}

#[test]
fn a_player_remembers_what_was_explored() {
    let mut battle = running();
    let explored = battle.resource::<FogOfWar>().explored().to_vec();
    assert!(explored.contains(&true) && explored.contains(&false));
    let save = written(&collect_save_game(battle.app.world_mut()).unwrap());
    assert_eq!(cells_from_runs(&save.explored), explored);
}

#[test]
fn a_damaged_save_says_so_and_another_version_too() {
    let mut battle = running();
    let text = text_of(&collect_save_game(battle.app.world_mut()).unwrap()).unwrap();
    assert_eq!(
        read_save(&text[..text.len() / 2]),
        Err("The saved battle is damaged".to_string())
    );
    let problem = read_save(&old_version(&text)).unwrap_err();
    assert!(problem.contains("another version"), "{problem}");
}

fn old_version(text: &str) -> String {
    let old = text.replacen(&format!("version:{SAVE_VERSION}"), "version:6", 1);
    assert_ne!(old, text);
    old
}

#[test]
fn numbers_that_make_no_sense_are_refused() {
    let mut battle = running();
    let good = collect_save_game(battle.app.world_mut()).unwrap();
    let mut bad = good.clone();
    bad.battlefield.things[0].place.x = f32::NAN;
    assert!(read_save(&text_of(&bad).unwrap()).is_err());
    let mut bad = good.clone();
    bad.settings.player_spawn_slots[1] = 40;
    assert!(read_save(&text_of(&bad).unwrap()).is_err());
    let mut bad = good.clone();
    bad.view.distance = f32::INFINITY;
    assert!(read_save(&text_of(&bad).unwrap()).is_err());
}

#[test]
fn a_finished_match_cannot_be_saved() {
    let mut battle = running();
    battle.app.world_mut().resource_mut::<MatchState>().phase = MatchPhase::HumanVictory;
    assert_eq!(collect_save_game(battle.app.world_mut()), None);
}

/// What the title would offer to somebody who comes now.
fn offered(battle: &Battle) -> Result<Option<SaveGame>, String> {
    unfinished_battle(&mut battle.resource::<Storage>().clone())
}

fn go_to(battle: &mut Battle, screen: AppScreen) {
    let world = battle.app.world_mut();
    world.resource_mut::<NextState<AppScreen>>().set(screen);
    battle.run(FRAME);
}

#[test]
fn a_battle_writes_itself_down_until_it_is_decided() {
    let mut battle = running();
    battle.run(20.0);
    assert_eq!(offered(&battle), Ok(None), "it has only begun");
    battle.run(10.0);
    let clock = offered(&battle).unwrap().unwrap().battlefield.clock;
    assert!((30.0..30.2).contains(&clock), "at {clock}");
    let tank = battle.unit("Tank", US, at(0.0, 0.0));
    battle.run(5.0);
    // What the player saves is the newest.
    battle.app.world_mut().write_message(SaveRequest::Save);
    battle.run(FRAME);
    let clock = offered(&battle).unwrap().unwrap().battlefield.clock;
    assert!(clock > 35.0, "at {clock}");
    assert!(battle.is_alive(tank));

    let home = battle.all(THEM, "CommandCenter")[0];
    battle
        .app
        .world_mut()
        .get_mut::<Health>(home)
        .unwrap()
        .current = 0.0;
    battle.run(0.2);
    let state = battle.resource::<MatchState>();
    assert_eq!(state.outcome(), MatchPhase::HumanVictory);
    let storage = battle.resource::<Storage>();
    assert_eq!(storage.read(BY_ITSELF), Ok(None));
    assert!(has_save_by_hand(storage), "the player's own save stays");
}

#[test]
fn whoever_leaves_a_battle_or_the_game_finds_it_again() {
    let mut battle = running();
    battle.run(12.0);
    go_to(&mut battle, AppScreen::MainMenu);
    let clock = offered(&battle).unwrap().unwrap().battlefield.clock;
    assert!(clock > 14.5, "at {clock}");

    let mut battle = running();
    battle.run(12.0);
    battle.app.world_mut().write_message(AppExit::Success);
    battle.run(FRAME);
    let clock = offered(&battle).unwrap().unwrap().battlefield.clock;
    assert!(clock > 14.5, "at {clock}");
}

#[test]
fn a_battle_that_has_only_begun_does_not_replace_the_one_before() {
    let mut battle = running();
    battle.run(12.0);
    go_to(&mut battle, AppScreen::MainMenu);
    let before = offered(&battle);
    go_to(&mut battle, AppScreen::InMatch);
    battle.run(5.0);
    go_to(&mut battle, AppScreen::MainMenu);
    assert_eq!(offered(&battle), before);
}

#[test]
fn a_battle_that_is_loaded_takes_nothing_from_the_one_before() {
    let mut battle = running();
    let mut other = Battle::start(duel("crossfire", [Demon, Alliance], people()));
    other.run(20.0);
    let save = collect_save_game(other.app.world_mut()).unwrap();
    battle.run(12.0);
    continue_from(battle.app.world_mut(), save.clone());
    battle.run(0.2);
    let offered = offered(&battle).unwrap().unwrap();
    assert_eq!(offered.settings, save.settings);
    assert_eq!(
        offered.battlefield.things.len(),
        save.battlefield.things.len()
    );
}

/// Like somebody who comes back to the page: the title shows the battle, and a click goes on with
/// it.
#[test]
fn the_title_goes_on_with_the_battle() {
    let mut game = Battle::whole_game(SLOW);
    shot_start_match(&mut game.app, "crossfire").unwrap();
    game.wait_for("the battle", shot_match_runs);
    game.run(16.0);
    go_to(&mut game, AppScreen::MainMenu);
    let left = offered(&game).unwrap().unwrap();

    let storage = game.resource::<Storage>().clone();
    drop(game);
    let mut game = Battle::whole_game_with(DESKTOP, storage, SLOW);
    game.run(0.5);
    game.click_on("Continue");
    game.wait_for("the battle", shot_match_runs);
    // It waits until the player has found the way back into it, and looks as it does afterwards.
    game.run(3.0);
    let clock = shot_clock(&game.app);
    assert!((clock - left.battlefield.clock).abs() < 0.2, "at {clock}");
    assert!(game.resource::<FogOfWar>().is_finished());
    assert_eq!(game.resource::<SelectedSkirmishMap>().id, "crossfire");
    game.click_on("Continue the battle");
    game.run(3.0);
    assert!(shot_clock(&game.app) > clock + 2.5);
}

#[test]
fn a_battle_of_another_version_is_refused_with_a_sentence_and_only_once() {
    let mut battle = running();
    let text = text_of(&collect_save_game(battle.app.world_mut()).unwrap()).unwrap();
    let mut storage = Storage::default();
    storage.write(BY_ITSELF, &old_version(&text)).unwrap();
    let mut game = Battle::whole_game_with(DESKTOP, storage, SLOW);
    game.run(0.5);
    assert_eq!(game.control("Continue"), None);
    assert!(game.says("another version of the game"));
    assert_eq!(offered(&game), Ok(None));
}

#[test]
fn a_player_can_go_back_half_a_minute() {
    let mut battle = running();
    battle.run(40.0);
    battle.press(KeyCode::PageUp);
    battle.run(0.1);
    let clock = battle.resource::<MatchState>().clock;
    assert!((30.0..31.0).contains(&clock), "at {clock}");
}

#[test]
fn nobody_goes_back_into_another_match() {
    let mut battle = running();
    let save = collect_save_game(battle.app.world_mut()).unwrap();
    battle.run(40.0);
    continue_from(battle.app.world_mut(), save);
    battle.run(5.0);
    battle.press(KeyCode::PageUp);
    battle.run(0.1);
    let clock = battle.resource::<MatchState>().clock;
    assert!((3.0..3.5).contains(&clock), "at {clock}");
    battle.press(KeyCode::PageDown);
    battle.run(0.1);
    let clock = battle.resource::<MatchState>().clock;
    assert!((3.0..4.0).contains(&clock), "at {clock}");
}

#[test]
fn the_nearest_other_moment_is_found() {
    let clocks = [0.0, 30.0, 60.0];
    assert_eq!(nearest_moment(&clocks, 45.0, true), Some(1));
    assert_eq!(
        nearest_moment(&clocks, 30.5, true),
        Some(0),
        "not the one that is right now"
    );
    assert_eq!(nearest_moment(&clocks, 45.0, false), Some(2));
    assert_eq!(nearest_moment(&clocks, 0.5, true), None);
    assert_eq!(nearest_moment(&clocks, 60.0, false), None);
}

/// Seconds of a frame in the long tests, as on a slow phone.
const SLOW: f32 = 1.0 / 15.0;

fn assert_nothing_is_lost(before: &SaveGame, after: &SaveGame) {
    let (field, field_after) = (&before.battlefield, &after.battlefield);
    let clock = field.clock;
    for (thing, thing_after) in field.things.iter().zip(&field_after.things) {
        assert_eq!(thing, thing_after, "at {clock} s");
    }
    assert_eq!(field, field_after, "at {clock} s");
    assert_eq!(before.settings, after.settings);
    assert_eq!(before.mission, after.mission, "at {clock} s");
    assert_eq!(before.minds, after.minds, "at {clock} s");
    assert_eq!(before.groups, after.groups, "at {clock} s");
    assert_eq!(before.view, after.view, "at {clock} s");
    assert_eq!(before.bookmarks, after.bookmarks, "at {clock} s");
    assert_eq!(before.weather, after.weather, "at {clock} s");
    assert_eq!(before.remembered, after.remembered, "at {clock} s");
    // Everybody looks around at once, so there may be more.
    let explored = cells_from_runs(&before.explored);
    let explored_after = cells_from_runs(&after.explored);
    let mut cells = explored.iter().zip(&explored_after);
    assert!(cells.all(|(before, after)| after >= before), "at {clock} s");
}

/// What is played in the long tests.
struct Played {
    settings: MatchSetupSettings,
    mission: Option<usize>,
    /// It is written down at these seconds.
    moments: Vec<f32>,
}

impl Played {
    fn mission(index: usize) -> Self {
        Self {
            settings: match_settings_for_mission(&CAMPAIGN_MISSIONS[index]),
            mission: Some(index),
            moments: vec![2.0, 100.0, 200.0],
        }
    }

    /// A person who only looks on, against the computer.
    fn skirmish(map: &SkirmishMapDef) -> Self {
        let mut lobby = Lobby::skirmish();
        lobby.change(LobbyCommand::Map(map.id));
        Self {
            settings: lobby.skirmish_settings().unwrap(),
            mission: None,
            moments: vec![2.0, 150.0],
        }
    }

    /// Two computer players who are at it, so that there is one of everything.
    fn war(factions: [&str; 2]) -> Self {
        let side = |start: usize| DuelSide {
            faction: factions[start].to_string(),
            difficulty: "hard".to_string(),
            start,
        };
        Self {
            settings: crate::duel::duel_setup("crossfire", &[side(0), side(1)]).unwrap(),
            mission: None,
            moments: vec![240.0, 420.0],
        }
    }

    /// Only the last moment may be missing: a person who does nothing is beaten in the end.
    fn write_down(self, game: &mut Battle) -> Vec<SaveGame> {
        game.app.insert_resource(self.settings);
        let world = game.app.world_mut();
        world.resource_mut::<ActiveMission>().0 = self.mission;
        go_to(game, AppScreen::InMatch);
        game.wait_for("the battle", shot_match_runs);
        let mut saves = Vec::new();
        for moment in &self.moments {
            while shot_clock(&game.app) < *moment && game.resource::<MatchState>().is_running() {
                game.app.update();
            }
            // What only the player has in mind.
            let units = game.all(US, "Worker");
            let world = game.app.world_mut();
            world.resource_mut::<UnitGroups>().slots[1] = units;
            shot_look(&mut game.app, moment * 0.1, -6.0, 40.0);
            game.run(SLOW);
            saves.extend(collect_save_game(game.app.world_mut()).map(|save| written(&save)));
        }
        assert!(saves.len() + 1 >= self.moments.len(), "it was over so soon");
        go_to(game, AppScreen::MainMenu);
        saves
    }
}

/// Plays battles in the whole game, and goes on with them in another whole game, like somebody who
/// comes back to the page.
fn go_on_in_a_fresh_game(battles: impl IntoIterator<Item = Played>) {
    let mut game = Battle::whole_game(SLOW);
    let battles = battles.into_iter();
    let saves = battles.flat_map(|battle| battle.write_down(&mut game));
    let saves = saves.collect::<Vec<_>>();
    drop(game);
    let mut fresh = Battle::whole_game(SLOW);
    for save in saves {
        continue_from(fresh.app.world_mut(), save.clone());
        fresh.wait_for("the battlefield", |app| {
            *app.world().resource::<State<AppScreen>>().get() == AppScreen::InMatch
        });
        let again = collect_save_game(fresh.app.world_mut()).unwrap();
        assert_nothing_is_lost(&save, &again);

        fresh.wait_for("the battle", shot_match_runs);
        let begin = shot_clock(&fresh.app);
        assert!((begin - save.battlefield.clock).abs() < 0.2);
        fresh.run(60.0);
        let state = fresh.resource::<MatchState>();
        assert!(
            state.clock - begin > 59.0 || !state.is_running(),
            "it stands still at {} s",
            state.clock
        );
        go_to(&mut fresh, AppScreen::MainMenu);
    }
}

#[test]
fn the_first_half_of_the_campaign_goes_on_in_a_fresh_game() {
    go_on_in_a_fresh_game((0..3).map(Played::mission));
}

#[test]
fn the_second_half_of_the_campaign_goes_on_in_a_fresh_game() {
    go_on_in_a_fresh_game((3..CAMPAIGN_MISSIONS.len()).map(Played::mission));
}

#[test]
fn a_skirmish_goes_on_in_a_fresh_game_on_every_map() {
    go_on_in_a_fresh_game(SKIRMISH_MAPS.iter().map(Played::skirmish));
}

#[test]
fn a_war_goes_on_in_a_fresh_game() {
    let factions = [["alliance", "demon"], ["chaos", "alliance"]];
    go_on_in_a_fresh_game(factions.map(Played::war));
}
