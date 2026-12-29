use bevy::ecs::system::RunSystemOnce;

use super::*;
use crate::SkirmishFaction::{Alliance, Chaos, Demon};
use crate::testing::*;

fn battle() -> Battle {
    Battle::on_open_ground([Alliance, Demon])
}

#[test]
fn queued_moves_are_done_one_after_the_other() {
    let mut battle = battle();
    let scout = battle.unit("ScoutRover", US, at(0.0, 0.0));
    let stops = [at(8.0, 0.0), at(8.0, 8.0), at(0.0, 8.0)];
    battle.order(scout, UnitQueuedOrder::Move(stops[0]));
    battle.then(scout, UnitQueuedOrder::Move(stops[1]));
    battle.then(scout, UnitQueuedOrder::Move(stops[2]));
    let mut visited = 0;
    for _ in 0..(20.0 / FRAME) as usize {
        battle.app.update();
        if visited < 3 && xz_distance(battle.place(scout), stops[visited]) < 0.6 {
            visited += 1;
        }
    }
    assert_eq!(visited, 3);
    assert!(battle.get::<OrderQueue>(scout).is_none());
}

#[test]
fn a_new_order_forgets_the_queue() {
    let mut battle = battle();
    let scout = battle.unit("ScoutRover", US, at(0.0, 0.0));
    battle.order(scout, UnitQueuedOrder::Move(at(20.0, 0.0)));
    battle.then(scout, UnitQueuedOrder::Move(at(20.0, 20.0)));
    battle.order(scout, UnitQueuedOrder::Move(at(-6.0, 0.0)));
    battle.run(8.0);
    assert!(xz_distance(battle.place(scout), at(-6.0, 0.0)) < 0.5);
}

#[test]
fn a_march_stops_to_fight_and_then_goes_on() {
    let mut battle = battle();
    let tank = battle.unit("Tank", US, at(-15.0, 0.0));
    let soldier = battle.unit("LightRifleInfantry", THEM, at(0.0, 2.0));
    battle.order(tank, UnitQueuedOrder::AttackMove(at(15.0, 0.0)));
    let killed = battle.until(30.0, |world| world.get::<Health>(soldier).is_none());
    assert!(killed.is_some(), "the soldier falls");
    assert!(battle.place(tank).x < 5.0, "the tank stopped for it");
    battle.run(15.0);
    assert!(xz_distance(battle.place(tank), at(15.0, 0.0)) < 2.5);
}

#[test]
fn a_plain_move_does_not_stop_for_enemies() {
    let mut battle = battle();
    let tank = battle.unit("Tank", US, at(-15.0, 0.0));
    battle.building("Barracks", THEM, at(0.0, 6.0));
    battle.order(tank, UnitQueuedOrder::Move(at(15.0, 0.0)));
    let seconds = battle
        .until(30.0, |world| world.get::<MoveOrder>(tank).is_none())
        .unwrap();
    assert!(xz_distance(battle.place(tank), at(15.0, 0.0)) < 0.5);
    assert!(seconds < 30.0 / 2.7 + 3.0, "took {seconds} s");
}

#[test]
fn a_patrol_turns_at_both_ends() {
    let mut battle = battle();
    let scout = battle.unit("ScoutRover", US, at(0.0, 0.0));
    let (origin, destination) = (at(0.0, 0.0), at(12.0, 0.0));
    battle.order(
        scout,
        UnitQueuedOrder::Patrol {
            origin,
            destination,
        },
    );
    let mut turns = 0;
    for _ in 0..(25.0 / FRAME) as usize {
        battle.app.update();
        let goal = if turns % 2 == 0 { destination } else { origin };
        if xz_distance(battle.place(scout), goal) < 2.2 {
            turns += 1;
        }
    }
    assert!(turns >= 4, "{turns} turns");
}

