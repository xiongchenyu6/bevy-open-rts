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
