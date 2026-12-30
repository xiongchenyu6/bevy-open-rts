use bevy::ecs::system::RunSystemOnce;

use super::*;
use crate::SkirmishFaction::{Alliance, Demon};
use crate::testing::*;

fn train(battle: &mut Battle, producer: Entity, product: Id, count: usize) {
    battle.tell(
        US,
        PlayerCommand::Train {
            producers: vec![producer],
            product,
            count,
        },
    );
}

fn with(id: Id) -> (Battle, Entity) {
    let mut battle = Battle::on_open_ground([Alliance, Demon]);
    battle.power_plants();
    let producer = battle.building(id, US, at(0.0, 0.0));
    battle.run(FRAME);
    (battle, producer)
}

#[test]
fn training_takes_as_long_as_the_price_list_says() {
    let (mut battle, barracks) = with("Barracks");
    train(&mut battle, barracks, "LightRifleInfantry", 1);
    let seconds = battle
        .until(20.0, |world| {
            world.query::<&Unit>().iter(world).count() == 1
        })
        .expect("a soldier");
    assert!((seconds - 5.0).abs() < 0.2, "took {seconds}");
}

#[test]
fn computer_players_keep_the_way_to_the_ore_open() {
    let mut battle = Battle::on_open_ground([Alliance, Demon]);
    battle.building("CommandCenter", US, at(0.0, 0.0));
    for z in [-3.0, 0.0, 3.0] {
        battle.deposit(ResourceKind::Ore, at(9.5, z));
    }
    battle.run(FRAME);
    let plant = registry::entity("PowerReactor").unwrap();
    let find = move |sites: BuildingSites| sites.find(US, plant, at(6.0, 0.0), GATE_YAW, LANE_M);
    let world = battle.app.world_mut();
    let site = world.run_system_once(find).unwrap().expect("a site");
    assert!(site.x < 0.0 || site.z.abs() > 4.0, "{site}");
}

/// A factory whose gate opens into a yard between other buildings: the last way out stays open.
#[test]
fn nobody_can_be_walled_in() {
    let (mut battle, _) = with("VehicleFactory");
    for z in [2.0, 6.0, 10.0] {
        battle.building("Barracks", US, at(-5.0, z));
        battle.building("Barracks", US, at(5.0, z));
    }
    battle.run(FRAME);
    let answer = |battle: &mut Battle, id: Id, place: Vec3| {
        let check = move |sites: BuildingSites, economies: Res<Economies>| {
            let def = registry::entity(id).unwrap();
            sites.check(US, Alliance, def, place, GATE_YAW, &economies)
        };
        battle.app.world_mut().run_system_once(check).unwrap()
    };
    let (in_the_exit, beyond) = (at(0.0, 10.5), at(0.0, 17.0));
    assert_eq!(answer(&mut battle, "PowerReactor", beyond), Ok(()));
    let refusal = answer(&mut battle, "PowerReactor", in_the_exit);
    assert_eq!(refusal, Err(SiteProblem::WallsIn));
}

#[test]
fn low_power_slows_training_down() {
    let mut battle = Battle::on_open_ground([Alliance, Demon]);
    let factory = battle.building("VehicleFactory", US, at(0.0, 0.0));
    battle.building("Barracks", US, at(-12.0, 0.0));
    battle.run(FRAME);
    assert!(battle.economy(US).low_power());
    train(&mut battle, factory, "Tank", 1);
    let seconds = battle
        .until(60.0, |world| {
            world.query::<&Unit>().iter(world).count() == 1
        })
        .expect("a tank");
    let expected = 13.0 / LOW_POWER_PRODUCTION_SPEED_MULTIPLIER;
    assert!(
        (seconds - expected).abs() < 0.3,
        "took {seconds}, expected {expected}"
    );
}