#[test]
fn an_escort_stays_with_its_friend() {
    let mut battle = battle();
    let leader = battle.unit("Tank", US, at(0.0, 0.0));
    let escort = battle.unit("LightRifleInfantry", US, at(-8.0, 0.0));
    battle.order(escort, UnitQueuedOrder::Follow(leader));
    battle.order(leader, UnitQueuedOrder::Move(at(12.0, 0.0)));
    battle.run(10.0);
    assert!(xz_distance(battle.place(escort), battle.place(leader)) < 4.5);
}

#[test]
fn soldiers_take_a_derrick_and_it_pays() {
    let mut battle = battle();
    let derrick = battle.building("TechOilDerrick", Team::Neutral, at(0.0, 0.0));
    let soldier = battle.unit("LightRifleInfantry", US, at(-5.0, 0.0));
    let before = battle.economy(US).ore;
    battle.order(soldier, UnitQueuedOrder::Capture(derrick));
    battle.run(12.0);
    assert_eq!(battle.get::<Team>(derrick), Some(&US));
    let bonus = registry::entity("TechOilDerrick")
        .unwrap()
        .capture_bonus_ore;
    assert!(battle.economy(US).ore >= before + bonus);
    let after = battle.economy(US).ore;
    battle.run(7.0);
    assert!(battle.economy(US).ore > after);
}

#[test]
fn soldiers_in_a_bunker_shoot_from_it() {
    let mut battle = battle();
    let bunker = battle.building("TechBunker", US, at(0.0, 0.0));
    let soldier = battle.unit("LightRifleInfantry", US, at(-4.0, 0.0));
    battle.order(soldier, UnitQueuedOrder::Garrison(bunker));
    battle.run(6.0);
    assert!(!battle.is_alive(soldier), "it is inside");
    assert_eq!(battle.get::<Garrison>(bunker).unwrap().count, 1);
    let enemy = battle.unit("LightRifleInfantry", THEM, at(6.0, 0.0));
    battle.run(10.0);
    assert!(!battle.is_alive(enemy));
}

#[test]
fn who_holds_a_position_does_not_run_after_enemies() {
    let mut battle = battle();
    let tank = battle.unit("Tank", US, at(0.0, 0.0));
    battle.tell(
        US,
        PlayerCommand::Units {
            units: vec![tank],
            action: UnitAction::Hold,
        },
    );
    battle.unit("ScoutRover", THEM, at(8.5, 0.0));
    battle.run(6.0);
    assert!(xz_distance(battle.place(tank), at(0.0, 0.0)) < 0.2);
}

#[test]
fn stop_ends_everything() {
    let mut battle = battle();
    let tank = battle.unit("Tank", US, at(0.0, 0.0));
    battle.order(tank, UnitQueuedOrder::Move(at(20.0, 0.0)));
    battle.then(tank, UnitQueuedOrder::Move(at(20.0, 20.0)));
    battle.run(1.0);
    battle.tell(
        US,
        PlayerCommand::Units {
            units: vec![tank],
            action: UnitAction::Stop,
        },
    );
    battle.run(1.0);
    let here = battle.place(tank);
    battle.run(2.0);
    assert!(xz_distance(battle.place(tank), here) < 0.05);
}

#[test]
fn a_scattered_group_takes_more_room() {
    let mut battle = battle();
    let units = (0..9)
        .map(|i| battle.unit("LightRifleInfantry", US, at((i % 3) as f32, (i / 3) as f32)))
        .collect::<Vec<_>>();
    battle.tell(
        US,
        PlayerCommand::Units {
            units: units.clone(),
            action: UnitAction::Scatter,
        },
    );
    battle.run(4.0);
    let width = |axis: fn(Vec3) -> f32| {
        let along = units.iter().map(|unit| axis(battle.place(*unit)));
        along.clone().fold(f32::MIN, f32::max) - along.fold(f32::MAX, f32::min)
    };
    assert!(width(|p| p.x) > 5.0 && width(|p| p.z) > 5.0);
}

