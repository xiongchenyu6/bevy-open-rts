//! The base of a computer player: workers, buildings and training.

use super::*;

/// A building is repaired below this share of its health.
const REPAIR_BELOW: f32 = 0.75;
/// Workers dig no further than this from a building that takes the ore.
const DIG_REACH_M: f32 = 26.0;
/// When there is nothing left close to the base they go so far, but not to fields of an enemy.
const FAR_DIG_REACH_M: f32 = 75.0;
/// Deposits this close to each other are one field.
const FIELD_M: f32 = 11.0;

/// Money that is not spoken for yet in this round.
struct Purse(registry::Cost);

impl Purse {
    fn holds(&self, cost: registry::Cost, besides: registry::Cost) -> bool {
        self.0.ore >= cost.ore + besides.ore && self.0.crystal >= cost.crystal + besides.crystal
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
    told.extend(dig(side, skill, economy.crystal));
    told.extend(man_sites(side));
    told.extend(train_worker(side, skill, senses, &mut purse));
    told.extend(repair(side, &mut purse));

    let mut saving = registry::Cost::default();
    let sites = side
        .buildings
        .iter()
        .filter(|building| building.is_site)
        .count();
    if let Some(def) = next_building(side, skill, mind, economy) {
        if !purse.holds(def.cost, registry::Cost::default()) {
            saving = def.cost;
        } else if sites < skill.sites
            && let Some(place) = site_for(side, def, senses)
        {
            purse.pay(def.cost);
            told.push(PlayerCommand::Place {
                builders: Vec::new(),
                structure: def.id,
                place,
                yaw: GATE_YAW,
            });
        }
    }
    // An enemy at the gate is more urgent than the next building, and so is having no army at all.
    let least = if skill.tech == 0 {
        0.0
    } else {
        300.0 + side.clock * 5.0
    };
    if army::threat(side).is_some() || army::strength(side) < least {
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

/// Sends idle workers to the deposits, and changes one over when the balance is wrong.
fn dig(side: &Side, skill: &Skill, crystal: i32) -> Vec<PlayerCommand> {
    let wanted = crystal_diggers(side, skill, crystal);
    let mut digging = side
        .workers()
        .filter(|unit| unit.task == Task::Digs(ResourceKind::Crystal))
        .count();
    let homes = side
        .buildings
        .iter()
        .filter(|building| {
            !building.is_site
                && is_resource_dropoff_structure(&Structure {
                    id: building.def.id,
                })
        })
        .map(|building| building.place)
        .collect::<Vec<_>>();
    let mut crowd = side
        .deposits
        .iter()
        .map(|deposit| deposit.workers)
        .collect::<Vec<_>>();
    let mut best = |from: Vec3, kind: Option<ResourceKind>, reach: f32| {
        let (i, _) = side
            .deposits
            .iter()
            .enumerate()
            .filter(|(_, deposit)| kind.is_none_or(|kind| kind == deposit.kind))
            .filter_map(|(i, deposit)| {
                let way = homes
                    .iter()
                    .map(|home| xz_distance(*home, deposit.place))
                    .min_by(f32::total_cmp)
                    .filter(|way| *way <= reach)?;
                if way > DIG_REACH_M && belongs_to_enemy(side, deposit.place) {
                    return None;
                }
                let walk = xz_distance(from, deposit.place) * 0.3;
                Some((i, way + walk + crowd[i] as f32 * 4.0))
            })
            .min_by(|a, b| a.1.total_cmp(&b.1))?;
        crowd[i] += 1;
        Some(side.deposits[i])
    };
    let mut orders = Vec::new();
    for worker in side.workers().filter(|unit| unit.task == Task::Idle) {
        let kind = (digging < wanted).then_some(ResourceKind::Crystal);
        let deposit = kind
            .and_then(|kind| best(worker.place(), Some(kind), DIG_REACH_M))
            .or_else(|| best(worker.place(), Some(ResourceKind::Ore), DIG_REACH_M))
            .or_else(|| best(worker.place(), None, DIG_REACH_M))
            .or_else(|| best(worker.place(), None, FAR_DIG_REACH_M));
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
        && let Some(deposit) = best(worker.place(), Some(to), DIG_REACH_M)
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
    if skill.tech >= 1 {
        goals.push(("RadarUplink", 1));
    }
    if skill.refineries >= 2 && minutes > 2.5 {
        goals.push(("Refinery", 2));
    }
    if skill.tech >= 2 {
        goals.push(("TechLab", 1));
    }
    if skill.tech >= 1 {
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
        goals.push(("Refinery", 3));
    }
    if side.faction == SkirmishFaction::Alliance && skill.tech >= 2 && minutes > 6.0 {
        goals.push(("RepairPad", 1));
    }
    goals
}

/// The next building it wants and may build; power first when the next one would starve the base.
fn next_building(
    side: &Side,
    skill: &Skill,
    mind: &Mind,
    economy: &TeamEconomy,
) -> Option<&'static registry::EntityDef> {
    let faction = faction_def(side.faction)?;
    let next = goals(side, skill, mind, economy.ore)
        .into_iter()
        .filter(|(id, count)| side.count(id) < *count && faction.can_construct(id))
        .filter_map(|(id, _)| registry::entity(id))
        .find(|def| side.can_have(def));
    let in_work = side
        .buildings
        .iter()
        .filter(|building| building.is_site)
        .map(|building| building.def.power_delta)
        .sum::<i32>();
    let spare = economy.power_capacity - economy.power_used + in_work;
    if spare + next.map_or(0, |def| def.power_delta.min(0)) >= 0 || !side.has("PowerReactor") {
        return next;
    }
    ["AdvancedReactorPlant", "PowerReactor"]
        .into_iter()
        .filter(|id| faction.can_construct(id))
        .filter_map(registry::entity)
        .find(|def| side.can_have(def) && economy.can_afford(def.cost))
        .or(registry::entity("PowerReactor"))
}

/// Where to put a building: refineries next to ore, guns in front, the rest around the middle.
fn site_for(side: &Side, def: &'static registry::EntityDef, senses: &Senses) -> Option<Vec3> {
    let front = side.front();
    let right = Vec3::new(-front.z, 0.0, front.x);
    let count = side.count(def.id) as i32;
    let (ahead, aside) = match def.id {
        "Refinery" => return refinery_site(side, def, senses),
        "PowerReactor" | "AdvancedReactorPlant" => (-7.0, 5.0 - count as f32 * 4.6),
        "Barracks" => (6.5, 5.5 - count as f32 * 9.0),
        "VehicleFactory" => (7.0, -5.5 + count as f32 * 12.0),
        "AircraftFactory" => (-8.0, -7.0),
        "RadarUplink" => (0.0, 8.5),
        "TechLab" => (-9.0, 7.0),
        "RepairPad" => (2.0, -10.0),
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
    senses.sites.find(side.team, def, wanted, GATE_YAW)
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
            .any(|other| other.def.id == "Refinery" && xz_distance(other.place, place) < 12.0)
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
    let towards_home = (side.home - middle).normalize_or_zero();
    senses
        .sites
        .find(side.team, def, middle + towards_home * 3.0, GATE_YAW)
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
    if !skill.all_in && army::strength(side) > skill.next_wave(mind.waves) * 2.0 {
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
        share.map_or(0.0, |(_, share)| *share) * answer(def, &enemies)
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
        let best = available
            .iter()
            .filter(|(def, wish)| *wish > 0.0 && products.contains(&def.id))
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
