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
