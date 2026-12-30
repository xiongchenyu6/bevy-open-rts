//! Every unit and building: its numbers, its price, what it needs, who has it, what it is called.
//!
//! Distances are metres, times seconds. Units that several factions share (`Tank`, `Worker`, ...)
//! have the same numbers everywhere; the passives in `factions.rs` make them differ.

use serde::{Deserialize, Serialize};

use crate::SkirmishFaction::{self, Alliance, Chaos, Demon};

/// Names an entry of [`ENTITY_DEFS`].
pub type Id = &'static str;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum EntityRole {
    Unit,
    Structure,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MoveDomain {
    Terrain,
    Air,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Cost {
    pub ore: i32,
    pub crystal: i32,
}

/// What a thing is made of; decides how much a weapon hurts it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Armour {
    Infantry,
    Light,
    Heavy,
    Structure,
    Air,
}

/// How a weapon reaches its target and what it looks like on the way.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum WeaponKind {
    /// Rifles and machine guns.
    Bullet,
    /// Tank guns: a flat, fast shell.
    Shell,
    /// Howitzers and mortars: a high arc, bursts on the ground.
    Mortar,
    /// Follows its target and leaves a trail.
    Rocket,
    /// A stream of burning fuel.
    Flame,
    /// Bursts next to aircraft.
    Flak,
    /// Hits at once along a bright line.
    Beam,
    /// Lightning.
    Arc,
    /// A glowing bolt of the Chaos.
    Bolt,
    /// Falls on what is below.
    Bomb,
    /// Has to touch its target.
    Drill,
}

impl WeaponKind {
    /// Share of the damage that goes through.
    pub fn against(self, armour: Armour) -> f32 {
        let [infantry, light, heavy, structure, air] = match self {
            Self::Bullet => [1.0, 0.6, 0.25, 0.2, 0.7],
            Self::Shell => [0.5, 1.0, 1.0, 0.7, 0.5],
            Self::Mortar => [1.1, 0.9, 0.65, 1.3, 0.5],
            Self::Rocket => [0.35, 1.0, 1.25, 0.9, 1.2],
            Self::Flame => [1.5, 0.8, 0.4, 1.2, 0.3],
            Self::Flak => [0.3, 0.4, 0.3, 0.2, 1.4],
            Self::Beam => [0.7, 1.0, 1.1, 0.8, 1.0],
            Self::Arc => [1.2, 1.1, 0.7, 0.7, 0.8],
            Self::Bolt => [0.8, 1.0, 0.9, 0.7, 0.9],
            Self::Bomb => [1.1, 1.0, 0.8, 1.4, 0.0],
            Self::Drill => [1.0, 1.0, 0.9, 1.5, 0.0],
        };
        match armour {
            Armour::Infantry => infantry,
            Armour::Light => light,
            Armour::Heavy => heavy,
            Armour::Structure => structure,
            Armour::Air => air,
        }
    }

    /// Metres per second, or nothing if it hits at once.
    pub fn speed(self) -> Option<f32> {
        match self {
            Self::Bullet => Some(70.0),
            Self::Shell => Some(34.0),
            Self::Mortar => Some(13.0),
            Self::Rocket => Some(15.0),
            Self::Flame => Some(9.0),
            Self::Flak => Some(45.0),
            Self::Bolt => Some(24.0),
            Self::Bomb => Some(6.0),
            Self::Beam | Self::Arc | Self::Drill => None,
        }
    }

    /// Whether a shot is bound to its target. Others hit the place they were aimed at.
    pub fn follows(self) -> bool {
        !self.is_lobbed()
    }

    /// What is thrown high or dropped passes over cliffs and boulders.
    pub fn is_lobbed(self) -> bool {
        matches!(self, Self::Mortar | Self::Bomb)
    }

    /// Targets closer than this cannot be hit.
    pub fn dead_zone(self) -> f32 {
        if self == Self::Mortar { 3.0 } else { 0.0 }
    }
}

#[derive(Clone, Copy, Debug)]
pub struct WeaponDef {
    pub kind: WeaponKind,
    pub range: f32,
    /// Of one shot.
    pub damage: f32,
    /// Shots of one salvo and the time between them.
    pub shots: u8,
    pub gap: f32,
    /// From one salvo to the next.
    pub cooldown: f32,
    pub splash_radius: f32,
    pub can_attack_air: bool,
    pub can_attack_ground: bool,
}

#[derive(Clone, Copy, Debug)]
pub struct EntityDef {
    pub id: &'static str,
    pub role: EntityRole,
    pub domain: MoveDomain,
    pub armour: Armour,
    pub health: f32,
    /// Half of the width. Buildings are square, soldiers are round.
    pub radius: f32,
    /// From the middle to the front, for bodies that are longer than wide.
    pub half_length: f32,
    pub sight_range: f32,
    pub speed: f32,
    /// Radians per second.
    pub turn_rate: f32,
    pub weapon: Option<WeaponDef>,
    /// The gun turns by itself; otherwise the whole body faces the target.
    pub has_turret: bool,
    pub cost: Cost,
    pub build_seconds: f32,
    pub power_delta: i32,
    pub requirements: &'static [&'static str],
    pub can_crush: bool,
    pub can_be_crushed: bool,
    /// It has wings instead of rotors: it flies passes and circles, and never stands still.
    pub has_wings: bool,
    pub resource_capacity: i32,
    /// Seconds to take over a building.
    pub capture_time: f32,
    /// Hit points per second for vehicles and buildings in reach.
    pub repair_rate: f32,
    /// Hit points per second for soldiers in reach.
    pub healing_rate: f32,
    /// Reach of repair or healing beyond the own radius.
    pub aura_radius: f32,
    pub support_shield_radius: f32,
    pub support_shield_damage_multiplier: f32,
    pub resource_income_ore: i32,
    pub resource_income_crystal: i32,
    pub income_interval: f32,
    pub capture_bonus_ore: i32,
    pub capture_bonus_crystal: i32,
    pub garrison_capacity: usize,
    pub garrison_attack_damage_per_unit: f32,
}

