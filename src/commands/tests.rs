use super::*;
use crate::SkirmishFaction::{Alliance, Demon};
use crate::testing::*;

fn train(producer: Entity, product: Id, count: usize) -> PlayerCommand {
    PlayerCommand::Train {
        producers: vec![producer],
        product,
        count,
    }
}

fn place(builders: &[Entity], structure: Id, place: Vec3) -> PlayerCommand {
    PlayerCommand::Place {
        builders: builders.to_vec(),
        structure,
        place,
        yaw: GATE_YAW,
    }
}

/// Our side with a barracks, power and money.
fn with_barracks() -> (Battle, Entity) {
    let mut battle = Battle::on_open_ground([Alliance, Demon]);
    battle.power_plants();
    let barracks = battle.building("Barracks", US, at(0.0, 0.0));
    battle.run(FRAME);
    (battle, barracks)
}

#[test]
fn a_team_moves_only_its_own_units() {
    let mut battle = Battle::on_open_ground([Alliance, Demon]);
    let tank = battle.unit("Tank", THEM, at(0.0, 0.0));
    let order = UnitQueuedOrder::Move(at(10.0, 0.0));
    battle.tell(
        US,
        PlayerCommand::Orders {
            orders: vec![(tank, order)],
            queue: false,
        },
    );
    assert!(battle.get::<MoveOrder>(tank).is_none());
}

#[test]
fn an_order_that_a_unit_cannot_carry_out_is_dropped() {
    let mut battle = Battle::on_open_ground([Alliance, Demon]);
    let tank = battle.unit("Tank", US, at(0.0, 0.0));
    let ore = battle.deposit(ResourceKind::Ore, at(5.0, 0.0));
    let state = HarvestState::MovingToResource;
    battle.order(tank, UnitQueuedOrder::Harvest { target: ore, state });
    assert!(battle.get::<HarvestOrder>(tank).is_none());
}

#[test]
fn training_is_paid_when_it_is_ordered_and_given_back_when_it_is_cancelled() {
    let (mut battle, barracks) = with_barracks();
    let before = battle.economy(US).ore;
    battle.tell(US, train(barracks, "LightRifleInfantry", 3));
    assert_eq!(battle.economy(US).ore, before - 3 * 120);
    battle.tell(
        US,
        PlayerCommand::CancelTraining {
            producer: barracks,
            index: 1,
        },
    );
    assert_eq!(battle.economy(US).ore, before - 2 * 120);
}

#[test]
fn a_queue_takes_five_and_then_says_so() {
    let (mut battle, barracks) = with_barracks();
    battle.tell(US, train(barracks, "LightRifleInfantry", 9));
    assert_eq!(
        battle.resource::<BuildQueue>().length(barracks),
        PRODUCTION_QUEUE_LIMIT
    );
    battle.tell(US, train(barracks, "LightRifleInfantry", 1));
    assert_eq!(battle.heard(US, Happening::Refused(Refusal::QueueFull)), 1);
}

#[test]
fn what_cannot_be_paid_is_refused() {
    let (mut battle, barracks) = with_barracks();
    battle.economy(US).ore = 100;
    battle.tell(US, train(barracks, "LightRifleInfantry", 1));
    assert_eq!(battle.heard(US, Happening::Refused(Refusal::NoOre)), 1);
    assert_eq!(battle.economy(US).ore, 100);
}

#[test]
fn units_of_a_higher_tier_need_their_building() {
    let mut battle = Battle::on_open_ground([Alliance, Demon]);
    battle.power_plants();
    let factory = battle.building("VehicleFactory", US, at(0.0, 0.0));
    battle.run(FRAME);
    battle.tell(US, train(factory, "RailgunTank", 1));
    assert_eq!(
        battle.heard(US, Happening::Refused(Refusal::NotAvailable)),
        1
    );
    battle.building("TechLab", US, at(-12.0, 0.0));
    battle.tell(US, train(factory, "RailgunTank", 1));
    assert_eq!(battle.resource::<BuildQueue>().length(factory), 1);
}

#[test]
fn a_faction_trains_only_its_own_units() {
    let mut battle = Battle::on_open_ground([Alliance, Demon]);
    let factory = battle.building("VehicleFactory", US, at(0.0, 0.0));
    battle.run(FRAME);
    battle.tell(US, train(factory, "FlameAssaultBuggy", 1));
    assert_eq!(battle.resource::<BuildQueue>().length(factory), 0);
}

