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
        let route = grid.find_way(&mut NavSearch::default(), gate, to, 1.25, &[]);
        let end = route.and_then(|route| route.points.last().copied());
        let end = end.unwrap_or(gate);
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
fn a_hard_opponent_never_comes_with_a_handful() {
    let controllers = [Human, Ai(AiDifficulty::Hard)];
    for faction in [Alliance, Demon, Chaos] {
        let mut battle = Battle::start(duel("dust_basin", [Alliance, faction], controllers));
        let mut size = 0;
        battle.until(500.0, |world| {
            let director = world.resource::<AiDirector>();
            size = director.attacks().nth(1).map_or(0, |(_, units)| units);
            size > 0
        });
        assert!(size >= 12, "{faction:?} came with {size}");
    }
}

#[test]
fn those_who_come_later_follow_an_attack() {
    let controllers = [Human, Ai(AiDifficulty::Hard)];
    let mut battle = Battle::start(duel("dust_basin", [Alliance, Demon], controllers));
    let size = |world: &World| {
        let director = world.resource::<AiDirector>();
        director.attacks().nth(1).map_or(0, |(_, units)| units)
    };
    battle.until(500.0, |world| size(world) > 0);
    let before = size(battle.app.world());
    assert!(before > 0, "no attack");
    let home = battle.all(THEM, "CommandCenter")[0];
    let front = battle.place(home) * 0.6;
    for i in 0..10 {
        battle.unit(
            "Tank",
            THEM,
            front + at((i % 5) as f32 * 3.0 - 6.0, (i / 5) as f32 * 3.5),
        );
    }
    let more = battle.until(90.0, |world| size(world) >= before + 3);
    assert!(more.is_some(), "{before} went and nobody follows");
}

#[test]
fn an_attack_comes_home_when_the_base_is_in_danger() {
    let controllers = [Human, Ai(AiDifficulty::Hard)];
    let mut battle = Battle::start(duel("dust_basin", [Alliance, Demon], controllers));
    let is_out = |world: &World| {
        let director = world.resource::<AiDirector>();
        director
            .attacks()
            .nth(1)
            .is_some_and(|(_, units)| units > 0)
    };
    let start = battle.until(500.0, |world| is_out(world));
    assert!(start.is_some(), "no attack");
    let home = battle.all(THEM, "CommandCenter")[0];
    let home = battle.place(home);
    let behind = home + home.normalize() * 5.0;
    for i in 0..12 {
        battle.unit(
            "Tank",
            US,
            behind + at((i % 4) as f32 * 2.6, (i / 4) as f32 * 3.0),
        );
    }
    battle.run(3.0);
    assert!(!is_out(battle.app.world()), "the attack goes on");
}

#[test]
fn workers_run_from_a_tank() {
    let controllers = [Human, Ai(AiDifficulty::Hard)];
    let mut battle = Battle::start(duel("dust_basin", [Alliance, Demon], controllers));
    battle.run(20.0);
    let worker = battle.all(THEM, "Worker")[0];
    let place = battle.place(worker);
    let middle = -place.with_y(0.0).normalize();
    let tank = battle.unit("Tank", US, place + middle * 5.0);
    battle.run(4.0);
    let way = xz_distance(battle.place(worker), battle.place(tank));
    assert!(!battle.is_alive(worker) || way > 9.0, "{way} m");
}

/// Whoever is still finding their way about loses nobody before the first attack.
#[test]
fn a_scout_looks_and_does_not_fight() {
    for (map, level) in [
        ("dust_basin", AiDifficulty::Easy),
        ("canyon_pass", AiDifficulty::Easy),
        ("ring_valley", AiDifficulty::Easy),
        ("dust_basin", AiDifficulty::Normal),
        ("dust_basin", AiDifficulty::Hard),
    ] {
        let mut battle = Battle::start(duel(map, [Alliance, Demon], [Human, Ai(level)]));
        let own = ["CommandCenter", "Worker", "LightRifleInfantry"]
            .into_iter()
            .flat_map(|id| battle.all(US, id))
            .collect::<Vec<_>>();
        let before = own.iter().map(|it| battle.health(*it)).collect::<Vec<_>>();
        battle.run(level.skill().peace);
        for (thing, before) in own.into_iter().zip(before) {
            assert!(battle.is_alive(thing), "somebody died on {map}, {level:?}");
            let left = battle.health(thing) / before;
            assert!(left > 0.95, "{left} is left on {map}, {level:?}");
        }
    }
}

#[test]
fn an_easy_opponent_attacks_with_no_more_than_planned() {
    let controllers = [Human, Ai(AiDifficulty::Easy)];
    let mut battle = Battle::start(duel("dust_basin", [Alliance, Demon], controllers));
    let mut attack = None;
    let clock = battle.until(500.0, |world| {
        let mind = world.resource::<AiDirector>().minds.get(1);
        attack = mind.and_then(|mind| Some((mind.attack.as_ref()?.strength, mind.taste)));
        attack.is_some()
    });
    let (clock, (strength, taste)) = (clock.expect("an attack"), attack.unwrap());
    let skill = AiDifficulty::Easy.skill();
    let planned = skill.next_wave(&Mind { taste, ..default() });
    assert!(clock >= skill.peace, "after {clock} s");
    assert!(
        (planned..planned + 1500.0).contains(&strength),
        "{strength} instead of {planned}"
    );
}

