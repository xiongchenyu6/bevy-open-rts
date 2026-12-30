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
    read_save(&quicksave_text(save).unwrap()).unwrap()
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
    let text = quicksave_text(&collect_save_game(battle.app.world_mut()).unwrap()).unwrap();
    assert_eq!(
        read_save(&text[..text.len() / 2]),
        Err("The saved game is damaged".to_string())
    );
    let old = text.replacen(&format!("version:{SAVE_VERSION}"), "version:1", 1);
    assert_ne!(old, text);
    let answer = Err("This save is from a different version of the game".to_string());
    assert_eq!(read_save(&old), answer);
}

#[test]
fn numbers_that_make_no_sense_are_refused() {
    let mut battle = running();
    let good = collect_save_game(battle.app.world_mut()).unwrap();
    let mut bad = good.clone();
    bad.battlefield.things[0].place.x = f32::NAN;
    assert!(read_save(&quicksave_text(&bad).unwrap()).is_err());
    let mut bad = good.clone();
    bad.settings.player_spawn_slots[1] = 40;
    assert!(read_save(&quicksave_text(&bad).unwrap()).is_err());
}

#[test]
fn a_finished_match_cannot_be_saved() {
    let mut battle = running();
    battle.app.world_mut().resource_mut::<MatchState>().phase = MatchPhase::HumanVictory;
    assert_eq!(collect_save_game(battle.app.world_mut()), None);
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
    assert_eq!(before.ai_waves, after.ai_waves, "at {clock} s");
    assert_eq!(before.weather, after.weather, "at {clock} s");
    assert_eq!(before.remembered, after.remembered, "at {clock} s");
    // Everybody looks around at once, so there may be more.
    let explored = cells_from_runs(&before.explored);
    let explored_after = cells_from_runs(&after.explored);
    let mut cells = explored.iter().zip(&explored_after);
    assert!(cells.all(|(before, after)| after >= before), "at {clock} s");
}

/// Plays a battle in the whole game, writes it down at these seconds, and goes on with each of them
/// in another whole game, like somebody who comes back to the page.
fn goes_on_in_a_fresh_game(settings: MatchSetupSettings, mission: Option<usize>, moments: &[f32]) {
    let mut first = Battle::whole_game(SLOW);
    first.app.insert_resource(settings);
    let world = first.app.world_mut();
    world.resource_mut::<ActiveMission>().0 = mission;
    let mut screen = world.resource_mut::<NextState<AppScreen>>();
    screen.set(AppScreen::InMatch);
    first.wait_for("the battle", shot_match_runs);
    for moment in moments {
        while shot_clock(&first.app) < *moment {
            first.app.update();
            assert!(
                first.resource::<MatchState>().is_running(),
                "it is over before {moment} s"
            );
        }
        let save = written(&collect_save_game(first.app.world_mut()).unwrap());

        let mut fresh = Battle::whole_game(SLOW);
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
    }
}

fn mission_goes_on(index: usize) {
    let mission = &CAMPAIGN_MISSIONS[index];
    let last = match mission.victory {
        MissionVictory::SurviveFor(seconds) => seconds - 20.0,
        _ => 200.0,
    };
    let settings = match_settings_for_mission(mission);
    goes_on_in_a_fresh_game(settings, Some(index), &[2.0, 100.0, last]);
}

#[test]
fn the_third_mission_goes_on_in_a_fresh_game() {
    mission_goes_on(2);
}
