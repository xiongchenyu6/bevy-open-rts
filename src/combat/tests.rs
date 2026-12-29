use bevy::ecs::system::RunSystemOnce;

use super::*;
use crate::SkirmishFaction::{Alliance, Chaos, Demon};
use crate::testing::*;

fn battle() -> Battle {
    Battle::on_open_ground([Alliance, Demon])
}

#[derive(Resource, Default)]
struct Seen {
    fired: Vec<(f32, Fired)>,
    struck: Vec<(f32, Struck)>,
}

/// Notes when shots are fired and when they hit.
fn watch(battle: &mut Battle) {
    battle.app.init_resource::<Seen>().add_systems(
        Last,
        |time: Res<Time>,
         mut fired: MessageReader<Fired>,
         mut struck: MessageReader<Struck>,
         mut seen: ResMut<Seen>| {
            let now = time.elapsed_secs();
            seen.fired
                .extend(fired.read().map(|shot| (now, shot.clone())));
            seen.struck
                .extend(struck.read().map(|hit| (now, hit.clone())));
        },
    );
}

#[test]
fn damage_comes_when_the_shell_arrives() {
    let mut battle = battle();
    watch(&mut battle);
    let _tank = battle.unit("Tank", US, at(0.0, 0.0));
    let target = battle.unit("Tank", THEM, at(6.5, 0.0));
    battle.app.world_mut().entity_mut(target).remove::<Weapon>();
    let full = battle.health(target);
    battle
        .until(5.0, |world| !world.resource::<Seen>().fired.is_empty())
        .expect("a shot");
    assert_eq!(
        battle.health(target),
        full,
        "nothing happens before the shell arrives"
    );
    battle
        .until(2.0, |world| !world.resource::<Seen>().struck.is_empty())
        .expect("a hit");
    assert!(battle.health(target) < full);
    let seen = battle.resource::<Seen>();
    let flight = seen.struck[0].0 - seen.fired[0].0;
    assert!(
        (flight - seen.fired[0].1.flight).abs() < 2.0 * FRAME,
        "it flew for {flight} s"
    );
}

#[test]
fn a_gun_turns_before_it_fires() {
    let mut battle = battle();
    watch(&mut battle);
    let tank = battle.unit("Tank", US, at(0.0, 0.0));
    let side = {
        let aim = battle.get::<Aim>(tank).unwrap().direction;
        Vec3::new(-aim.x, 0.0, -aim.y)
    };
    let enemy = battle.unit("Tank", THEM, side * 6.0);
    battle.app.world_mut().entity_mut(enemy).remove::<Weapon>();
    let seconds = battle
        .until(8.0, |world| !world.resource::<Seen>().fired.is_empty())
        .unwrap();
    let half_turn = std::f32::consts::PI / TURRET_TURN_RATE;
    assert!(seconds > half_turn * 0.8, "fired after {seconds} s");
    let to = battle.resource::<Seen>().fired[0].1.to;
    let aim = battle.get::<Aim>(tank).unwrap().direction;
    assert!(aim.angle_to(to.xz().normalize()).abs() < 0.2);
}

#[test]
fn guns_reach_only_what_they_are_made_for() {
    let mut battle = battle();
    let flak = battle.unit("FlakHoverTank", US, at(0.0, 0.0));
    let tank = battle.unit("Tank", THEM, at(5.0, 0.0));
    battle.app.world_mut().entity_mut(tank).remove::<Weapon>();
    let helicopter = battle.unit("BomberVTOL", THEM, at(-5.0, 0.0));
    battle
        .app
        .world_mut()
        .entity_mut(helicopter)
        .remove::<Weapon>();
    let full = battle.health(tank);
    battle.run(8.0);
    assert_eq!(battle.health(tank), full);
    assert!(battle.health(helicopter) < 420.0);
    assert!(battle.is_alive(flak));
}