#[test]
fn an_easy_opponent_fights_with_simple_means_in_the_first_eight_minutes() {
    let controllers = [Human, Ai(AiDifficulty::Easy)];
    let mut battle = Battle::start(duel("dust_basin", [Alliance, Demon], controllers));
    battle.run(480.0);
    assert!(battle.all(THEM, "AircraftFactory").is_empty());
    assert!(battle.all(THEM, "RadarUplink").is_empty());
}

/// The army that the first steps ask for, and one more unit every twenty seconds: that is enough
/// against Easy.
#[test]
fn a_first_company_beats_an_easy_opponent() {
    let controllers = [Human, Ai(AiDifficulty::Easy)];
    let mut battle = Battle::start(duel("dust_basin", [Alliance, Demon], controllers));
    let home = battle.all(US, "CommandCenter")[0];
    let front = battle.place(home) * 0.65;
    // It stands ready before the first attack comes.
    battle.run(280.0);
    let company = [
        ("Tank", 4),
        ("FlakHoverTank", 2),
        ("RocketInfantry", 5),
        ("LightRifleInfantry", 5),
    ];
    let company = company
        .into_iter()
        .flat_map(|(id, count)| std::iter::repeat_n(id, count));
    let mut army = company
        .enumerate()
        .map(|(i, id)| {
            let place = at((i % 4) as f32 * 3.0 - 4.5, (i / 4) as f32 * 3.0 - 4.5);
            battle.unit(id, US, front + place)
        })
        .collect::<Vec<_>>();
    let is_over = |world: &mut World| !world.resource::<MatchState>().is_running();
    for i in 0..30 {
        if battle.until(20.0, is_over).is_some() {
            break;
        }
        let kind = ["Tank", "RocketInfantry", "LightRifleInfantry"][i % 3];
        army.push(battle.unit(kind, US, front));
        army.retain(|unit| battle.is_alive(*unit));
        let world = battle.app.world_mut();
        let mut buildings = world.query::<(&Structure, &Team, &Transform)>();
        let theirs = buildings.iter(world).filter(|(_, team, _)| **team == THEM);
        let goal = theirs.max_by_key(|(building, ..)| building.id == "CommandCenter");
        let goal = goal.map(|(.., place)| place.translation);
        if let Some(goal) = goal.filter(|_| i >= 7 && i % 3 == 1) {
            battle.march(&army, goal);
        }
    }
    let state = battle.resource::<MatchState>();
    assert_eq!(
        state.phase,
        MatchPhase::HumanVictory,
        "at {} s",
        state.clock
    );
}

#[test]
fn an_army_that_cannot_grow_goes_as_it_is() {
    let skill = AiDifficulty::Hard.skill();
    let mind = Mind {
        waves: 5,
        ..default()
    };
    assert_eq!(skill.enough(&mind, 0.0), skill.next_wave(&mind));
    assert!(skill.enough(&mind, LONGEST_WAIT * 0.5) < skill.next_wave(&mind) * 0.6);
    assert_eq!(skill.enough(&mind, LONGEST_WAIT * 1.5), SMALLEST_WAVE);
    assert!(skill.enough(&mind, LONGEST_WAIT * 2.5) <= 1.0);
}

#[test]
fn opponents_differ_from_match_to_match() {
    let tastes = (0..40).map(|luck| Taste::new(luck, 1)).collect::<Vec<_>>();
    let spread = |numbers: Vec<f32>| {
        let (low, high) = numbers.iter().fold((f32::MAX, f32::MIN), |(low, high), n| {
            (low.min(*n), high.max(*n))
        });
        assert!(low >= 0.6 && high <= 1.4, "{low} to {high}");
        high - low
    };
    assert!(spread(tastes.iter().map(|taste| taste.patience).collect()) > 0.3);
    assert!(spread(tastes.iter().map(|taste| taste.liking("Tank")).collect()) > 0.5);
    let units = ["Tank", "RocketInfantry", "Helicopter", "ScoutRover"];
    assert!(spread(units.iter().map(|id| tastes[0].liking(id)).collect()) > 0.1);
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

/// Crystal that nobody needs lies at the door, but tanks are made of ore.
#[test]
fn workers_drive_to_far_ore_before_they_dig_crystal_for_nothing() {
    let controllers = [Human, Ai(AiDifficulty::Hard)];
    let setup = duel("highland_bastion", [Alliance, Demon], controllers);
    let mut battle = Battle::start(setup);
    let home = battle.all(THEM, "CommandCenter")[0];
    let home = battle.place(home);
    battle.economy(THEM).crystal = 5000;
    let world = battle.app.world_mut();
    let mut fields = world.query::<(&Transform, &mut ResourceNode)>();
    for (place, mut field) in fields.iter_mut(world) {
        let is_near = xz_distance(place.translation, home) < 26.0;
        if is_near && field.kind == ResourceKind::Ore {
            field.amount = 0;
        }
    }
    battle.run(30.0);
    let kinds = battle
        .all(THEM, "Worker")
        .into_iter()
        .filter_map(|worker| battle.get::<HarvestOrder>(worker)?.resource)
        .filter_map(|field| battle.get::<ResourceNode>(field))
        .map(|field| field.kind)
        .collect::<Vec<_>>();
    assert!(!kinds.is_empty(), "nobody digs");
    let ore = kinds.iter().filter(|kind| **kind == ResourceKind::Ore);
    assert!(ore.count() * 2 > kinds.len(), "{kinds:?}");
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
    let state = battle.resource::<MatchState>();
    assert_eq!(state.phase, MatchPhase::HumanVictory);
    assert_eq!(state.fate(THEM), Fate::Surrendered);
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
