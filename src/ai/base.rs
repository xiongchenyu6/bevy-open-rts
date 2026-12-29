//! The base of a computer player: workers, buildings and training.

use super::*;

/// A building is repaired below this share of its health.
const REPAIR_BELOW: f32 = 0.75;
/// Workers dig no further than this from a building that takes the ore.
const DIG_REACH_M: f32 = 26.0;
/// When there is nothing left close to the base they go so far, but not to fields of an enemy.
const FAR_DIG_REACH_M: f32 = 75.0;
/// An army worth less than this in ore wins nothing any more.
const HOPELESS: f32 = 900.0;
/// For so many of the next buildings it looks for a place in one round.
const PLANS: usize = 3;
/// Deposits this close to each other are one field.
const FIELD_M: f32 = 11.0;
/// A refinery serves the deposits this close to it.
const SERVED_M: f32 = 12.0;
/// The middle of the field at home is no further from the command center.
const HOME_FIELD_M: f32 = 14.0;
/// Workers run from an armed enemy that is closer than this, and so far.
const FEAR_M: f32 = 9.0;
const FLIGHT_M: f32 = 16.0;
/// They do not go to work where one is this close.
const DANGER_M: f32 = 13.0;

/// Money that is not spoken for yet in this round.
struct Purse(registry::Cost);

impl Purse {
    /// Whether there is enough for something when the rest has to stay.
    fn holds(&self, cost: registry::Cost, rest: registry::Cost) -> bool {
        let covers = |have: i32, wanted: i32, rest: i32| wanted == 0 || have >= wanted + rest;
        covers(self.0.ore, cost.ore, rest.ore) && covers(self.0.crystal, cost.crystal, rest.crystal)
    }

    fn pay(&mut self, cost: registry::Cost) {
        self.0.ore -= cost.ore;
        self.0.crystal -= cost.crystal;
    }
}

pub(super) fn decide(
    side: &Side,
    mind: &mut Mind,
    skill: &Skill,
    senses: &Senses,
) -> Vec<PlayerCommand> {
    let economy = senses.economies.get(side.team);
    let mut purse = Purse(registry::Cost {
        ore: economy.ore,
        crystal: economy.crystal,
    });
    let mut told = Vec::new();
    told.extend(flee(side, senses));
    told.extend(dig(side, skill, economy.crystal));
    told.extend(man_sites(side));
    told.extend(train_worker(side, skill, senses, &mut purse));
    told.extend(sell_off(side, senses, &purse));
    told.extend(repair(side, &mut purse));

    let mut saving = registry::Cost::default();
    let sites = side
        .buildings
        .iter()
        .filter(|building| building.is_site)
        .count();
    for def in next_buildings(side, skill, mind, economy).take(PLANS) {
        if !purse.holds(def.cost, registry::Cost::default()) {
            saving = def.cost;
            break;
        }
        if sites >= skill.sites {
            break;
        }
        // Where there is no room for it, the next one has its turn.
        if let Some(place) = site_for(side, def, senses) {
            purse.pay(def.cost);
            told.push(PlayerCommand::Place {
                builders: Vec::new(),
                structure: def.id,
                place,
                yaw: GATE_YAW,
            });
            break;
        }
    }
    // An enemy at the gate is more urgent than the next building, and so is having no army at all.
    if army::threat(side).is_some() || army::strength(side) < side.clock * skill.guard {
        saving = registry::Cost::default();
    }
    told.extend(train(side, mind, skill, senses, &mut purse, saving));
    told
}

/// Workers that should dig for crystal.
fn crystal_diggers(side: &Side, skill: &Skill, crystal: i32) -> usize {
    let workers = side.workers().count();
    match crystal {
        _ if skill.tech == 0 || workers < 3 => 0,
        ..400 => (workers as f32 * 0.34).ceil() as usize,
        400..1500 => (workers as f32 * 0.25).round() as usize,
        _ => 0,
    }
}