#[test]
fn a_company_leaves_through_the_gate_and_gathers_without_overlap() {
    let (mut battle, factory) = with("VehicleFactory");
    train(&mut battle, factory, "Tank", 5);
    battle.tell(
        US,
        PlayerCommand::Rally {
            producers: vec![factory],
            place: at(6.0, 14.0),
            target: None,
            mode: RallyMode::Move,
        },
    );
    let radius = registry::entity("VehicleFactory").unwrap().radius;
    let tank = registry::entity("Tank").unwrap().radius;
    for _ in 0..(85.0 / FRAME) as usize {
        battle.app.update();
        for unit in battle.all(US, "Tank") {
            let is_in_gate = battle.get::<LeavingGate>(unit).is_some();
            let gap = xz_distance(battle.place(unit), at(0.0, 0.0)) - radius - tank;
            assert!(
                is_in_gate || gap > -0.1,
                "a tank stands {gap} m inside its factory"
            );
        }
    }
    let tanks = battle.all(US, "Tank");
    assert_eq!(tanks.len(), 5);
    for (i, a) in tanks.iter().enumerate() {
        let places = tanks
            .iter()
            .map(|tank| battle.place(*tank))
            .collect::<Vec<_>>();
        assert!(
            xz_distance(places[i], at(6.0, 14.0)) < 6.0,
            "they stand at {places:.1?}"
        );
        for b in &tanks[i + 1..] {
            assert!(xz_distance(battle.place(*a), battle.place(*b)) > tank * 1.9);
        }
    }
}

#[test]
fn a_squad_does_not_wait_in_a_lump() {
    let (mut battle, barracks) = with("Barracks");
    for _ in 0..2 {
        train(&mut battle, barracks, "LightRifleInfantry", 5);
        battle.run(40.0);
    }
    let squad = battle.all(US, "LightRifleInfantry");
    assert_eq!(squad.len(), 10);
    for (i, a) in squad.iter().enumerate() {
        for b in &squad[i + 1..] {
            let apart = xz_distance(battle.place(*a), battle.place(*b));
            assert!(apart > 0.95, "two of them stand {apart} m apart");
        }
    }
}

#[test]
fn an_aircraft_ends_up_in_the_air() {
    let (mut battle, field) = with("AircraftFactory");
    train(&mut battle, field, "Helicopter", 1);
    battle.run(20.0);
    let helicopter = battle.all(US, "Helicopter")[0];
    assert!(battle.place(helicopter).y > 2.5);
}

#[test]
fn a_new_worker_starts_to_dig_by_itself() {
    let mut battle = Battle::on_open_ground([Alliance, Demon]);
    let ore = battle.deposit(ResourceKind::Ore, at(-30.0, -36.0));
    let home = battle.all(US, "CommandCenter")[0];
    train(&mut battle, home, "Worker", 1);
    battle.run(16.0);
    let worker = battle.all(US, "Worker")[0];
    assert_eq!(
        battle.get::<HarvestOrder>(worker).unwrap().resource,
        Some(ore)
    );
}

#[test]
fn a_rally_point_on_ore_makes_workers_dig_there() {
    let mut battle = Battle::on_open_ground([Alliance, Demon]);
    battle.deposit(ResourceKind::Ore, at(-36.0, -34.0));
    let far = battle.deposit(ResourceKind::Crystal, at(-24.0, -36.0));
    let home = battle.all(US, "CommandCenter")[0];
    battle.tell(
        US,
        PlayerCommand::Rally {
            producers: vec![home],
            place: at(-24.0, -36.0),
            target: Some(far),
            mode: RallyMode::Move,
        },
    );
    train(&mut battle, home, "Worker", 1);
    battle.run(16.0);
    let worker = battle.all(US, "Worker")[0];
    assert_eq!(
        battle.get::<HarvestOrder>(worker).unwrap().resource,
        Some(far)
    );
}

#[test]
fn jobs_of_a_lost_building_are_paid_back() {
    let (mut battle, barracks) = with("Barracks");
    let before = battle.economy(US).ore;
    train(&mut battle, barracks, "LightRifleInfantry", 4);
    battle
        .app
        .world_mut()
        .get_mut::<Health>(barracks)
        .unwrap()
        .current = 0.0;
    battle.run(0.2);
    assert_eq!(battle.economy(US).ore, before);
    assert!(battle.resource::<BuildQueue>().0.is_empty());
}