#[test]
fn a_blast_hurts_less_at_its_rim_and_never_friends() {
    let mut battle = battle();
    let mortar = battle.unit("SiegeArtilleryVehicle", US, at(0.0, 0.0));
    let hit = battle.unit("Tank", THEM, at(12.0, 0.0));
    let near = battle.unit("Tank", THEM, at(12.0, 3.0));
    let friend = battle.unit("LightRifleInfantry", US, at(12.0, -1.6));
    for body in [hit, near, friend] {
        battle.app.world_mut().entity_mut(body).remove::<Weapon>();
    }
    battle.order(mortar, UnitQueuedOrder::Attack(hit));
    battle.run(7.0);
    let lost = |battle: &Battle, thing| {
        let health = battle.get::<Health>(thing).unwrap();
        health.max - health.current
    };
    assert!(lost(&battle, hit) > 100.0);
    assert!(lost(&battle, near) > 0.0 && lost(&battle, near) < lost(&battle, hit) * 0.6);
    assert_eq!(lost(&battle, friend), 0.0);
}

#[test]
fn a_mortar_shell_misses_who_drives_away() {
    let mut battle = battle();
    watch(&mut battle);
    let mortar = battle.unit("SiegeArtilleryVehicle", US, at(0.0, 0.0));
    let scout = battle.unit("ScoutRover", THEM, at(12.0, 0.0));
    battle.app.world_mut().entity_mut(scout).remove::<Weapon>();
    battle.order(mortar, UnitQueuedOrder::Attack(scout));
    battle
        .until(8.0, |world| !world.resource::<Seen>().fired.is_empty())
        .unwrap();
    battle.order(scout, UnitQueuedOrder::Move(at(12.0, 12.0)));
    battle
        .until(3.0, |world| !world.resource::<Seen>().struck.is_empty())
        .unwrap();
    assert_eq!(battle.health(scout), 170.0);
}

#[test]
fn a_rocket_follows_who_drives_away() {
    let mut battle = battle();
    watch(&mut battle);
    battle.unit("RocketInfantry", US, at(0.0, 0.0));
    let scout = battle.unit("ScoutRover", THEM, at(7.0, 0.0));
    battle.app.world_mut().entity_mut(scout).remove::<Weapon>();
    battle
        .until(8.0, |world| !world.resource::<Seen>().fired.is_empty())
        .unwrap();
    battle.order(scout, UnitQueuedOrder::Move(at(7.0, 12.0)));
    battle
        .until(3.0, |world| !world.resource::<Seen>().struck.is_empty())
        .unwrap();
    assert!(battle.health(scout) < 170.0);
}

/// A flat rock, about 4 m wide and 16 m long, in the middle of the open ground. Roads beside it
/// keep its long sides from swinging out.
fn raise_rock(battle: &mut Battle) {
    let corners = [(-2.0, -8.0), (2.0, -8.0), (2.0, 8.0), (-2.0, 8.0)];
    let road = |x: f32| path(0.9, &[(x, -9.0), (x, 9.0)]);
    let field = TerrainField::new(Box::leak(Box::new(TerrainSpec {
        half: Vec2::splat(48.0),
        high: vec![(2, poly(&corners))],
        rocks: vec![poly(&corners)],
        roads: vec![road(-3.8), road(3.8)],
        ..default()
    })));
    battle.app.insert_resource(field);
    battle.run(FRAME);
}

#[test]
fn nobody_shoots_through_a_cliff_but_goes_around_it() {
    let mut battle = battle();
    raise_rock(&mut battle);
    let soldier = battle.unit("RocketInfantry", US, at(-4.8, 0.0));
    let target = battle.unit("Tank", THEM, at(5.4, 0.0));
    battle.app.world_mut().entity_mut(target).remove::<Weapon>();
    let mut weapon = battle.app.world_mut().get_mut::<Weapon>(soldier).unwrap();
    weapon.range = 12.0;
    let full = battle.health(target);
    battle.run(8.0);
    assert_eq!(battle.health(target), full, "through the rock");
    battle.order(soldier, UnitQueuedOrder::Attack(target));
    battle
        .until(20.0, |world| {
            world.get::<Health>(target).unwrap().current < full
        })
        .expect("a hit from the other side");
    let place = battle.place(soldier);
    assert!(place.z.abs() > 6.0 || place.x > 0.0, "{place}");
}