/// Workers in front of a gun drive away from it.
fn flee(side: &Side, senses: &Senses) -> Option<PlayerCommand> {
    let orders = side
        .workers()
        .filter(|worker| worker.task != Task::Moves)
        .filter_map(|worker| {
            let place = worker.place();
            let enemy = side.danger(place, FEAR_M)?;
            let away = (place - enemy).with_y(0.0).normalize_or(-side.front());
            // Those who stand with their back to the wall get past it on the side of the base.
            let goal = place + away * FLIGHT_M;
            let goal = senses.bounds.clamp_ground_point(goal, 3.0);
            let goal = if xz_distance(goal, place) < FLIGHT_M * 0.4 {
                side.home - side.front() * 6.0
            } else {
                goal
            };
            let room = Footprint::of(worker.def).half_width();
            let goal = senses.grid.free_place(place, Plot::disc(goal, room), &[]);
            Some((worker.entity, UnitQueuedOrder::Move(goal)))
        })
        .collect::<Vec<_>>();
    (!orders.is_empty()).then_some(PlayerCommand::Orders {
        orders,
        queue: false,
    })
}

/// The buildings that take ore.
fn drop_offs(side: &Side) -> Vec<Vec3> {
    side.buildings
        .iter()
        .filter(|building| {
            !building.is_site
                && is_resource_dropoff_structure(&Structure {
                    id: building.def.id,
                })
        })
        .map(|building| building.place)
        .collect()
}

/// How far ore has to be carried from a place, if this side digs there at all.
fn haul(side: &Side, homes: &[Vec3], place: Vec3) -> Option<f32> {
    let way = homes
        .iter()
        .map(|home| xz_distance(*home, place))
        .min_by(f32::total_cmp)?;
    let is_far = way > DIG_REACH_M;
    (way <= FAR_DIG_REACH_M && !(is_far && belongs_to_enemy(side, place))).then_some(way)
}

/// Sends idle workers to the deposits, and changes one over when the balance is wrong.
fn dig(side: &Side, skill: &Skill, crystal: i32) -> Vec<PlayerCommand> {
    let wanted = crystal_diggers(side, skill, crystal);
    let mut digging = side
        .workers()
        .filter(|unit| unit.task == Task::Digs(ResourceKind::Crystal))
        .count();
    let homes = drop_offs(side);
    let mut crowd = side
        .deposits
        .iter()
        .map(|deposit| deposit.workers)
        .collect::<Vec<_>>();
    let mut best = |from: Vec3, kind: ResourceKind, reach: f32| {
        let (i, _) = side
            .deposits
            .iter()
            .enumerate()
            .filter(|(_, deposit)| deposit.kind == kind)
            .filter(|(_, deposit)| side.danger(deposit.place, DANGER_M).is_none())
            .filter_map(|(i, deposit)| {
                let way = haul(side, &homes, deposit.place).filter(|way| *way <= reach)?;
                let walk = xz_distance(from, deposit.place) * 0.3;
                Some((i, way + walk + crowd[i] as f32 * 4.0))
            })
            .min_by(|a, b| a.1.total_cmp(&b.1))?;
        crowd[i] += 1;
        Some(side.deposits[i])
    };
    let mut find = |from: Vec3, kind: ResourceKind| {
        best(from, kind, DIG_REACH_M).or_else(|| best(from, kind, FAR_DIG_REACH_M))
    };
    let mut orders = Vec::new();
    for worker in side.workers().filter(|unit| unit.task == Task::Idle) {
        let kinds = if digging < wanted {
            [ResourceKind::Crystal, ResourceKind::Ore]
        } else {
            [ResourceKind::Ore, ResourceKind::Crystal]
        };
        let deposit = kinds
            .into_iter()
            .find_map(|kind| find(worker.place(), kind));
        if let Some(deposit) = deposit {
            digging += usize::from(deposit.kind == ResourceKind::Crystal);
            orders.push((worker.entity, deposit));
        }
    }
    let (from, to) = if digging < wanted {
        (ResourceKind::Ore, ResourceKind::Crystal)
    } else {
        (ResourceKind::Crystal, ResourceKind::Ore)
    };
    let change = side
        .workers()
        .find(|unit| unit.task == Task::Digs(from) && !unit.is_loaded)
        .filter(|_| digging < wanted || digging > wanted + 1);
    if let Some(worker) = change
        && let Some(deposit) = find(worker.place(), to)
    {
        orders.push((worker.entity, deposit));
    }
    let orders = orders
        .into_iter()
        .map(|(worker, deposit)| {
            let state = HarvestState::MovingToResource;
            (
                worker,
                UnitQueuedOrder::Harvest {
                    target: deposit.entity,
                    state,
                },
            )
        })
        .collect::<Vec<_>>();
    let nothing = orders.is_empty();
    (!nothing)
        .then_some(PlayerCommand::Orders {
            orders,
            queue: false,
        })
        .into_iter()
        .collect()
}