#[test]
fn two_workers_build_faster_than_one() {
    let seconds = |workers: usize| {
        let mut battle = Battle::on_open_ground([Alliance, Demon]);
        let builders = (0..workers)
            .map(|i| battle.unit("Worker", US, at(-36.0 + i as f32 * 2.5, -36.5)))
            .collect::<Vec<_>>();
        battle.tell(
            US,
            PlayerCommand::Place {
                builders,
                structure: "Barracks",
                place: at(-35.0, -32.0),
                yaw: GATE_YAW,
            },
        );
        battle
            .until(40.0, |world| {
                world.query::<&UnderConstruction>().iter(world).count() == 0
            })
            .expect("the barracks")
    };
    let (alone, together) = (seconds(1), seconds(2));
    assert!(together < alone * 0.8, "{together} s against {alone} s");
}

#[test]
fn a_refinery_brings_a_worker_and_both_dig() {
    let mut battle = Battle::on_open_ground([Alliance, Demon]);
    battle.deposit(ResourceKind::Ore, at(-24.0, -36.0));
    battle.unit("Worker", US, at(-36.0, -36.0));
    battle.tell(
        US,
        PlayerCommand::Place {
            builders: Vec::new(),
            structure: "Refinery",
            place: at(-32.0, -36.0),
            yaw: GATE_YAW,
        },
    );
    battle.run(25.0);
    let digging = battle
        .all(US, "Worker")
        .into_iter()
        .filter(|worker| battle.get::<HarvestOrder>(*worker).is_some())
        .count();
    assert_eq!(digging, 2, "the new one and the builder");
}

#[test]
fn builders_go_back_to_what_they_gathered() {
    let mut battle = Battle::on_open_ground([Alliance, Demon]);
    battle.deposit(ResourceKind::Ore, at(-28.0, -36.0));
    let crystal = battle.deposit(ResourceKind::Crystal, at(-26.0, -44.0));
    let worker = battle.unit("Worker", US, at(-28.0, -44.0));
    let state = HarvestState::MovingToResource;
    let target = crystal;
    battle.order(worker, UnitQueuedOrder::Harvest { target, state });
    battle.run(3.0);
    for x in [-34.0, -28.0] {
        battle.tell(
            US,
            PlayerCommand::Place {
                builders: if x < -30.0 { vec![worker] } else { Vec::new() },
                structure: "PowerReactor",
                place: at(x, -33.0),
                yaw: GATE_YAW,
            },
        );
    }
    battle
        .until(60.0, |world| {
            world.query::<&UnderConstruction>().iter(world).count() == 0
        })
        .expect("both buildings, one after the other");
    battle.run(0.2);
    assert_eq!(
        battle.get::<HarvestOrder>(worker).unwrap().resource,
        Some(crystal)
    );
}

#[test]
fn a_gate_is_kept_free() {
    let (mut battle, factory) = with("VehicleFactory");
    battle.unit("Worker", US, at(-8.0, 0.0));
    battle.tell(
        US,
        PlayerCommand::Place {
            builders: Vec::new(),
            structure: "PowerReactor",
            place: at(0.0, 5.0),
            yaw: GATE_YAW,
        },
    );
    assert!(battle.is_alive(factory));
    let why = Refusal::Site(SiteProblem::GateBlocked);
    assert_eq!(battle.heard(US, Happening::Refused(why)), 1);
}

#[test]
fn nobody_is_walled_in_by_a_new_building() {
    let mut battle = Battle::on_open_ground([Alliance, Demon]);
    let soldier = battle.unit("LightRifleInfantry", US, at(-34.0, -34.0));
    battle.building("Barracks", US, at(-34.0, -34.0));
    battle.run(4.0);
    assert!(xz_distance(battle.place(soldier), at(-34.0, -34.0)) > 2.0);
}