const NOTHING: EntityDef = EntityDef {
    id: "",
    role: EntityRole::Unit,
    domain: MoveDomain::Terrain,
    armour: Armour::Light,
    health: 1.0,
    radius: 0.5,
    half_length: 0.0,
    sight_range: 9.0,
    speed: 0.0,
    turn_rate: 0.0,
    weapon: None,
    has_turret: false,
    cost: Cost { ore: 0, crystal: 0 },
    build_seconds: 1.0,
    power_delta: 0,
    requirements: &[],
    can_crush: false,
    can_be_crushed: false,
    has_wings: false,
    resource_capacity: 0,
    capture_time: 0.0,
    repair_rate: 0.0,
    healing_rate: 0.0,
    aura_radius: 0.0,
    support_shield_radius: 0.0,
    support_shield_damage_multiplier: 1.0,
    resource_income_ore: 0,
    resource_income_crystal: 0,
    income_interval: 0.0,
    capture_bonus_ore: 0,
    capture_bonus_crystal: 0,
    garrison_capacity: 0,
    garrison_attack_damage_per_unit: 0.0,
};

/// Health, radius, speed.
/// Radius of a soldier with a gun and some elbow room.
const SOLDIER_M: f32 = 0.38;

const fn soldier(id: &'static str, health: f32, speed: f32) -> EntityDef {
    EntityDef {
        id,
        armour: Armour::Infantry,
        health,
        radius: SOLDIER_M,
        half_length: SOLDIER_M,
        speed,
        turn_rate: 9.0,
        can_be_crushed: true,
        ..NOTHING
    }
}

const fn vehicle(
    id: &'static str,
    armour: Armour,
    health: f32,
    (radius, half_length): (f32, f32),
    speed: f32,
    turn_rate: f32,
) -> EntityDef {
    EntityDef {
        id,
        armour,
        health,
        radius,
        half_length,
        speed,
        turn_rate,
        can_crush: matches!(armour, Armour::Heavy),
        ..NOTHING
    }
}

const fn aircraft(
    id: &'static str,
    health: f32,
    (radius, half_length): (f32, f32),
    speed: f32,
    turn_rate: f32,
) -> EntityDef {
    EntityDef {
        id,
        domain: MoveDomain::Air,
        armour: Armour::Air,
        health,
        radius,
        half_length,
        sight_range: 11.0,
        speed,
        turn_rate,
        ..NOTHING
    }
}

const fn building(id: &'static str, health: f32, radius: f32, power_delta: i32) -> EntityDef {
    EntityDef {
        id,
        role: EntityRole::Structure,
        armour: Armour::Structure,
        health,
        radius,
        sight_range: 10.0,
        power_delta,
        ..NOTHING
    }
}

const fn price(ore: i32, crystal: i32) -> Cost {
    Cost { ore, crystal }
}

/// A weapon against ground targets that fires single shots.
const fn weapon(kind: WeaponKind, range: f32, damage: f32, cooldown: f32) -> WeaponDef {
    WeaponDef {
        kind,
        range,
        damage,
        shots: 1,
        gap: 0.0,
        cooldown,
        splash_radius: 0.0,
        can_attack_air: false,
        can_attack_ground: true,
    }
}

const fn salvo(weapon: WeaponDef, shots: u8, gap: f32) -> WeaponDef {
    WeaponDef {
        shots,
        gap,
        ..weapon
    }
}

const fn splash(weapon: WeaponDef, splash_radius: f32) -> WeaponDef {
    WeaponDef {
        splash_radius,
        ..weapon
    }
}

const fn also_air(weapon: WeaponDef) -> WeaponDef {
    WeaponDef {
        can_attack_air: true,
        ..weapon
    }
}

const fn only_air(weapon: WeaponDef) -> WeaponDef {
    WeaponDef {
        can_attack_air: true,
        can_attack_ground: false,
        ..weapon
    }
}

const RADAR: &[&str] = &["RadarUplink"];
const LAB: &[&str] = &["TechLab"];