/// No site stays without a worker.
fn man_sites(side: &Side) -> Vec<PlayerCommand> {
    let mut called = Vec::new();
    let mut orders = Vec::new();
    for site in side.buildings.iter().filter(|building| building.is_site) {
        if side.danger(site.place, DANGER_M).is_some() {
            continue;
        }
        if side
            .workers()
            .any(|worker| worker.task == Task::Builds(site.entity))
        {
            continue;
        }
        let worker = side
            .workers()
            .filter(|worker| {
                !matches!(worker.task, Task::Builds(_)) && !called.contains(&worker.entity)
            })
            .min_by(|a, b| {
                xz_distance(a.place(), site.place).total_cmp(&xz_distance(b.place(), site.place))
            });
        if let Some(worker) = worker {
            called.push(worker.entity);
            orders.push((worker.entity, UnitQueuedOrder::Construct(site.entity)));
        }
    }
    let nothing = orders.is_empty();
    (!nothing)
        .then_some(PlayerCommand::Orders {
            orders,
            queue: false,
        })
        .into_iter()
        .collect()
}

fn train_worker(
    side: &Side,
    skill: &Skill,
    senses: &Senses,
    purse: &mut Purse,
) -> Option<PlayerCommand> {
    let def = registry::entity("Worker")?;
    let cost = faction_unit_cost(Some(side.faction), def.cost);
    let producers = producers_of(side, def.id);
    let coming = producers
        .iter()
        .map(|producer| {
            senses
                .queue
                .of(*producer)
                .filter(|job| job.product == def.id)
                .count()
        })
        .sum::<usize>();
    let is_enough = side.workers().count() + coming >= skill.workers || coming >= producers.len();
    if is_enough || !purse.holds(cost, registry::Cost::default()) {
        return None;
    }
    purse.pay(cost);
    Some(PlayerCommand::Train {
        producers,
        product: def.id,
        count: 1,
    })
}

/// Whether there is ore that its workers can reach.
fn can_dig(side: &Side) -> bool {
    let homes = drop_offs(side);
    side.deposits
        .iter()
        .filter(|deposit| deposit.kind == ResourceKind::Ore)
        .any(|deposit| haul(side, &homes, deposit.place).is_some())
}

/// Whether it has a worker or is about to get one.
fn has_worker(side: &Side, senses: &Senses) -> bool {
    let mut jobs = senses.queue.0.iter();
    side.workers().next().is_some()
        || jobs.any(|job| job.team == side.team && job.product == "Worker")
}

/// Whether a side has money for more units, or a way to come by some.
pub(super) fn can_grow(side: &Side, senses: &Senses) -> bool {
    let ore = senses.economies.get(side.team).ore;
    let has_worker = has_worker(side, senses) || ore >= price_of("Worker");
    ore as f32 >= HOPELESS || (has_worker && can_dig(side))
}

fn price_of(id: &str) -> i32 {
    registry::entity(id).map_or(0, |def| def.cost.ore)
}

/// Whether a side has nothing left to win with: no army worth the name, and no command center or
/// no way to come by any money.
pub(super) fn is_hopeless(side: &Side, senses: &Senses) -> bool {
    let ore = senses.economies.get(side.team).ore;
    let can_build = has_worker(side, senses) && ore >= price_of("CommandCenter");
    let has_home = side.count("CommandCenter") > 0 || can_build;
    let is_beaten = army::strength(side) < HOPELESS && !(has_home && can_grow(side, senses));
    is_beaten && senses.may_surrender()
}

