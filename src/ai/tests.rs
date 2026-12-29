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
fn the_widest_tanks_get_out_of_a_computer_base() {
    for (map, faction) in [
        ("dust_basin", Demon),
        ("dust_basin", Alliance),
        ("canyon_pass", Chaos),
        ("highland_bastion", Demon),
    ] {
        let controllers = [Human, Ai(AiDifficulty::Hard)];
        let mut battle = Battle::start(duel(map, [Alliance, faction], controllers));
        battle.run(230.0);
        let factories = battle.all(THEM, "VehicleFactory");
        let factory = *factories.first().expect("tanks come from somewhere");
        let half = battle.get::<Footprint>(factory).unwrap().half_length();
        let gate = gate_place(battle.get::<Transform>(factory).unwrap(), half, 1.6);
        let home = battle.all(US, "CommandCenter")[0];
        let home = battle.place(home);
        let goal = home - home.normalize() * 9.0;
        let to = Destination {
            target: Plot::point(goal),
            within: 0.0,
        };
        let grid = battle.resource::<NavGrid>();
        let way = grid.find_way(&mut NavSearch::default(), gate, to, 1.25, &[]);
        let end = way.and_then(|way| way.last().copied()).unwrap_or(gate);
        assert!(xz_distance(end, goal) < 4.0, "{map} {faction:?}: {end}");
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
    assert_eq!(skill.enough(5, LONGEST_WAIT * 1.5), SMALLEST_WAVE);
    assert!(skill.enough(5, LONGEST_WAIT * 2.5) <= 1.0);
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

/// Takes what is left of a kind of deposit.
fn exhaust(battle: &mut Battle, kind: ResourceKind) {
    let world = battle.app.world_mut();
    let mut fields = world.query::<&mut ResourceNode>();
    for mut field in fields.iter_mut(world) {
        if field.kind == kind {
            field.amount = 0;
        }
    }
}

#[test]
fn without_crystal_it_trains_what_costs_only_ore() {
    let controllers = [Human, Ai(AiDifficulty::Normal)];
    let mut battle = Battle::start(duel("dust_basin", [Alliance, Demon], controllers));
    // Long before it attacks.
    battle.run(100.0);
    exhaust(&mut battle, ResourceKind::Crystal);
    battle.economy(THEM).crystal = 0;
    battle.economy(THEM).ore = 20_000;
    let before = made(&battle, THEM).units_made;
    battle.run(90.0);
    let more = made(&battle, THEM).units_made - before;
    assert!(more >= 8, "{more} units in a minute and a half");
}

#[test]
fn who_has_nothing_left_to_fight_with_gives_up() {
    let controllers = [Human, Ai(AiDifficulty::Normal)];
    let mut battle = Battle::start(duel("dust_basin", [Alliance, Demon], controllers));
    battle.run(120.0);
    exhaust(&mut battle, ResourceKind::Ore);
    exhaust(&mut battle, ResourceKind::Crystal);
    battle.economy(THEM).ore = 0;
    // The last army meets a wall of tanks.
    for i in 0..24 {
        battle.unit(
            "Tank",
            US,
            at(-30.0 + (i % 6) as f32 * 3.0, -16.0 + (i / 6) as f32 * 3.0),
        );
    }
    let end = battle.until(900.0, |world| !world.resource::<MatchState>().is_running());
    assert!(end.is_some(), "it still hangs on after 15 minutes");
    let phase = battle.resource::<MatchState>().phase;
    assert_eq!(phase, MatchPhase::HumanVictory);
}

#[test]
fn who_has_lost_all_workers_sells_something_for_a_new_one() {
    let controllers = [Human, Ai(AiDifficulty::Normal)];
    let mut battle = Battle::start(duel("dust_basin", [Alliance, Demon], controllers));
    battle.run(200.0);
    for worker in battle.all(THEM, "Worker") {
        battle.app.world_mut().despawn(worker);
    }
    battle.economy(THEM).ore = 0;
    battle.run(40.0);
    assert!(!battle.all(THEM, "Worker").is_empty());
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