#[test]
fn a_repair_crawler_mends_a_friend() {
    let mut battle = battle();
    let crawler = battle.unit("MobileRepairCrawler", US, at(0.0, 0.0));
    let tank = battle.unit("Tank", US, at(8.0, 0.0));
    battle
        .app
        .world_mut()
        .get_mut::<Health>(tank)
        .unwrap()
        .current = 200.0;
    battle.order(crawler, UnitQueuedOrder::Repair(tank));
    battle.run(20.0);
    assert!(battle.health(tank) > 380.0, "{}", battle.health(tank));
}

#[test]
fn an_army_gathers_while_it_marches() {
    let mut battle = battle();
    let army = [
        ("FlakHoverTank", -8.0),
        ("Tank", -14.0),
        ("LightRifleInfantry", -17.0),
        ("RocketInfantry", -12.0),
    ];
    let mut z = -7.5;
    let army = army.map(|(id, x)| {
        z += 3.0;
        battle.unit(id, US, at(x, z))
    });
    battle.march(&army, at(18.0, 0.0));
    battle.run(10.0);
    let places = army.map(|unit| battle.place(unit).x);
    let (first, last) = places
        .iter()
        .fold((f32::MIN, f32::MAX), |(a, b), x| (a.max(*x), b.min(*x)));
    assert!(last > 0.0, "the last one is still at {last}");
    assert!(first - last < 5.0, "they are {} m apart", first - last);
    battle.run(12.0);
    for unit in army {
        assert!(
            battle.place(unit).x > 16.0,
            "one stops at {}",
            battle.place(unit)
        );
    }
}

#[test]
fn who_cannot_shoot_at_the_enemy_waits_behind_the_others() {
    let mut battle = battle();
    let army = ["Tank", "FlakHoverTank", "Tank", "MobileRepairCrawler"];
    let mut z = -7.5;
    let army = army.map(|id| {
        z += 3.0;
        battle.unit(id, US, at(-14.0, z))
    });
    let enemy = battle.building("AntiAirTurret", THEM, at(6.0, 0.0));
    let mut enemy = battle.app.world_mut().entity_mut(enemy);
    enemy.insert(Health::new(9000.0));
    battle.march(&army, at(18.0, 0.0));
    battle.run(12.0);
    let line = battle.place(army[0]).x.min(battle.place(army[2]).x);
    for unit in [army[1], army[3]] {
        let x = battle.place(unit).x;
        assert!(x < line, "it stands at {x}, the tanks at {line}");
    }
}

#[test]
fn a_right_click_means_what_the_unit_can_do() {
    let mut battle = Battle::on_open_ground([Alliance, Chaos]);
    let ore = battle.deposit(ResourceKind::Ore, at(0.0, 0.0));
    let enemy = battle.building("Barracks", THEM, at(10.0, 0.0));
    battle.run(FRAME);
    let wants = |battle: &mut Battle, id: &str, target: Entity| {
        let unit = Unit::of(registry::entity(id).unwrap());
        let context = UnitOrderContext {
            force_move: false,
            attack_move: false,
            patrol: false,
            origin: Vec3::ZERO,
            destination: at(10.0, 0.0),
        };
        let decide = move |targets: OrderTargets| {
            desired_order_for_selected_unit(&unit, targets.choices(US, Some(target)), context)
        };
        battle.app.world_mut().run_system_once(decide).unwrap()
    };
    let digs = wants(&mut battle, "Worker", ore);
    assert!(
        matches!(digs, Some(UnitQueuedOrder::Harvest { .. })),
        "{digs:?}"
    );
    assert!(matches!(
        wants(&mut battle, "Tank", ore),
        Some(UnitQueuedOrder::Move(_))
    ));
    assert_eq!(
        wants(&mut battle, "Tank", enemy),
        Some(UnitQueuedOrder::Attack(enemy))
    );
    assert_eq!(
        wants(&mut battle, "LightRifleInfantry", enemy),
        Some(UnitQueuedOrder::Attack(enemy))
    );
    let derrick = battle.building("TechOilDerrick", THEM, at(-10.0, 0.0));
    battle.run(FRAME);
    assert_eq!(
        wants(&mut battle, "LightRifleInfantry", derrick),
        Some(UnitQueuedOrder::Capture(derrick))
    );
}