/// Without income a side turns what it can spare into ore: for a new worker, or for a last army when
/// there is nothing left to dig.
fn sell_off(side: &Side, senses: &Senses, purse: &Purse) -> Option<PlayerCommand> {
    // Nothing can be bought for crystal alone.
    let can_dig = can_dig(side);
    let enough = if side.has("VehicleFactory") { 700 } else { 150 };
    if purse.0.ore >= enough || (can_dig && has_worker(side, senses)) {
        return None;
    }
    let is_spare = |building: &&OwnBuilding| match building.def.id {
        "Barracks" | "VehicleFactory" => side.count(building.def.id) > 1,
        "Refinery" => !can_dig,
        "CommandCenter" | "PowerReactor" | "AdvancedReactorPlant" => false,
        _ => true,
    };
    let building = side
        .buildings
        .iter()
        .filter(|building| !building.is_site)
        .filter(is_spare)
        .max_by_key(|building| building.def.cost.ore)?;
    Some(PlayerCommand::Buildings {
        buildings: vec![building.entity],
        action: BuildingAction::Sell,
    })
}

fn producers_of(side: &Side, product: &str) -> Vec<Entity> {
    let Some(faction) = faction_def(side.faction) else {
        return Vec::new();
    };
    side.buildings
        .iter()
        .filter(|building| !building.is_site && faction.can_produce(building.def.id, product))
        .map(|building| building.entity)
        .collect()
}

fn repair(side: &Side, purse: &mut Purse) -> Option<PlayerCommand> {
    let building = side
        .buildings
        .iter()
        .filter(|building| {
            !building.is_site && !building.is_in_repair && building.health < REPAIR_BELOW
        })
        .min_by(|a, b| a.health.total_cmp(&b.health))?;
    let health = Health {
        current: building.health,
        max: 1.0,
    };
    let cost = structure_repair_cost(building.def, &health);
    if !purse.holds(
        cost,
        registry::Cost {
            ore: 300,
            crystal: 0,
        },
    ) {
        return None;
    }
    purse.pay(cost);
    Some(PlayerCommand::Buildings {
        buildings: vec![building.entity],
        action: BuildingAction::Repair,
    })
}

/// The best tower of a faction.
fn great_gun(faction: SkirmishFaction) -> &'static str {
    match faction {
        SkirmishFaction::Alliance => "LanceBeamDefenseTower",
        SkirmishFaction::Demon => "RailCannonBunker",
        SkirmishFaction::Chaos => "ArcCoilDefenseTower",
    }
}

/// What the base should have by now, most important first.
fn goals(side: &Side, skill: &Skill, mind: &Mind, ore: i32) -> Vec<(&'static str, usize)> {
    let minutes = side.clock / 60.0;
    let fears_aircraft = side.seen.iter().chain(mind.known.values()).any(|sighting| {
        sighting.def.domain == registry::MoveDomain::Air || sighting.def.id == "AircraftFactory"
    });
    let guns = skill.guns.min((minutes * 0.6) as usize);
    let tech = if side.clock < skill.tech_from {
        0
    } else {
        skill.tech
    };
    // Refineries beside empty fields do not count.
    let dry = side
        .buildings
        .iter()
        .filter(|building| building.def.id == "Refinery")
        .filter(|refinery| {
            let is_near = |place: Vec3| xz_distance(refinery.place, place) < SERVED_M;
            !side.deposits.iter().any(|deposit| is_near(deposit.place))
        })
        .count();
    let mut goals = vec![
        ("CommandCenter", 1),
        ("PowerReactor", 1),
        ("Refinery", 1),
        ("Barracks", 1),
        ("VehicleFactory", 1),
    ];
    if guns >= 1 {
        goals.push(("AntiGroundTurret", 1));
    }
    if fears_aircraft {
        goals.push(("AntiAirTurret", 1 + guns / 3));
    }
    if tech >= 1 {
        goals.push(("RadarUplink", 1));
    }
    if skill.refineries >= 2 && minutes > 2.5 {
        goals.push(("Refinery", 2 + dry));
    }
    if tech >= 2 {
        goals.push(("TechLab", 1));
    }
    if tech >= 1 {
        goals.push(("AircraftFactory", 1));
    }
    if guns >= 3 {
        goals.push(("AntiGroundTurret", 2));
        goals.push((great_gun(side.faction), guns - 2));
    }
    if ore > 3500 && skill.tech >= 2 {
        goals.push(("VehicleFactory", 2));
        goals.push(("Barracks", 2));
    }
    if skill.refineries >= 3 && minutes > 7.0 {
        goals.push(("Refinery", 3 + dry));
    }
    if side.faction == SkirmishFaction::Alliance && skill.tech >= 2 && minutes > 6.0 {
        goals.push(("RepairPad", 1));
    }
    goals
}