pub const ENTITY_DEFS: &[EntityDef] = &[
    // Units every faction has.
    EntityDef {
        cost: price(500, 0),
        build_seconds: 13.0,
        resource_capacity: 300,
        sight_range: 8.0,
        ..vehicle("Worker", Armour::Light, 300.0, (1.00, 1.46), 2.7, 3.2)
    },
    EntityDef {
        cost: price(120, 0),
        build_seconds: 5.0,
        capture_time: 6.0,
        weapon: Some(salvo(weapon(WeaponKind::Bullet, 5.5, 6.0, 1.1), 3, 0.09)),
        ..soldier("LightRifleInfantry", 80.0, 2.3)
    },
    EntityDef {
        cost: price(240, 25),
        build_seconds: 7.0,
        weapon: Some(also_air(weapon(WeaponKind::Rocket, 7.5, 40.0, 2.6))),
        ..soldier("RocketInfantry", 70.0, 2.1)
    },
    EntityDef {
        cost: price(700, 0),
        build_seconds: 13.0,
        weapon: Some(weapon(WeaponKind::Shell, 7.0, 46.0, 1.8)),
        has_turret: true,
        ..vehicle("Tank", Armour::Heavy, 420.0, (0.98, 1.34), 2.7, 2.4)
    },
    // Alliance.
    EntityDef {
        cost: price(350, 0),
        build_seconds: 8.0,
        sight_range: 13.0,
        weapon: Some(salvo(weapon(WeaponKind::Bullet, 6.0, 7.0, 0.9), 4, 0.07)),
        has_turret: true,
        ..vehicle("ScoutRover", Armour::Light, 170.0, (0.70, 1.04), 5.0, 3.6)
    },
    EntityDef {
        cost: price(550, 25),
        build_seconds: 11.0,
        sight_range: 11.0,
        weapon: Some(splash(
            only_air(salvo(weapon(WeaponKind::Flak, 9.5, 13.0, 1.0), 4, 0.08)),
            0.9,
        )),
        has_turret: true,
        ..vehicle(
            "FlakHoverTank",
            Armour::Light,
            300.0,
            (0.90, 1.32),
            3.2,
            3.0,
        )
    },
    EntityDef {
        cost: price(600, 75),
        build_seconds: 13.0,
        requirements: RADAR,
        repair_rate: 16.0,
        aura_radius: 3.6,
        ..vehicle(
            "MobileRepairCrawler",
            Armour::Light,
            280.0,
            (0.90, 1.28),
            2.8,
            2.6,
        )
    },
    EntityDef {
        cost: price(900, 150),
        build_seconds: 17.0,
        requirements: RADAR,
        weapon: Some(splash(weapon(WeaponKind::Mortar, 14.0, 110.0, 4.4), 1.9)),
        has_turret: true,
        ..vehicle(
            "SiegeArtilleryVehicle",
            Armour::Light,
            260.0,
            (0.94, 1.55),
            1.9,
            1.7,
        )
    },
    EntityDef {
        cost: price(1300, 300),
        build_seconds: 22.0,
        requirements: LAB,
        sight_range: 10.5,
        weapon: Some(weapon(WeaponKind::Beam, 10.0, 170.0, 4.0)),
        has_turret: true,
        ..vehicle("RailgunTank", Armour::Heavy, 540.0, (1.07, 1.45), 2.0, 1.9)
    },
    EntityDef {
        cost: price(900, 125),
        build_seconds: 16.0,
        weapon: Some(also_air(salvo(
            weapon(WeaponKind::Rocket, 6.5, 24.0, 2.2),
            2,
            0.18,
        ))),
        has_turret: true,
        ..aircraft("Helicopter", 280.0, (1.10, 1.45), 4.6, 3.2)
    },
    EntityDef {
        cost: price(850, 150),
        build_seconds: 15.0,
        sight_range: 13.0,
        weapon: Some(only_air(salvo(
            weapon(WeaponKind::Rocket, 8.0, 34.0, 1.8),
            2,
            0.15,
        ))),
        has_wings: true,
        ..aircraft("InterceptorVTOL", 240.0, (1.35, 1.50), 7.0, 3.4)
    },
    // Demon.
    EntityDef {
        cost: price(220, 25),
        build_seconds: 7.0,
        weapon: Some(splash(weapon(WeaponKind::Flame, 3.4, 7.0, 0.22), 0.7)),
        ..soldier("GrenadierTrooper", 110.0, 2.3)
    },
    EntityDef {
        cost: price(420, 25),
        build_seconds: 9.0,
        sight_range: 10.0,
        weapon: Some(splash(weapon(WeaponKind::Flame, 3.8, 8.0, 0.22), 0.7)),
        has_turret: true,
        ..vehicle(
            "FlameAssaultBuggy",
            Armour::Light,
            230.0,
            (0.78, 1.28),
            4.7,
            3.4,
        )
    },
    EntityDef {
        cost: price(1000, 175),
        build_seconds: 18.0,
        requirements: RADAR,
        weapon: Some(weapon(WeaponKind::Drill, 2.0, 38.0, 0.35)),
        ..vehicle(
            "SiegeDrillTank",
            Armour::Heavy,
            780.0,
            (1.11, 1.72),
            2.4,
            1.8,
        )
    },
    EntityDef {
        cost: price(1150, 225),
        build_seconds: 20.0,
        requirements: RADAR,
        weapon: Some(splash(weapon(WeaponKind::Mortar, 12.5, 170.0, 5.2), 2.4)),
        has_turret: true,
        ..vehicle(
            "HammerSiegeTank",
            Armour::Heavy,
            460.0,
            (1.12, 1.65),
            1.7,
            1.5,
        )
    },
    EntityDef {
        cost: price(2100, 500),
        build_seconds: 32.0,
        requirements: LAB,
        sight_range: 11.0,
        weapon: Some(splash(weapon(WeaponKind::Shell, 9.5, 190.0, 3.2), 1.4)),
        has_turret: true,
        ..vehicle(
            "HeavySiegeWalker",
            Armour::Heavy,
            1350.0,
            (1.0, 1.0),
            1.5,
            1.4,
        )
    },
    EntityDef {
        cost: price(1100, 225),
        build_seconds: 18.0,
        requirements: RADAR,
        weapon: Some(splash(
            salvo(weapon(WeaponKind::Bomb, 1.6, 80.0, 4.2), 4, 0.22),
            1.9,
        )),
        has_wings: true,
        ..aircraft("BomberVTOL", 420.0, (1.60, 1.60), 4.6, 2.2)
    },
    EntityDef {
        cost: price(2300, 600),
        build_seconds: 36.0,
        requirements: LAB,
        sight_range: 12.0,
        weapon: Some(splash(
            salvo(weapon(WeaponKind::Shell, 9.5, 75.0, 2.8), 2, 0.35),
            1.5,
        )),
        has_turret: true,
        ..aircraft("SiegeAirship", 1250.0, (1.30, 2.50), 1.7, 0.9)
    },
    // Chaos.
    EntityDef {
        cost: price(480, 50),
        build_seconds: 9.0,
        sight_range: 14.0,
        weapon: Some(weapon(WeaponKind::Bolt, 7.0, 30.0, 1.2)),
        has_turret: true,
        ..vehicle(
            "MirageScoutTank",
            Armour::Light,
            190.0,
            (0.68, 1.08),
            4.8,
            3.6,
        )
    },
    EntityDef {
        cost: price(550, 50),
        build_seconds: 11.0,
        sight_range: 11.0,
        weapon: Some(splash(
            only_air(salvo(weapon(WeaponKind::Flak, 10.0, 12.0, 1.2), 5, 0.07)),
            0.9,
        )),
        has_turret: true,
        ..vehicle(
            "AntiAirWalker",
            Armour::Light,
            280.0,
            (1.00, 1.00),
            2.9,
            3.0,
        )
    },
    EntityDef {
        cost: price(750, 125),
        build_seconds: 14.0,
        requirements: RADAR,
        weapon: Some(splash(weapon(WeaponKind::Arc, 4.6, 34.0, 0.9), 1.7)),
        ..vehicle(
            "TeslaCrawlerMk2",
            Armour::Heavy,
            420.0,
            (1.00, 1.20),
            3.0,
            2.8,
        )
    },
    EntityDef {
        cost: price(800, 175),
        build_seconds: 15.0,
        requirements: RADAR,
        support_shield_radius: 4.6,
        support_shield_damage_multiplier: 0.65,
        ..vehicle(
            "MobileShieldProjector",
            Armour::Light,
            320.0,
            (0.98, 1.00),
            2.8,
            2.6,
        )
    },
    EntityDef {
        cost: price(1100, 250),
        build_seconds: 19.0,
        requirements: RADAR,
        sight_range: 10.0,
        weapon: Some(splash(weapon(WeaponKind::Mortar, 15.0, 125.0, 4.8), 1.9)),
        has_turret: true,
        ..vehicle(
            "RailArtilleryWalker",
            Armour::Light,
            330.0,
            (1.19, 1.15),
            1.9,
            1.8,
        )
    },
    EntityDef {
        cost: price(1450, 350),
        build_seconds: 24.0,
        requirements: LAB,
        sight_range: 10.5,
        weapon: Some(also_air(weapon(WeaponKind::Beam, 8.5, 125.0, 2.6))),
        ..vehicle(
            "LanceBeamTank",
            Armour::Heavy,
            620.0,
            (1.10, 1.55),
            2.2,
            1.9,
        )
    },
    EntityDef {
        cost: price(300, 25),
        build_seconds: 7.0,
        sight_range: 12.0,
        weapon: Some(also_air(weapon(WeaponKind::Bolt, 4.0, 11.0, 0.55))),
        ..aircraft("Drone", 110.0, (0.56, 0.65), 5.4, 5.0)
    },
    EntityDef {
        cost: price(1250, 300),
        build_seconds: 20.0,
        requirements: LAB,
        weapon: Some(also_air(salvo(
            weapon(WeaponKind::Bolt, 7.5, 48.0, 1.9),
            2,
            0.22,
        ))),
        ..aircraft("RocketGunship", 480.0, (1.65, 1.30), 3.9, 2.4)
    },
    // Buildings every faction has.
    EntityDef {
        cost: price(2500, 0),
        build_seconds: 40.0,
        sight_range: 13.0,
        ..building("CommandCenter", 3000.0, 2.8, 30)
    },
    EntityDef {
        cost: price(400, 0),
        build_seconds: 9.0,
        ..building("PowerReactor", 800.0, 1.65, 100)
    },
    EntityDef {
        cost: price(900, 0),
        build_seconds: 15.0,
        ..building("Refinery", 1300.0, 2.4, -20)
    },
    EntityDef {
        cost: price(450, 0),
        build_seconds: 11.0,
        ..building("Barracks", 1000.0, 1.92, -15)
    },
    EntityDef {
        cost: price(900, 0),
        build_seconds: 17.0,
        requirements: &["Refinery"],
        ..building("VehicleFactory", 1600.0, 2.6, -30)
    },
    EntityDef {
        cost: price(1000, 150),
        build_seconds: 18.0,
        requirements: &["Refinery"],
        ..building("AircraftFactory", 1200.0, 2.6, -35)
    },
    EntityDef {
        cost: price(800, 100),
        build_seconds: 16.0,
        requirements: &["Refinery"],
        sight_range: 18.0,
        ..building("RadarUplink", 900.0, 1.68, -25)
    },
    EntityDef {
        cost: price(1500, 350),
        build_seconds: 26.0,
        requirements: RADAR,
        ..building("TechLab", 1200.0, 2.1, -40)
    },
    EntityDef {
        cost: price(500, 0),
        build_seconds: 9.0,
        requirements: &["Barracks"],
        sight_range: 11.0,
        weapon: Some(weapon(WeaponKind::Shell, 8.5, 38.0, 1.3)),
        has_turret: true,
        ..building("AntiGroundTurret", 650.0, 0.88, -15)
    },
    EntityDef {
        cost: price(500, 0),
        build_seconds: 9.0,
        requirements: &["Barracks"],
        sight_range: 12.0,
        weapon: Some(only_air(salvo(
            weapon(WeaponKind::Rocket, 11.0, 26.0, 1.5),
            2,
            0.16,
        ))),
        has_turret: true,
        ..building("AntiAirTurret", 600.0, 0.84, -15)
    },
    // Alliance.
    EntityDef {
        cost: price(700, 75),
        build_seconds: 13.0,
        requirements: RADAR,
        repair_rate: 30.0,
        aura_radius: 1.4,
        ..building("RepairPad", 900.0, 2.0, -20)
    },
    EntityDef {
        cost: price(1000, 225),
        build_seconds: 16.0,
        requirements: RADAR,
        sight_range: 13.0,
        weapon: Some(also_air(weapon(WeaponKind::Beam, 10.5, 150.0, 2.6))),
        has_turret: true,
        ..building("LanceBeamDefenseTower", 950.0, 0.97, -45)
    },
    // Demon.
    EntityDef {
        cost: price(1200, 250),
        build_seconds: 19.0,
        requirements: RADAR,
        sight_range: 14.0,
        weapon: Some(splash(weapon(WeaponKind::Shell, 12.5, 170.0, 3.6), 1.8)),
        has_turret: true,
        ..building("RailCannonBunker", 1500.0, 1.39, -40)
    },
    EntityDef {
        cost: price(1100, 150),
        build_seconds: 18.0,
        requirements: RADAR,
        ..building("AdvancedReactorPlant", 1300.0, 2.0, 260)
    },
    // Chaos.
    EntityDef {
        cost: price(800, 150),
        build_seconds: 14.0,
        requirements: RADAR,
        sight_range: 11.0,
        weapon: Some(splash(weapon(WeaponKind::Arc, 7.5, 42.0, 0.8), 1.5)),
        ..building("ArcCoilDefenseTower", 850.0, 1.0, -35)
    },
    EntityDef {
        cost: price(1400, 350),
        build_seconds: 20.0,
        requirements: LAB,
        sight_range: 15.0,
        weapon: Some(also_air(weapon(WeaponKind::Beam, 12.5, 230.0, 3.2))),
        ..building("PrismDefenseObelisk", 950.0, 1.02, -60)
    },
    // Neutral buildings that can be taken over.
    EntityDef {
        capture_bonus_ore: 400,
        resource_income_ore: 60,
        income_interval: 6.0,
        ..building("TechOilDerrick", 1000.0, 1.6, 0)
    },
    EntityDef {
        healing_rate: 10.0,
        aura_radius: 5.0,
        ..building("TechHospital", 1100.0, 1.8, 0)
    },
    EntityDef {
        repair_rate: 22.0,
        aura_radius: 4.0,
        ..building("TechRepairDepot", 1100.0, 1.9, 0)
    },
    EntityDef {
        sight_range: 12.0,
        garrison_capacity: 4,
        garrison_attack_damage_per_unit: 14.0,
        weapon: Some(also_air(weapon(WeaponKind::Bullet, 7.5, 0.0, 0.7))),
        has_turret: true,
        ..building("TechBunker", 1600.0, 1.44, 0)
    },
    EntityDef {
        sight_range: 13.0,
        ..building("TechAirport", 1300.0, 2.75, 0)
    },
];