#[test]
fn a_worker_goes_to_the_new_site_and_afterwards_back_to_its_ore() {
    let mut battle = Battle::on_open_ground([Alliance, Demon]);
    let ore = battle.deposit(ResourceKind::Ore, at(-30.0, -42.0));
    let worker = battle.unit("Worker", US, at(-34.0, -40.0));
    let state = HarvestState::MovingToResource;
    battle.order(worker, UnitQueuedOrder::Harvest { target: ore, state });
    battle.tell(US, place(&[], "PowerReactor", at(-34.0, -34.0)));
    assert!(battle.get::<ConstructOrder>(worker).is_some());
    let built = battle.until(40.0, |world| {
        world.query::<&UnderConstruction>().iter(world).count() == 0
    });
    assert!(built.is_some(), "the reactor is finished");
    battle.run(1.0);
    assert_eq!(
        battle.get::<HarvestOrder>(worker).unwrap().resource,
        Some(ore)
    );
}

#[test]
fn a_site_far_from_the_base_is_refused_without_a_charge() {
    let mut battle = Battle::on_open_ground([Alliance, Demon]);
    let worker = battle.unit("Worker", US, at(0.0, 0.0));
    let before = battle.economy(US).ore;
    battle.tell(US, place(&[worker], "PowerReactor", at(2.0, 6.0)));
    let why = Refusal::Site(SiteProblem::TooFarFromBase);
    assert_eq!(battle.heard(US, Happening::Refused(why)), 1);
    assert_eq!(battle.economy(US).ore, before);
}

#[test]
fn two_sites_of_the_same_moment_do_not_share_their_place() {
    let mut battle = Battle::on_open_ground([Alliance, Demon]);
    battle.unit("Worker", US, at(-36.0, -40.0));
    let command = place(&[], "PowerReactor", at(-34.0, -34.0));
    battle.app.world_mut().write_message(TeamCommand {
        team: US,
        command: command.clone(),
    });
    battle.tell(US, command);
    assert_eq!(battle.all(US, "PowerReactor").len(), 1);
}

#[test]
fn a_sold_building_gives_half_and_a_site_everything() {
    let (mut battle, barracks) = with_barracks();
    let before = battle.economy(US).ore;
    let sell = |building| PlayerCommand::Buildings {
        buildings: vec![building],
        action: BuildingAction::Sell,
    };
    battle.tell(US, sell(barracks));
    assert_eq!(battle.economy(US).ore, before + 225);
    assert!(!battle.is_alive(barracks));

    battle.unit("Worker", US, at(-36.0, -40.0));
    battle.tell(US, place(&[], "PowerReactor", at(-30.0, -38.0)));
    let site = battle
        .all(US, "PowerReactor")
        .into_iter()
        .find(|building| battle.get::<UnderConstruction>(*building).is_some())
        .unwrap();
    battle.tell(US, sell(site));
    assert_eq!(battle.economy(US).ore, before + 225);
}

#[test]
fn a_damaged_building_is_repaired_for_its_price() {
    let (mut battle, barracks) = with_barracks();
    battle
        .app
        .world_mut()
        .get_mut::<Health>(barracks)
        .unwrap()
        .current = 500.0;
    let before = battle.economy(US).ore;
    let repair = PlayerCommand::Buildings {
        buildings: vec![barracks],
        action: BuildingAction::Repair,
    };
    battle.tell(US, repair);
    assert!(battle.economy(US).ore < before);
    assert!(
        battle
            .until(60.0, |world| world.get::<Health>(barracks).unwrap().ratio()
                == 1.0)
            .is_some()
    );
}

#[test]
fn a_rally_point_is_kept_inside_the_map() {
    let (mut battle, barracks) = with_barracks();
    battle.tell(
        US,
        PlayerCommand::Rally {
            producers: vec![barracks],
            place: at(49.0, 0.0),
            target: None,
            mode: RallyMode::Move,
        },
    );
    assert_eq!(
        battle.get::<RallyPoint>(barracks).unwrap().target,
        Some(at(48.0, 0.0))
    );
}

#[test]
fn nonsense_from_outside_is_recognised() {
    let order = UnitQueuedOrder::<StableId>::Move(Vec3::NAN);
    assert!(
        !PlayerCommand::Orders {
            orders: vec![(StableId(1), order)],
            queue: false
        }
        .is_sound()
    );
    let units = vec![StableId(1); MOST_THINGS + 1];
    assert!(
        !PlayerCommand::Units {
            units,
            action: UnitAction::Stop
        }
        .is_sound()
    );
}