/// The buildings it wants and may build, most important first. A power plant takes the place of
/// one that would starve the base.
fn next_buildings(
    side: &Side,
    skill: &Skill,
    mind: &Mind,
    economy: &TeamEconomy,
) -> impl Iterator<Item = &'static registry::EntityDef> {
    let builds = |id: &str| faction_def(side.faction).is_some_and(|it| it.can_construct(id));
    let gets_crystal = side
        .workers()
        .any(|worker| worker.task == Task::Digs(ResourceKind::Crystal));
    let mut wanted = goals(side, skill, mind, economy.ore)
        .into_iter()
        .filter(|(id, count)| side.count(id) < *count && builds(id))
        .filter_map(|(id, _)| registry::entity(id))
        .filter(|def| gets_crystal || economy.crystal >= def.cost.crystal)
        .filter(|def| side.can_have(def))
        .map(Some)
        .collect::<Vec<_>>();
    if wanted.is_empty() {
        // Power may still be short.
        wanted.push(None);
    }
    let in_work = side
        .buildings
        .iter()
        .filter(|building| building.is_site)
        .map(|building| building.def.power_delta)
        .sum::<i32>();
    let spare = economy.power_capacity - economy.power_used + in_work;
    let has_power = side.has("PowerReactor");
    let plant = ["AdvancedReactorPlant", "PowerReactor"]
        .into_iter()
        .filter(|id| builds(id))
        .filter_map(registry::entity)
        .find(|def| side.can_have(def) && economy.can_afford(def.cost))
        .or(registry::entity("PowerReactor"));
    wanted.into_iter().filter_map(move |def| {
        let needs = def.map_or(0, |def| def.power_delta.min(0));
        if has_power && spare + needs < 0 {
            plant
        } else {
            def
        }
    })
}

/// Where to put a building: refineries next to ore, guns in front, the rest beside the command
/// center. Behind it is the ore.
fn site_for(side: &Side, def: &'static registry::EntityDef, senses: &Senses) -> Option<Vec3> {
    let front = side.front();
    let right = Vec3::new(-front.z, 0.0, front.x);
    let count = side.count(def.id) as i32;
    let (ahead, aside) = match def.id {
        "Refinery" => return refinery_site(side, def, senses),
        "PowerReactor" | "AdvancedReactorPlant" => (0.0, -8.5 - count as f32 * 6.0),
        "Barracks" => (6.5, 5.5 - count as f32 * 9.0),
        "VehicleFactory" => (7.0, -5.5 + count as f32 * 12.0),
        "AircraftFactory" => (8.0, -15.0),
        "RadarUplink" => (0.0, 15.0),
        "TechLab" => (8.0, 14.0),
        "RepairPad" => (16.0, -6.0),
        "CommandCenter" => (0.0, 0.0),
        // Guns: a wide front, those against aircraft further back.
        _ => {
            let ahead = if def.weapon.is_some_and(|weapon| weapon.can_attack_ground) {
                12.0
            } else {
                4.0
            };
            (ahead, [0.0, -7.0, 7.0, -12.0, 12.0][count as usize % 5])
        }
    };
    let wanted = side.home + front * ahead + right * aside;
    senses.sites.find(side.team, def, wanted, GATE_YAW, LANE_M)
}