#[derive(Clone, Copy, Debug)]
pub struct ProductionDef {
    pub producer: &'static str,
    pub products: &'static [&'static str],
}

#[derive(Clone, Copy, Debug)]
pub struct FactionDef {
    pub id: &'static str,
    pub structures: &'static [&'static str],
    pub production: &'static [ProductionDef],
}

const fn produces(producer: &'static str, products: &'static [&'static str]) -> ProductionDef {
    ProductionDef { producer, products }
}

pub const FACTION_DEFS: [FactionDef; 3] = [
    FactionDef {
        id: "alliance",
        structures: &[
            "PowerReactor",
            "Refinery",
            "Barracks",
            "VehicleFactory",
            "RadarUplink",
            "AircraftFactory",
            "RepairPad",
            "TechLab",
            "CommandCenter",
            "AntiGroundTurret",
            "AntiAirTurret",
            "LanceBeamDefenseTower",
        ],
        production: &[
            produces("CommandCenter", &["Worker"]),
            produces("Barracks", &["LightRifleInfantry", "RocketInfantry"]),
            produces(
                "VehicleFactory",
                &[
                    "ScoutRover",
                    "Tank",
                    "FlakHoverTank",
                    "MobileRepairCrawler",
                    "SiegeArtilleryVehicle",
                    "RailgunTank",
                ],
            ),
            produces("AircraftFactory", &["Helicopter", "InterceptorVTOL"]),
        ],
    },
    FactionDef {
        id: "demon",
        structures: &[
            "PowerReactor",
            "Refinery",
            "Barracks",
            "VehicleFactory",
            "RadarUplink",
            "AircraftFactory",
            "AdvancedReactorPlant",
            "TechLab",
            "CommandCenter",
            "AntiGroundTurret",
            "AntiAirTurret",
            "RailCannonBunker",
        ],
        production: &[
            produces("CommandCenter", &["Worker"]),
            produces(
                "Barracks",
                &["LightRifleInfantry", "RocketInfantry", "GrenadierTrooper"],
            ),
            produces(
                "VehicleFactory",
                &[
                    "FlameAssaultBuggy",
                    "Tank",
                    "FlakHoverTank",
                    "SiegeDrillTank",
                    "HammerSiegeTank",
                    "HeavySiegeWalker",
                ],
            ),
            produces("AircraftFactory", &["BomberVTOL", "SiegeAirship"]),
        ],
    },
    FactionDef {
        id: "chaos",
        structures: &[
            "PowerReactor",
            "Refinery",
            "Barracks",
            "VehicleFactory",
            "RadarUplink",
            "AircraftFactory",
            "TechLab",
            "CommandCenter",
            "AntiGroundTurret",
            "AntiAirTurret",
            "ArcCoilDefenseTower",
            "PrismDefenseObelisk",
        ],
        production: &[
            produces("CommandCenter", &["Worker"]),
            produces("Barracks", &["LightRifleInfantry", "RocketInfantry"]),
            produces(
                "VehicleFactory",
                &[
                    "MirageScoutTank",
                    "Tank",
                    "AntiAirWalker",
                    "TeslaCrawlerMk2",
                    "MobileShieldProjector",
                    "RailArtilleryWalker",
                    "LanceBeamTank",
                ],
            ),
            produces("AircraftFactory", &["Drone", "RocketGunship"]),
        ],
    },
];

pub fn entity(id: &str) -> Option<&'static EntityDef> {
    ENTITY_DEFS.iter().find(|entity| entity.id == id)
}