#[test]
fn howitzers_fire_over_a_cliff_at_what_somebody_else_sees() {
    let mut battle = battle();
    raise_rock(&mut battle);
    watch(&mut battle);
    battle.unit("SiegeArtilleryVehicle", US, at(-7.0, 0.0));
    let target = battle.unit("Tank", THEM, at(5.4, 0.0));
    battle.app.world_mut().entity_mut(target).remove::<Weapon>();
    battle.run(8.0);
    assert!(battle.resource::<Seen>().fired.is_empty(), "blindly");
    let scout = battle.unit("ScoutRover", US, at(5.4, 9.0));
    battle.app.world_mut().entity_mut(scout).remove::<Weapon>();
    battle.run(8.0);
    assert!(!battle.resource::<Seen>().fired.is_empty());
}

#[test]
fn what_is_behind_a_cliff_is_not_seen() {
    let mut battle = battle();
    raise_rock(&mut battle);
    let hidden = battle.unit("Worker", THEM, at(5.0, 0.0));
    let is_seen = |battle: &Battle| battle.get::<VisibilityState>(hidden).unwrap().visible;
    battle.unit("Worker", US, at(-4.8, 0.0));
    battle.run(0.2);
    assert!(!is_seen(&battle));
    battle.unit("Helicopter", US, at(-6.0, 0.0));
    battle.run(0.2);
    assert!(is_seen(&battle), "from the air");
}

#[test]
fn who_picks_a_fight_comes_back_to_the_post() {
    let mut battle = battle();
    let tank = battle.unit("Tank", US, at(0.0, 0.0));
    let bait = battle.unit("ScoutRover", THEM, at(8.0, 0.0));
    battle.app.world_mut().entity_mut(bait).remove::<Weapon>();
    battle.run(0.7);
    battle.order(bait, UnitQueuedOrder::Move(at(40.0, 0.0)));
    battle.run(20.0);
    assert!(xz_distance(battle.place(tank), at(0.0, 0.0)) < 1.5);
}

#[test]
fn idle_units_help_friends_who_are_attacked_close_by() {
    let mut battle = battle();
    let bait = battle.building("Barracks", US, at(0.0, 0.0));
    let [helper, holder, far] = [(-14.0, 0.0), (-14.0, 4.0), (-28.0, 0.0)].map(|(x, z)| {
        let tank = battle.unit("Tank", US, at(x, z));
        (tank, at(x, z))
    });
    battle.unit("Tank", US, at(-14.0, -4.0));
    let mut hold = battle.app.world_mut().get_mut::<HoldPosition>(holder.0);
    hold.as_mut().unwrap().enabled = true;
    let raider = battle.unit("Tank", THEM, at(8.0, 0.0));
    let whole = battle.health(bait);
    battle.run(8.0);
    assert!(battle.health(bait) < whole);
    let way = |battle: &Battle, (tank, post)| xz_distance(battle.place(tank), post);
    assert!(way(&battle, helper) > 4.0, "it goes there");
    assert!(way(&battle, holder) < 0.5, "it was told to stay");
    assert!(way(&battle, far) < 0.5, "it hears nothing");
    battle
        .until(40.0, |world| world.get::<Health>(raider).is_none())
        .expect("the raider falls");
    battle.run(12.0);
    assert!(way(&battle, helper) < 2.5, "it comes back");
}

#[test]
fn everybody_shoots_back() {
    for id in ["LightRifleInfantry", "RocketInfantry", "Tank", "ScoutRover"] {
        let mut battle = battle();
        battle.unit(id, US, at(0.0, 0.0));
        let enemy = battle.building("Barracks", THEM, at(6.5, 0.0));
        battle.run(6.0);
        assert!(battle.health(enemy) < 1000.0, "{id} does nothing");
    }
}

