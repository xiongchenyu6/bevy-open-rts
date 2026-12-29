use super::*;
use crate::SkirmishFaction::{Alliance, Chaos};
use crate::testing::*;

/// A battle in which everything that can be going on is going on.
fn busy() -> Battle {
    let mut battle = Battle::on_open_ground([Alliance, Chaos]);
    battle.power_plants();
    let ore = battle.deposit(ResourceKind::Ore, at(-30.0, -36.0));
    let worker = battle.unit("Worker", US, at(-36.0, -38.0));
    let builder = battle.unit("Worker", US, at(-30.0, -30.0));
    let barracks = battle.building("Barracks", US, at(-20.0, -40.0));
    battle.building("RadarUplink", US, at(-14.0, -44.0));
    let tank = battle.unit("Tank", US, at(0.0, 0.0));
    let scout = battle.unit("ScoutRover", US, at(4.0, -10.0));
    battle.unit("Tank", THEM, at(6.0, 0.0));
    let derrick = battle.building("TechOilDerrick", Team::Neutral, at(-8.0, 8.0));
    let soldier = battle.unit("LightRifleInfantry", US, at(-10.5, 8.0));
    battle.run(FRAME);
    let state = HarvestState::MovingToResource;
    battle.order(worker, UnitQueuedOrder::Harvest { target: ore, state });
    battle.order(soldier, UnitQueuedOrder::Capture(derrick));
    let ends = (at(4.0, -10.0), at(20.0, -10.0));
    battle.order(
        scout,
        UnitQueuedOrder::Patrol {
            origin: ends.0,
            destination: ends.1,
        },
    );
    battle.order(tank, UnitQueuedOrder::AttackMove(at(20.0, 0.0)));
    battle.then(tank, UnitQueuedOrder::Move(at(20.0, 20.0)));
    battle.tell(
        US,
        PlayerCommand::Place {
            builders: vec![builder],
            structure: "PowerReactor",
            place: at(-26.0, -30.0),
            yaw: 1.0,
        },
    );
    battle.tell(
        US,
        PlayerCommand::Rally {
            producers: vec![barracks],
            place: at(-18.0, -30.0),
            target: Some(tank),
            mode: RallyMode::AttackMove,
        },
    );
    battle.tell(
        US,
        PlayerCommand::Train {
            producers: vec![barracks],
            product: "RocketInfantry",
            count: 2,
        },
    );
    battle.run(4.0);
    battle
}

/// Another match that shows the same battlefield.
fn copy_of(field: &Battlefield) -> Battle {
    let mut copy = Battle::on_open_ground([Alliance, Chaos]);
    put_battlefield(copy.app.world_mut(), field, None);
    copy
}

#[test]
fn a_battlefield_comes_back_as_it_was_written_down() {
    let mut battle = busy();
    let field = take_battlefield(battle.app.world_mut());
    let mut copy = copy_of(&field);
    let again = take_battlefield(copy.app.world_mut());
    for (before, after) in field.things.iter().zip(&again.things) {
        assert_eq!(before, after);
    }
    assert_eq!(field, again);
}

#[test]
fn the_copy_goes_on_like_the_original() {
    let mut battle = busy();
    let mut copy = copy_of(&take_battlefield(battle.app.world_mut()));
    battle.run(12.0);
    copy.run(12.0);
    let summary = |battle: &mut Battle| {
        let mut count = |team, id: &str| battle.all(team, id).len();
        let counts = [
            count(US, "RocketInfantry"),
            count(US, "PowerReactor"),
            count(US, "TechOilDerrick"),
        ];
        (counts, battle.economy(US).power_capacity)
    };
    assert_eq!(summary(&mut battle), summary(&mut copy));
}

#[test]
fn a_change_moves_what_is_there_already() {
    let mut battle = busy();
    let first = take_battlefield(battle.app.world_mut());
    let mut copy = copy_of(&first);
    let tank = copy.all(US, "Tank")[0];
    battle.run(0.1);
    let second = take_battlefield(battle.app.world_mut());
    put_battlefield(copy.app.world_mut(), &second, Some(&first));
    assert_eq!(copy.all(US, "Tank")[0], tank, "it is still the same entity");
    assert_eq!(copy.resource::<MatchState>().clock, second.clock);
}

#[test]
fn what_is_gone_goes_away_and_a_name_is_not_kept_by_something_else() {
    let mut battle = busy();
    let first = take_battlefield(battle.app.world_mut());
    let mut copy = copy_of(&first);
    let mut second = first.clone();
    second
        .things
        .retain(|thing| !matches!(thing.what, What::Unit("Tank")));
    let scout = second
        .things
        .iter()
        .position(|thing| matches!(thing.what, What::Unit("ScoutRover")));
    second.things[scout.unwrap()].what = What::Unit("RocketInfantry");
    second.things[scout.unwrap()].body.as_mut().unwrap().health = 70.0;
    put_battlefield(copy.app.world_mut(), &second, Some(&first));
    assert!(copy.all(US, "Tank").is_empty() && copy.all(THEM, "Tank").is_empty());
    assert!(copy.all(US, "ScoutRover").is_empty());
    assert_eq!(copy.all(US, "RocketInfantry").len(), 1);
}

#[test]
fn new_things_get_names_that_are_free() {
    let mut battle = busy();
    let field = take_battlefield(battle.app.world_mut());
    let mut copy = copy_of(&field);
    let fresh = copy.unit("Tank", US, at(30.0, 0.0));
    let name = *copy.get::<StableId>(fresh).unwrap();
    assert!(field.things.iter().all(|thing| thing.id != name));
}

#[test]
fn nonsense_is_recognised() {
    let mut battle = busy();
    let field = take_battlefield(battle.app.world_mut());
    assert!(field.is_sound());
    let with = |change: &dyn Fn(&mut Battlefield)| {
        let mut field = field.clone();
        change(&mut field);
        field
    };
    assert!(!with(&|field| field.clock = f32::NAN).is_sound());
    assert!(!with(&|field| field.things[0].place.x = f32::INFINITY).is_sound());
    assert!(!with(&|field| field.things[1].id = field.things[0].id).is_sound());
    assert!(!with(&|field| field.things[0].body = None).is_sound());
    assert!(!with(&|field| field.economies[0].ore = -5).is_sound());
}