pub fn faction(id: &str) -> Option<&'static FactionDef> {
    FACTION_DEFS.iter().find(|faction| faction.id == id)
}

impl FactionDef {
    pub fn production_for(&self, producer: &str) -> Option<&'static [&'static str]> {
        self.production
            .iter()
            .find(|entry| entry.producer == producer)
            .map(|entry| entry.products)
    }

    pub fn can_produce(&self, producer: &str, product: &str) -> bool {
        self.production_for(producer)
            .is_some_and(|products| products.contains(&product))
    }

    pub fn can_construct(&self, structure: &str) -> bool {
        self.structures.contains(&structure)
    }
}

/// How a faction calls and draws a thing. `model` is a file in `assets/units/`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Appearance {
    pub model: &'static str,
    pub name: &'static str,
    pub name_zh: &'static str,
    /// One sentence for tooltips.
    pub role: &'static str,
    pub role_zh: &'static str,
}

/// Rows of the table below: id, faction (none: the same for everybody), model, English, Chinese.
type Row = (&'static str, Option<SkirmishFaction>, Appearance);

const fn row(
    id: &'static str,
    faction: Option<SkirmishFaction>,
    model: &'static str,
    names: (&'static str, &'static str),
    roles: (&'static str, &'static str),
) -> Row {
    (
        id,
        faction,
        Appearance {
            model,
            name: names.0,
            name_zh: names.1,
            role: roles.0,
            role_zh: roles.1,
        },
    )
}

const WORKER: (&str, &str) = (
    "Gathers ore and crystal and constructs buildings.",
    "采集矿石与水晶，建造建筑。",
);
const RIFLE: (&str, &str) = (
    "Cheap infantry. Captures neutral buildings.",
    "廉价步兵，可占领中立建筑。",
);
const ROCKET: (&str, &str) = (
    "Rocket infantry. Strong against armor and aircraft.",
    "火箭步兵，克制装甲与飞行器。",
);
const TANK: (&str, &str) = (
    "Main battle tank. Strong against vehicles.",
    "主战坦克，克制载具。",
);
const HQ: (&str, &str) = (
    "Heart of the base. Trains workers and receives resources.",
    "基地核心，训练工程车并接收资源。",
);
const POWER: (&str, &str) = ("Supplies the base with power.", "为基地供电。");
const REFINERY: (&str, &str) = (
    "Receives ore and crystal close to the fields.",
    "就近接收矿石与水晶。",
);
const BARRACKS: (&str, &str) = ("Trains infantry.", "训练步兵。");
const FACTORY: (&str, &str) = ("Builds vehicles.", "生产载具。");
const AIRPAD: (&str, &str) = ("Builds aircraft.", "生产飞行器。");
const RADAR_ROLE: (&str, &str) = (
    "Enables radar and unlocks advanced units.",
    "启用雷达，解锁进阶单位。",
);
const LAB_ROLE: (&str, &str) = ("Unlocks the strongest units.", "解锁最强单位。");
const TURRET: (&str, &str) = ("Gun turret. Hits ground targets only.", "对地炮塔。");
const AA_TURRET: (&str, &str) = ("Missile turret. Hits aircraft only.", "对空导弹塔。");
const AA: (&str, &str) = (
    "Shoots down aircraft. Can't hit ground targets.",
    "专打飞行器，无法攻击地面。",
);

const APPEARANCES: &[Row] = &[
    row(
        "Worker",
        Some(Alliance),
        "al_worker",
        ("Worker", "工程车"),
        WORKER,
    ),
    row(
        "LightRifleInfantry",
        Some(Alliance),
        "al_rifle",
        ("Ranger", "游骑兵"),
        RIFLE,
    ),
    row(
        "RocketInfantry",
        Some(Alliance),
        "al_rocket",
        ("Hornet Team", "黄蜂小队"),
        ROCKET,
    ),
    row(
        "Tank",
        Some(Alliance),
        "al_tank",
        ("Bulwark", "壁垒坦克"),
        TANK,
    ),
    row(
        "ScoutRover",
        Some(Alliance),
        "al_scout",
        ("Swift", "雨燕侦察车"),
        (
            "Fast scout with a machine gun. Strong against infantry.",
            "高速侦察车，克制步兵。",
        ),
    ),
    row(
        "FlakHoverTank",
        Some(Alliance),
        "al_aa",
        ("Skyguard", "天卫防空车"),
        AA,
    ),
    row(
        "MobileRepairCrawler",
        Some(Alliance),
        "al_repair",
        ("Mender", "修补车"),
        ("Repairs nearby vehicles.", "维修周围载具。"),
    ),
    row(
        "SiegeArtilleryVehicle",
        Some(Alliance),
        "al_artillery",
        ("Longbow", "长弓火炮"),
        (
            "Shells buildings from long range. Helpless up close.",
            "远程轰击建筑，近战无力。",
        ),
    ),
    row(
        "RailgunTank",
        Some(Alliance),
        "al_railgun",
        ("Rail Lancer", "磁轨枪骑"),
        (
            "Its beam cuts through the thickest armor.",
            "光束贯穿重甲。",
        ),
    ),
    row(
        "Helicopter",
        Some(Alliance),
        "al_heli",
        ("Kestrel", "红隼直升机"),
        (
            "Rocket gunship. Strong against vehicles and aircraft.",
            "火箭武装直升机，克制载具与飞行器。",
        ),
    ),
    row(
        "InterceptorVTOL",
        Some(Alliance),
        "al_fighter",
        ("Falcon", "猎鹰战机"),
        (
            "The fastest aircraft. Hunts other aircraft.",
            "最快的制空战机。",
        ),
    ),
    row(
        "CommandCenter",
        Some(Alliance),
        "al_hq",
        ("Command Center", "指挥中心"),
        HQ,
    ),
    row(
        "PowerReactor",
        Some(Alliance),
        "al_power",
        ("Fusion Reactor", "聚变反应堆"),
        POWER,
    ),
    row(
        "Refinery",
        Some(Alliance),
        "al_refinery",
        ("Refinery", "精炼厂"),
        REFINERY,
    ),
    row(
        "Barracks",
        Some(Alliance),
        "al_barracks",
        ("Barracks", "兵营"),
        BARRACKS,
    ),
    row(
        "VehicleFactory",
        Some(Alliance),
        "al_factory",
        ("Vehicle Works", "载具工厂"),
        FACTORY,
    ),
    row(
        "AircraftFactory",
        Some(Alliance),
        "al_airpad",
        ("Air Base", "空军基地"),
        AIRPAD,
    ),
    row(
        "RadarUplink",
        Some(Alliance),
        "al_radar",
        ("Radar Uplink", "雷达站"),
        RADAR_ROLE,
    ),
    row(
        "TechLab",
        Some(Alliance),
        "al_lab",
        ("Research Lab", "研究所"),
        LAB_ROLE,
    ),
    row(
        "AntiGroundTurret",
        Some(Alliance),
        "al_turret",
        ("Guard Turret", "守卫炮塔"),
        TURRET,
    ),
    row(
        "AntiAirTurret",
        Some(Alliance),
        "al_aaturret",
        ("Missile Battery", "导弹阵地"),
        AA_TURRET,
    ),
    row(
        "RepairPad",
        Some(Alliance),
        "al_repairpad",
        ("Repair Pad", "维修平台"),
        ("Repairs vehicles parked on it.", "维修停靠的载具。"),
    ),
    row(
        "LanceBeamDefenseTower",
        Some(Alliance),
        "al_beam",
        ("Arclight Tower", "弧光塔"),
        ("Beam tower. Hits both ground and air.", "对地对空光束塔。"),
    ),
    row(
        "Worker",
        Some(Demon),
        "de_worker",
        ("Worker", "工程车"),
        WORKER,
    ),
    row(
        "LightRifleInfantry",
        Some(Demon),
        "de_rifle",
        ("Conscript", "征召兵"),
        RIFLE,
    ),
    row(
        "RocketInfantry",
        Some(Demon),
        "de_rocket",
        ("Tank Hunter", "猎坦手"),
        ROCKET,
    ),
    row(
        "GrenadierTrooper",
        Some(Demon),
        "de_flame",
        ("Scorcher", "焚烧兵"),
        (
            "Burns infantry and buildings at close range.",
            "近距离焚烧步兵与建筑。",
        ),
    ),
    row(
        "Tank",
        Some(Demon),
        "de_tank",
        ("Ironclad", "铁甲坦克"),
        TANK,
    ),
    row(
        "FlameAssaultBuggy",
        Some(Demon),
        "de_buggy",
        ("Firebrand", "火种战车"),
        (
            "Fast raider with flamethrowers. Strong against infantry.",
            "高速喷火突击车，克制步兵。",
        ),
    ),
    row(
        "FlakHoverTank",
        Some(Demon),
        "de_aa",
        ("Flak Wagon", "高炮车"),
        AA,
    ),
    row(
        "SiegeDrillTank",
        Some(Demon),
        "de_drill",
        ("Borer", "钻地者"),
        (
            "Drills through buildings, but has to reach them first.",
            "钻毁建筑，但须贴近。",
        ),
    ),
    row(
        "HammerSiegeTank",
        Some(Demon),
        "de_hammer",
        ("Sledge", "重锤"),
        (
            "Heavy mortar with a wide blast radius.",
            "大范围重型迫击炮。",
        ),
    ),
    row(
        "HeavySiegeWalker",
        Some(Demon),
        "de_walker",
        ("Colossus", "巨像"),
        (
            "A walking fortress. Slow, but hard to stop.",
            "行走堡垒，缓慢而难以阻挡。",
        ),
    ),
    row(
        "BomberVTOL",
        Some(Demon),
        "de_bomber",
        ("Thunderhead", "雷暴轰炸机"),
        ("Carpet-bombs whatever is below.", "投弹轰炸下方目标。"),
    ),
    row(
        "SiegeAirship",
        Some(Demon),
        "de_airship",
        ("Leviathan", "利维坦飞艇"),
        ("Flying siege battery.", "空中攻城炮台。"),
    ),
    row(
        "CommandCenter",
        Some(Demon),
        "de_hq",
        ("Iron Citadel", "钢铁堡垒"),
        HQ,
    ),
    row(
        "PowerReactor",
        Some(Demon),
        "de_power",
        ("Boiler House", "锅炉房"),
        POWER,
    ),
    row(
        "Refinery",
        Some(Demon),
        "de_refinery",
        ("Smelter", "冶炼厂"),
        REFINERY,
    ),
    row(
        "Barracks",
        Some(Demon),
        "de_barracks",
        ("Muster Hall", "集结厅"),
        BARRACKS,
    ),
    row(
        "VehicleFactory",
        Some(Demon),
        "de_factory",
        ("War Foundry", "战争铸造厂"),
        FACTORY,
    ),
    row(
        "AircraftFactory",
        Some(Demon),
        "de_airpad",
        ("Sky Dock", "天空船坞"),
        AIRPAD,
    ),
    row(
        "RadarUplink",
        Some(Demon),
        "de_radar",
        ("Signal Tower", "信号塔"),
        RADAR_ROLE,
    ),
    row(
        "TechLab",
        Some(Demon),
        "de_lab",
        ("War Laboratory", "战争实验室"),
        LAB_ROLE,
    ),
    row(
        "AntiGroundTurret",
        Some(Demon),
        "de_turret",
        ("Cannon Cupola", "加农炮塔"),
        TURRET,
    ),
    row(
        "AntiAirTurret",
        Some(Demon),
        "de_aaturret",
        ("Flak Nest", "高炮阵地"),
        AA_TURRET,
    ),
    row(
        "RailCannonBunker",
        Some(Demon),
        "de_cannon",
        ("Anvil Cannon", "铁砧巨炮"),
        (
            "Long-range fortress gun. Ground targets only.",
            "远射程要塞炮，仅对地。",
        ),
    ),
    row(
        "AdvancedReactorPlant",
        Some(Demon),
        "de_furnace",
        ("Hellforge", "地狱熔炉"),
        (
            "Supplies as much power as three boiler houses.",
            "供电约等于三座锅炉房。",
        ),
    ),
    row(
        "Worker",
        Some(Chaos),
        "ch_worker",
        ("Worker", "工程车"),
        WORKER,
    ),
    row(
        "LightRifleInfantry",
        Some(Chaos),
        "ch_rifle",
        ("Acolyte", "侍僧"),
        RIFLE,
    ),
    row(
        "RocketInfantry",
        Some(Chaos),
        "ch_rocket",
        ("Shardbearer", "晶刺手"),
        ROCKET,
    ),
    row(
        "Tank",
        Some(Chaos),
        "ch_tank",
        ("Carapace", "甲壳战车"),
        TANK,
    ),
    row(
        "MirageScoutTank",
        Some(Chaos),
        "ch_mirage",
        ("Mirage", "幻影"),
        (
            "Fast scout that outranges light vehicles.",
            "高速侦察车，射程胜过轻型车辆。",
        ),
    ),
    row(
        "AntiAirWalker",
        Some(Chaos),
        "ch_aa",
        ("Spinewalker", "脊刺行者"),
        AA,
    ),
    row(
        "TeslaCrawlerMk2",
        Some(Chaos),
        "ch_tesla",
        ("Arc Scarab", "电弧圣甲虫"),
        (
            "Lightning that jumps between clustered targets.",
            "闪电在密集目标间跳跃。",
        ),
    ),
    row(
        "MobileShieldProjector",
        Some(Chaos),
        "ch_shield",
        ("Veil Ring", "帷幕之环"),
        (
            "Softens every hit on nearby allies.",
            "削弱周围友军所受伤害。",
        ),
    ),
    row(
        "RailArtilleryWalker",
        Some(Chaos),
        "ch_artillery",
        ("Stiltcaster", "高跷炮手"),
        (
            "Walking artillery with the longest range of all.",
            "射程最远的步行火炮。",
        ),
    ),
    row(
        "LanceBeamTank",
        Some(Chaos),
        "ch_lance",
        ("Lancemaw", "枪喉"),
        (
            "Heavy beam. Hits both ground and air.",
            "对地对空的重型光束。",
        ),
    ),
    row(
        "Drone",
        Some(Chaos),
        "ch_drone",
        ("Stinger", "蜂刺"),
        (
            "Small, fast and cheap. Comes in swarms.",
            "小巧廉价，成群出击。",
        ),
    ),
    row(
        "RocketGunship",
        Some(Chaos),
        "ch_gunship",
        ("Manta", "蝠鲼"),
        (
            "Heavy flyer. Hits both ground and air.",
            "对地对空的重型飞行器。",
        ),
    ),
    row(
        "CommandCenter",
        Some(Chaos),
        "ch_hq",
        ("Crystal Heart", "晶核之心"),
        HQ,
    ),
    row(
        "PowerReactor",
        Some(Chaos),
        "ch_power",
        ("Energy Well", "能量井"),
        POWER,
    ),
    row(
        "Refinery",
        Some(Chaos),
        "ch_refinery",
        ("Gathering Hive", "采集巢"),
        REFINERY,
    ),
    row(
        "Barracks",
        Some(Chaos),
        "ch_barracks",
        ("Spawning Shrine", "孵化圣坛"),
        BARRACKS,
    ),
    row(
        "VehicleFactory",
        Some(Chaos),
        "ch_factory",
        ("Cocoon", "茧巢"),
        FACTORY,
    ),
    row(
        "AircraftFactory",
        Some(Chaos),
        "ch_airpad",
        ("Sky Bloom", "天空之花"),
        AIRPAD,
    ),
    row(
        "RadarUplink",
        Some(Chaos),
        "ch_radar",
        ("Listening Spire", "聆听尖塔"),
        RADAR_ROLE,
    ),
    row(
        "TechLab",
        Some(Chaos),
        "ch_lab",
        ("Temple of Change", "变化神殿"),
        LAB_ROLE,
    ),
    row(
        "AntiGroundTurret",
        Some(Chaos),
        "ch_turret",
        ("Spike Bud", "尖刺花苞"),
        TURRET,
    ),
    row(
        "AntiAirTurret",
        Some(Chaos),
        "ch_aaturret",
        ("Needle Flower", "针刺花"),
        AA_TURRET,
    ),
    row(
        "ArcCoilDefenseTower",
        Some(Chaos),
        "ch_coil",
        ("Arc Thorn", "电弧荆棘"),
        (
            "Lightning tower. Strong against groups on the ground.",
            "对地群体闪电塔。",
        ),
    ),
    row(
        "PrismDefenseObelisk",
        Some(Chaos),
        "ch_prism",
        ("Oculus", "凝视之眼"),
        (
            "The strongest tower, with the longest range.",
            "最强、射程最远的防御塔。",
        ),
    ),
    row(
        "TechOilDerrick",
        None,
        "ne_derrick",
        ("Oil Derrick", "油井"),
        (
            "Pays its owner ore, at once and over time.",
            "持续为占领者提供矿石。",
        ),
    ),
    row(
        "TechHospital",
        None,
        "ne_hospital",
        ("Field Hospital", "野战医院"),
        ("Heals its owner's nearby infantry.", "治疗附近己方步兵。"),
    ),
    row(
        "TechRepairDepot",
        None,
        "ne_depot",
        ("Repair Yard", "修理厂"),
        ("Repairs its owner's nearby vehicles.", "维修附近己方载具。"),
    ),
    row(
        "TechBunker",
        None,
        "ne_bunker",
        ("Bunker", "碉堡"),
        (
            "Infantry inside can fire at enemies.",
            "步兵可进驻并向外射击。",
        ),
    ),
    row(
        "TechAirport",
        None,
        "ne_airport",
        ("Airfield", "机场"),
        ("Lets its owner drop paratroopers.", "占领者可空投伞兵。"),
    ),
];

/// The appearance of a thing for a faction; without a faction, or for one that does not have it,
/// the first one there is.
pub fn appearance(id: &str, faction: Option<SkirmishFaction>) -> Option<&'static Appearance> {
    let rows = || APPEARANCES.iter().filter(move |row| row.0 == id);
    rows()
        .find(|row| row.1 == faction)
        .or_else(|| rows().next())
        .map(|row| &row.2)
}