#[test]
fn the_dead_are_told_once_and_counted() {
    let mut battle = battle();
    battle.unit("Tank", US, at(0.0, 0.0));
    let soldier = battle.unit("LightRifleInfantry", THEM, at(4.0, 0.0));
    battle
        .until(20.0, |world| world.get::<Health>(soldier).is_none())
        .expect("it falls");
    battle.run(1.0);
    assert_eq!(battle.heard(THEM, Happening::UnitLost), 1);
    let tallies = &battle.resource::<MatchState>().tallies;
    assert_eq!((tallies[0].units_destroyed, tallies[1].units_lost), (1, 1));
}

#[test]
fn an_attack_is_reported_once_until_it_pauses() {
    let mut battle = battle();
    battle.unit("LightRifleInfantry", THEM, at(0.0, 0.0));
    battle.building("Barracks", US, at(6.0, 0.0));
    battle.run(8.0);
    assert_eq!(battle.heard(US, Happening::UnderAttack(Attacked::Base)), 1);
}

#[test]
fn enough_kills_make_a_veteran() {
    let mut battle = battle();
    let tank = battle.unit("Tank", US, at(0.0, 0.0));
    let plain = battle.get::<Weapon>(tank).unwrap().damage;
    for _ in 0..kills_for_rank(1) {
        let victim = battle.unit("LightRifleInfantry", THEM, at(5.0, 0.0));
        battle.app.world_mut().entity_mut(victim).remove::<Weapon>();
        battle
            .app
            .world_mut()
            .get_mut::<Health>(victim)
            .unwrap()
            .current = 1.0;
        battle
            .until(20.0, |world| world.get::<Health>(victim).is_none())
            .unwrap();
    }
    battle.run(FRAME);
    assert_eq!(battle.get::<Veterancy>(tank).unwrap().rank, 1);
    assert!(battle.get::<Weapon>(tank).unwrap().damage > plain);
}

#[test]
fn bombs_fall_on_what_is_below() {
    let mut battle = Battle::on_open_ground([Demon, Alliance]);
    let bomber = battle.unit("BomberVTOL", US, at(-12.0, 0.0));
    let target = battle.building("Barracks", THEM, at(0.0, 0.0));
    battle.order(bomber, UnitQueuedOrder::Attack(target));
    battle.run(12.0);
    assert!(battle.health(target) < 700.0, "{}", battle.health(target));
}

#[test]
fn a_chaos_shield_is_eaten_first_and_grows_back() {
    let mut battle = Battle::on_open_ground([Chaos, Alliance]);
    let tank = battle.unit("Tank", US, at(0.0, 0.0));
    battle.run(0.2);
    let shield = battle.get::<FactionShield>(tank).expect("a shield").current;
    let strike = move |mut victims: Victims| victims.hurt(tank, shield * 0.5, THEM, None);
    let surface = battle.app.world_mut().run_system_once(strike).unwrap();
    assert_eq!(surface, Some(Surface::Shield));
    assert_eq!(battle.health(tank), 420.0);
    battle.run(20.0);
    assert!(battle.get::<FactionShield>(tank).unwrap().current > shield * 0.95);
}

#[test]
fn big_guns_are_silent_without_power() {
    let mut battle = battle();
    let tower = battle.building("LanceBeamDefenseTower", US, at(0.0, 0.0));
    battle.building("AntiGroundTurret", US, at(0.0, 4.0));
    let enemy = battle.building("Barracks", THEM, at(9.0, 0.0));
    battle.run(4.0);
    let small_gun_only = 1000.0 - battle.health(enemy);
    assert!(small_gun_only < 120.0, "{small_gun_only}");
    battle.power_plants();
    battle.run(4.0);
    assert!(1000.0 - battle.health(enemy) > small_gun_only * 2.0);
    assert!(battle.is_alive(tower));
}