/// Whether an enemy started closer to a place.
fn belongs_to_enemy(side: &Side, place: Vec3) -> bool {
    let home = xz_distance(side.home, place);
    side.enemy_starts
        .iter()
        .any(|enemy| xz_distance(*enemy, place) < home)
}

/// The nearest field that has no refinery of its own yet and does not belong to an enemy.
fn refinery_site(side: &Side, def: &'static registry::EntityDef, senses: &Senses) -> Option<Vec3> {
    let is_served = |place: Vec3| {
        side.buildings
            .iter()
            .any(|other| other.def.id == "Refinery" && xz_distance(other.place, place) < SERVED_M)
    };
    let deposit = side
        .deposits
        .iter()
        .filter(|deposit| !is_served(deposit.place) && !belongs_to_enemy(side, deposit.place))
        .min_by(|a, b| {
            xz_distance(side.home, a.place).total_cmp(&xz_distance(side.home, b.place))
        })?;
    let field = side
        .deposits
        .iter()
        .filter(|other| xz_distance(other.place, deposit.place) < FIELD_M)
        .map(|other| other.place)
        .collect::<Vec<_>>();
    let middle = field.iter().copied().sum::<Vec3>() / field.len() as f32;
    let way = (side.home - middle).with_y(0.0);
    let place = if way.length() < HOME_FIELD_M {
        // The command center takes this ore too. The refinery stands beside the way there.
        side.home + Vec3::new(-way.z, 0.0, way.x).normalize_or_zero() * 8.5
    } else {
        middle + way.normalize() * 3.0
    };
    senses.sites.find(side.team, def, place, GATE_YAW, LANE_M)
}

/// How an army should be made up, by price. Units against aircraft are wanted when there are any.
fn mix(faction: SkirmishFaction) -> &'static [(&'static str, f32)] {
    match faction {
        SkirmishFaction::Alliance => &[
            ("LightRifleInfantry", 0.9),
            ("RocketInfantry", 1.2),
            ("ScoutRover", 0.7),
            ("Tank", 3.0),
            ("MobileRepairCrawler", 0.4),
            ("SiegeArtilleryVehicle", 1.2),
            ("RailgunTank", 2.4),
            ("Helicopter", 1.4),
        ],
        SkirmishFaction::Demon => &[
            ("LightRifleInfantry", 0.7),
            ("RocketInfantry", 0.9),
            ("GrenadierTrooper", 1.2),
            ("FlameAssaultBuggy", 1.2),
            ("Tank", 2.6),
            ("SiegeDrillTank", 1.6),
            ("HammerSiegeTank", 1.4),
            ("HeavySiegeWalker", 2.6),
            ("BomberVTOL", 1.1),
            ("SiegeAirship", 1.2),
        ],
        SkirmishFaction::Chaos => &[
            ("LightRifleInfantry", 0.7),
            ("RocketInfantry", 1.2),
            ("MirageScoutTank", 1.2),
            ("Tank", 2.4),
            ("TeslaCrawlerMk2", 2.0),
            ("MobileShieldProjector", 0.5),
            ("RailArtilleryWalker", 1.2),
            ("LanceBeamTank", 2.4),
            ("Drone", 1.0),
            ("RocketGunship", 1.6),
        ],
    }
}

/// How well a weapon does against what is known of the enemy. 1 is ordinary.
fn answer(def: &registry::EntityDef, enemies: &[(registry::Armour, f32)]) -> f32 {
    let Some(weapon) = def.weapon else {
        return 1.0;
    };
    let total = enemies.iter().map(|(_, value)| value).sum::<f32>();
    if total <= 0.0 {
        return 1.0;
    }
    enemies
        .iter()
        .map(|(armour, value)| {
            let reaches = match armour {
                registry::Armour::Air => weapon.can_attack_air,
                _ => weapon.can_attack_ground,
            };
            let effect = if reaches {
                weapon.kind.against(*armour)
            } else {
                0.0
            };
            effect * value / total
        })
        .sum::<f32>()
        .max(0.15)
}

