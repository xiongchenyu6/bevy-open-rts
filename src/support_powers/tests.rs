use super::*;
use crate::SkirmishFaction::{Alliance, Chaos, Demon};
use crate::testing::*;

/// The building for a power stands, there is enough electricity and everything is charged.
fn charged(faction: SkirmishFaction, power: SupportPowerKind) -> Battle {
    let mut battle = Battle::on_open_ground([faction, Demon]);
    battle.power_plants();
    battle.building(power.definition().requirement, US, at(-30.0, -42.0));
    battle.run(0.2);
    battle
        .app
        .world_mut()
        .resource_mut::<SupportCooldowns>()
        .remaining[0] = [0.0; 9];
    battle
}

fn use_power(battle: &mut Battle, power: SupportPowerKind, target: Vec3) {
    battle.tell(US, PlayerCommand::Power { power, target });
}

#[test]
fn a_power_needs_its_building_and_its_charge() {
    let power = SupportPowerKind::EmpPulse;
    let mut battle = Battle::on_open_ground([Alliance, Demon]);
    battle.power_plants();
    let refused = Happening::Refused(Refusal::NotAvailable);
    use_power(&mut battle, power, at(0.0, 0.0));
    assert_eq!(battle.heard(US, refused), 1, "without a radar");
    battle.building("RadarUplink", US, at(-30.0, -42.0));
    battle.run(1.0);
    use_power(&mut battle, power, at(0.0, 0.0));
    assert_eq!(battle.heard(US, refused), 2, "not charged yet");
    battle.run(power.definition().charge);
    assert_eq!(battle.heard(US, Happening::PowerReady(power)), 1);
    use_power(&mut battle, power, at(0.0, 0.0));
    assert_eq!(battle.heard(US, Happening::PowerUsed(power)), 1);
    use_power(&mut battle, power, at(0.0, 0.0));
    assert_eq!(battle.heard(US, refused), 3, "it has to charge again");
}

#[test]
fn a_faction_has_only_its_own_powers() {
    let mut battle = charged(Demon, SupportPowerKind::EmpPulse);
    use_power(&mut battle, SupportPowerKind::EmpPulse, at(0.0, 0.0));
    assert_eq!(
        battle.heard(US, Happening::PowerUsed(SupportPowerKind::EmpPulse)),
        0
    );
}

#[test]
fn an_emp_pulse_stops_tanks_for_a_while() {
    let mut battle = charged(Alliance, SupportPowerKind::EmpPulse);
    let tank = battle.unit("Tank", THEM, at(0.0, 0.0));
    battle.order(tank, UnitQueuedOrder::Move(at(20.0, 0.0)));
    use_power(&mut battle, SupportPowerKind::EmpPulse, at(2.0, 0.0));
    battle.run(2.0);
    let here = battle.place(tank);
    battle.run(3.0);
    assert!(xz_distance(battle.place(tank), here) < 0.3);
    battle.run(12.0);
    assert!(
        xz_distance(battle.place(tank), here) > 3.0,
        "it drives on afterwards"
    );
}

#[test]
fn an_orbital_strike_burns_what_stands_in_it() {
    let mut battle = charged(Alliance, SupportPowerKind::OrbitalStrike);
    let hit = battle.building("Barracks", THEM, at(0.0, 0.0));
    let spared = battle.building("Barracks", THEM, at(12.0, 0.0));
    use_power(&mut battle, SupportPowerKind::OrbitalStrike, at(0.0, 0.0));
    battle.run(2.0);
    assert_eq!(battle.health(hit), 1000.0, "there is time to get away");
    battle.run(8.0);
    assert!(battle.health(hit) < 300.0, "{}", battle.health(hit));
    assert_eq!(battle.health(spared), 1000.0);
}

#[test]
fn a_repair_swarm_mends_friends() {
    let mut battle = charged(Alliance, SupportPowerKind::NaniteRepairSwarm);
    let tank = battle.unit("Tank", US, at(0.0, 0.0));
    battle
        .app
        .world_mut()
        .get_mut::<Health>(tank)
        .unwrap()
        .current = 100.0;
    use_power(
        &mut battle,
        SupportPowerKind::NaniteRepairSwarm,
        at(0.0, 0.0),
    );
    battle.run(8.0);
    assert!(battle.health(tank) > 280.0, "{}", battle.health(tank));
}

#[test]
fn war_drums_make_friends_faster() {
    let way = |drums: bool| {
        let mut battle = charged(Demon, SupportPowerKind::ChronoRelay);
        let tank = battle.unit("Tank", US, at(0.0, 0.0));
        if drums {
            use_power(&mut battle, SupportPowerKind::ChronoRelay, at(0.0, 0.0));
            battle.run(1.0);
        }
        battle.order(tank, UnitQueuedOrder::Move(at(35.0, 0.0)));
        battle.run(6.0);
        battle.place(tank).x
    };
    assert!(way(true) > way(false) * 1.25);
}

#[test]
fn a_shield_surge_takes_most_of_the_damage() {
    let lost = |surge: bool| {
        let mut battle = charged(Chaos, SupportPowerKind::ShieldOverdrive);
        let tank = battle.unit("Tank", US, at(0.0, 0.0));
        battle.app.world_mut().entity_mut(tank).remove::<Weapon>();
        if surge {
            use_power(&mut battle, SupportPowerKind::ShieldOverdrive, at(0.0, 0.0));
            battle.run(1.0);
        }
        battle.unit("Tank", THEM, at(5.0, 0.0));
        battle.run(8.0);
        420.0 - battle.health(tank)
    };
    assert!(lost(true) < lost(false) * 0.5);
}

#[test]
fn a_paradrop_brings_soldiers_from_a_taken_airport() {
    let mut battle = charged(Alliance, SupportPowerKind::Paradrop);
    use_power(&mut battle, SupportPowerKind::Paradrop, at(10.0, 10.0));
    battle.run(4.0);
    let landed = battle.all(US, "LightRifleInfantry");
    assert_eq!(landed.len(), 3);
    assert!(
        landed
            .iter()
            .all(|soldier| xz_distance(battle.place(*soldier), at(10.0, 10.0)) < 4.0)
    );
    assert_eq!(battle.all(US, "RocketInfantry").len(), 2);
}

#[test]
fn storms_and_rockets_hit_inside_their_circle() {
    for (faction, power) in [
        (Chaos, SupportPowerKind::WeatherStorm),
        (Demon, SupportPowerKind::StrategicMissile),
    ] {
        let mut battle = charged(faction, power);
        let hit = battle.building("Refinery", THEM, at(0.0, 0.0));
        let spared = battle.building("Refinery", THEM, at(12.0, 0.0));
        use_power(&mut battle, power, at(0.0, 0.0));
        battle.run(12.0);
        assert!(
            battle.health(hit) < 700.0,
            "{power:?}: {}",
            battle.health(hit)
        );
        assert_eq!(battle.health(spared), 1300.0, "{power:?}");
    }
}

#[test]
fn a_radar_sweep_shows_a_distant_place() {
    let mut battle = charged(Alliance, SupportPowerKind::RadarSweep);
    let enemy = battle.unit("Tank", THEM, at(20.0, 0.0));
    battle.run(1.0);
    assert!(!battle.get::<VisibilityState>(enemy).unwrap().visible);
    use_power(&mut battle, SupportPowerKind::RadarSweep, at(20.0, 0.0));
    battle.run(2.0);
    assert!(battle.get::<VisibilityState>(enemy).unwrap().visible);
    battle.run(14.0);
    assert!(!battle.get::<VisibilityState>(enemy).unwrap().visible);
}
