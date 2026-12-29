use super::*;
use crate::SkirmishFaction::{Alliance, Chaos, Demon};
use crate::SkirmishPlayerController::{Ai, Human};
use crate::testing::*;

fn made(battle: &Battle, team: Team) -> Tally {
    let tallies = &battle.resource::<MatchState>().tallies;
    tallies.get(team.index()).copied().unwrap_or_default()
}

fn stands(battle: &mut Battle, team: Team, id: &str) -> bool {
    battle
        .all(team, id)
        .into_iter()
        .any(|building| battle.get::<UnderConstruction>(building).is_none())
}

#[test]
fn every_faction_builds_up_a_base_and_an_army() {
    for faction in [Alliance, Demon, Chaos] {
        let controllers = [Human, Ai(AiDifficulty::Normal)];
        let mut battle = Battle::start(duel("dust_basin", [Alliance, faction], controllers));
        battle.run(240.0);
        for id in ["PowerReactor", "Refinery", "Barracks", "VehicleFactory"] {
            assert!(
                stands(&mut battle, THEM, id),
                "{faction:?} has no {id} after four minutes"
            );
        }
        let tally = made(&battle, THEM);
        assert!(
            tally.units_made >= 8,
            "{faction:?} made {} units",
            tally.units_made
        );
        assert!(
            tally.ore_gathered > 3000,
            "{faction:?} dug {} ore",
            tally.ore_gathered
        );
    }
}

#[test]
fn a_computer_player_attacks_somebody_who_does_nothing() {
    let controllers = [Human, Ai(AiDifficulty::Hard)];
    let mut battle = Battle::start(duel("dust_basin", [Alliance, Demon], controllers));
    let seconds = battle.until(900.0, |world| !world.resource::<MatchState>().is_running());
    assert!(seconds.is_some(), "nothing has happened after 15 minutes");
    assert_eq!(
        battle.resource::<MatchState>().phase,
        MatchPhase::HumanDefeat
    );
}

#[test]
fn an_easy_opponent_attacks_with_no_more_than_planned() {
    let controllers = [Human, Ai(AiDifficulty::Easy)];
    let mut battle = Battle::start(duel("dust_basin", [Alliance, Demon], controllers));
    let mut strength = None;
    let clock = battle.until(500.0, |world| {
        let mind = world.resource::<AiDirector>().minds.get(1);
        strength = mind
            .and_then(|mind| mind.attack.as_ref())
            .map(|attack| attack.strength);
        strength.is_some()
    });
    let (clock, strength) = (clock.expect("an attack"), strength.unwrap());
    let skill = AiDifficulty::Easy.skill();
    let planned = skill.next_wave(0);
    assert!(clock >= skill.peace, "after {clock} s");
    assert!(
        (planned..planned + 1500.0).contains(&strength),
        "{strength} instead of {planned}"
    );
}

#[test]
fn an_army_that_cannot_grow_goes_as_it_is() {
    let skill = AiDifficulty::Hard.skill();
    assert_eq!(skill.enough(5, 0.0), skill.next_wave(5));
    assert!(skill.enough(5, LONGEST_WAIT * 0.5) < skill.next_wave(5) * 0.6);
    assert_eq!(skill.enough(5, LONGEST_WAIT * 2.0), SMALLEST_WAVE);
}

#[test]
fn workers_drive_to_far_fields_when_the_own_one_is_empty() {
    let controllers = [Human, Ai(AiDifficulty::Easy)];
    let mut battle = Battle::start(duel("dust_basin", [Alliance, Demon], controllers));
    let home = battle.all(THEM, "CommandCenter")[0];
    let home = battle.place(home);
    let world = battle.app.world_mut();
    let mut fields = world.query::<(&Transform, &mut ResourceNode)>();
    for (place, mut field) in fields.iter_mut(world) {
        if xz_distance(place.translation, home) < 30.0 {
            field.amount = 0;
        }
    }
    battle.run(30.0);
    let workers = battle.all(THEM, "Worker");
    let is_digging = |worker: &Entity| battle.get::<HarvestOrder>(*worker).is_some();
    assert!(workers.iter().any(is_digging));
}

#[test]
fn a_computer_player_does_not_touch_the_side_of_a_person() {
    let controllers = [Human, Ai(AiDifficulty::Hard)];
    let mut battle = Battle::start(duel("dust_basin", [Alliance, Demon], controllers));
    battle.run(60.0);
    let ours = made(&battle, US);
    assert_eq!((ours.units_made, ours.buildings_made), (0, 0));
}

#[test]
fn a_harder_opponent_grows_faster() {
    let worth = |difficulty| {
        let controllers = [Human, Ai(difficulty)];
        let mut battle = Battle::start(duel("dust_basin", [Alliance, Chaos], controllers));
        let owned = |battle: &mut Battle| {
            let worth =
                |def: &registry::EntityDef| battle.all(THEM, def.id).len() as f32 * price(def);
            registry::ENTITY_DEFS.iter().map(worth).sum::<f32>()
        };
        let before = owned(&mut battle);
        battle.run(300.0);
        owned(&mut battle) - before
    };
    let (weak, strong) = (worth(AiDifficulty::Beginner), worth(AiDifficulty::Hard));
    assert!(strong > weak * 1.6, "{strong} against {weak}");
}