/// The models of everything that a faction has; without a faction, of what belongs to nobody.
pub fn models_of(faction: Option<SkirmishFaction>) -> impl Iterator<Item = &'static str> {
    APPEARANCES
        .iter()
        .filter(move |row| row.1 == faction)
        .map(|row| row.2.model)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_entity_of_a_faction_has_its_own_model_and_name() {
        for (def, faction) in FACTION_DEFS.iter().zip([Alliance, Demon, Chaos]) {
            let products = def.production.iter().flat_map(|entry| entry.products);
            for id in def.structures.iter().chain(products) {
                assert!(entity(id).is_some(), "{id} has no numbers");
                let own = APPEARANCES
                    .iter()
                    .any(|row| row.0 == *id && row.1 == Some(faction));
                assert!(own, "{id} has no appearance for {faction:?}");
            }
        }
        let mut models = APPEARANCES
            .iter()
            .map(|row| row.2.model)
            .collect::<Vec<_>>();
        models.sort_unstable();
        let count = models.len();
        models.dedup();
        assert_eq!(models.len(), count, "two things share a model");
    }

    #[test]
    fn everything_that_needs_something_can_be_reached() {
        for def in &FACTION_DEFS {
            let products = def.production.iter().flat_map(|entry| entry.products);
            for id in def.structures.iter().chain(products) {
                for needed in entity(id).unwrap().requirements {
                    assert!(
                        def.can_construct(needed),
                        "{} cannot build {needed} for {id}",
                        def.id
                    );
                }
            }
            for entry in def.production {
                assert!(def.can_construct(entry.producer));
            }
        }
    }

    #[test]
    fn every_faction_can_answer_every_kind_of_enemy() {
        for def in &FACTION_DEFS {
            let armed = (def.production.iter().flat_map(|entry| entry.products))
                .filter_map(|id| entity(id)?.weapon)
                .collect::<Vec<_>>();
            for armour in [
                Armour::Infantry,
                Armour::Light,
                Armour::Heavy,
                Armour::Structure,
            ] {
                assert!(
                    armed
                        .iter()
                        .any(|w| w.can_attack_ground && w.kind.against(armour) >= 1.0),
                    "{} has nothing good against {armour:?}",
                    def.id
                );
            }
            assert!(
                armed
                    .iter()
                    .any(|w| w.can_attack_air && w.kind.against(Armour::Air) >= 1.0)
            );
        }
    }
}