/// Keeps the factories busy with what the army lacks most.
fn train(
    side: &Side,
    mind: &mut Mind,
    skill: &Skill,
    senses: &Senses,
    purse: &mut Purse,
    saving: registry::Cost,
) -> Vec<PlayerCommand> {
    let Some(faction) = faction_def(side.faction) else {
        return Vec::new();
    };
    if skill.holds_back(mind.waves)
        && army::strength(side) > skill.next_wave(mind) * 1.5
        && army::size(side) >= skill.band
    {
        return Vec::new();
    }
    let enemies = side
        .seen
        .iter()
        .chain(mind.known.values())
        .map(|sighting| (sighting.def.armour, price(sighting.def)))
        .collect::<Vec<_>>();
    let sum = |armour: Option<registry::Armour>| {
        enemies
            .iter()
            .filter(|(other, _)| armour.is_none_or(|armour| armour == *other))
            .map(|(_, value)| value)
            .sum::<f32>()
    };
    let air = sum(Some(registry::Armour::Air)) / sum(None).max(1.0);
    let wish = |def: &registry::EntityDef| {
        let only_air = def.weapon.is_some_and(|weapon| !weapon.can_attack_ground);
        if only_air {
            return air * 5.0;
        }
        let share = mix(side.faction).iter().find(|(id, _)| *id == def.id);
        let share = share.map_or(0.0, |(_, share)| *share);
        share * mind.taste.liking(def.id) * answer(def, &enemies)
    };
    let mut army = side
        .units
        .iter()
        .map(|unit| (unit.def.id, price(unit.def)))
        .chain(
            (senses.queue.0.iter().filter(|job| job.team == side.team))
                .filter_map(|job| Some((job.product, price(registry::entity(job.product)?)))),
        )
        .filter(|(id, _)| *id != "Worker")
        .collect::<Vec<_>>();
    let available = side
        .buildings
        .iter()
        .filter(|building| !building.is_site)
        .filter_map(|building| faction.production_for(building.def.id))
        .flatten()
        .filter_map(|id| registry::entity(id))
        .filter(|def| side.can_have(def))
        .map(|def| (def, wish(def)))
        .collect::<Vec<_>>();
    let wishes = available
        .iter()
        .map(|(_, wish)| wish)
        .sum::<f32>()
        .max(0.01);

    let mut told = Vec::new();
    for building in side.buildings.iter().filter(|building| !building.is_site) {
        let Some(products) = faction.production_for(building.def.id) else {
            continue;
        };
        let is_resting = mind
            .rested
            .get(&building.entity)
            .is_some_and(|until| side.clock < *until);
        if is_resting || senses.queue.length(building.entity) > 0 {
            continue;
        }
        let total = army.iter().map(|(_, value)| value).sum::<f32>().max(1.0);
        let lacking = |def: &registry::EntityDef, wish: f32| {
            let have = army
                .iter()
                .filter(|(id, _)| *id == def.id)
                .map(|(_, value)| value);
            wish / wishes - have.sum::<f32>() / total
        };
        // Ore always comes in, crystal does not.
        let has_crystal = |def: &registry::EntityDef| {
            faction_unit_cost(Some(side.faction), def.cost).crystal <= purse.0.crystal
        };
        let best = available
            .iter()
            .filter(|(def, wish)| *wish > 0.0 && products.contains(&def.id))
            .filter(|(def, _)| has_crystal(def))
            .map(|(def, wish)| (*def, lacking(def, *wish)))
            .max_by(|a, b| a.1.total_cmp(&b.1));
        let Some((def, lack)) = best else {
            continue;
        };
        let cost = faction_unit_cost(Some(side.faction), def.cost);
        // Of what it has enough of already it makes more only when money lies around.
        let besides = if lack < -0.04 {
            registry::Cost {
                ore: saving.ore + 2500,
                crystal: saving.crystal,
            }
        } else {
            saving
        };
        if !purse.holds(cost, besides) {
            continue;
        }
        purse.pay(cost);
        army.push((def.id, price(def)));
        let rest = def.build_seconds + skill.training_pause;
        mind.rested.insert(building.entity, side.clock + rest);
        told.push(PlayerCommand::Train {
            producers: vec![building.entity],
            product: def.id,
            count: 1,
        });
    }
    told
}
