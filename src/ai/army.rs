//! How a computer player fights: it gathers in front of the base, attacks in waves that arrive
//! together, comes back when it is beaten, and defends what is attacked.

use super::*;

/// Armed enemies this close to a building are a threat to it.
const ALARM_M: f32 = 15.0;
/// Buildings further away from home than this are outposts. The army at home goes out for them
/// only when it is so many times stronger than the intruders.
const BASE_M: f32 = 24.0;
const OUTPOST_ODDS: f32 = 1.3;
/// A unit this close to where it should be is there.
const CLOSE_M: f32 = 7.0;
/// Attacks gather this far in front of their target.
const STAGING_M: f32 = 21.0;
/// Seconds that an attack waits for its last units.
const STAGING_SECONDS: f32 = 22.0;
/// An attack in which nobody fights or marches any more is over after so many seconds.
const IDLE_SECONDS: f32 = 25.0;
/// An attack that has brought no building down for so long is over too.
const FRUITLESS_SECONDS: f32 = 150.0;
/// A beaten attack has lost all but this share of its strength, or sees so much more against it.
const BEATEN: f32 = 0.35;
const OUTNUMBERED: f32 = 2.0;

/// Units that have been sent out together.
#[derive(Clone, Debug)]
pub(super) struct Attack {
    pub(super) units: Vec<Entity>,
    pub(super) strength: f32,
    target: Vec3,
    /// Where they wait for each other.
    staging: Option<Vec3>,
    /// When the first ones got there, as a negative number, or when the attack began.
    since: f32,
    /// When one of them last fought or was on its way.
    active: f32,
    /// When a building of the enemy last fell, and how many were known then.
    progress: f32,
    standing: usize,
}

/// An attack as a saved match keeps it.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub(super) struct AttackNote {
    units: Vec<StableId>,
    strength: f32,
    target: [f32; 3],
    staging: Option<[f32; 3]>,
    since: f32,
    active: f32,
    progress: f32,
    standing: usize,
}

impl Attack {
    pub(super) fn note(&self, name: impl Fn(Entity) -> Option<StableId>) -> AttackNote {
        AttackNote {
            units: self.units.iter().filter_map(|unit| name(*unit)).collect(),
            strength: self.strength,
            target: self.target.to_array(),
            staging: self.staging.map(|place| place.to_array()),
            since: self.since,
            active: self.active,
            progress: self.progress,
            standing: self.standing,
        }
    }
}

impl AttackNote {
    pub(super) fn attack(&self, find: impl Fn(StableId) -> Option<Entity>) -> Attack {
        Attack {
            units: self.units.iter().filter_map(|unit| find(*unit)).collect(),
            strength: self.strength,
            target: self.target.into(),
            staging: self.staging.map(Vec3::from_array),
            since: self.since,
            active: self.active,
            progress: self.progress,
            standing: self.standing,
        }
    }

    pub(super) fn is_sound(&self) -> bool {
        let places = self.target.iter().chain(self.staging.iter().flatten());
        let numbers = [self.strength, self.since, self.active, self.progress];
        places.chain(&numbers).all(|number| number.is_finite())
    }
}

pub(super) fn decide(
    side: &Side,
    mind: &mut Mind,
    skill: &Skill,
    senses: &Senses,
    search: &mut NavSearch,
) -> Vec<PlayerCommand> {
    let mut told = Vec::new();
    if skill.goes_out {
        told.extend(scout(side, mind, senses));
        told.extend(capture(side, senses));
        told.extend(fill_bunkers(side));
    }
    if skill.powers {
        told.extend(use_powers(side, senses));
    }
    let busy_out = mind
        .attack
        .as_ref()
        .map_or(Vec::new(), |attack| attack.units.clone());
    let reserve = side
        .units
        .iter()
        .filter(|unit| fights(unit) && !busy_out.contains(&unit.entity))
        .filter(|unit| Some(unit.entity) != mind.scout && unit.task != Task::Busy)
        .collect::<Vec<_>>();
    if let Some(threat) = threat(side) {
        told.extend(defend(side, mind, threat, &reserve, senses));
    } else {
        told.extend(gather(side, &reserve, senses));
    }
    told.extend(lead_attack(side, mind, skill, senses));
    if mind.attack.is_some() {
        if threat(side).is_none() {
            told.extend(reinforce(mind, skill, &reserve, senses));
        }
        mind.calm_since = Some(side.clock);
        return told;
    }
    let calm_since = *mind.calm_since.get_or_insert(side.clock);
    let mut waited = side.clock - (calm_since + skill.rest).max(skill.peace);
    if waited >= 0.0 && !base::can_grow(side, senses) {
        // Nobody will join them any more.
        waited += LONGEST_WAIT * 2.0;
    }
    if waited >= 0.0
        && worth(&reserve) >= skill.enough(mind, waited)
        && reserve.len() >= skill.enough_units(waited)
        && threat(side).is_none()
    {
        let units = if skill.holds_back(mind.waves) {
            worth_as_much(reserve, skill.next_wave(mind), skill.band)
        } else {
            reserve
        };
        told.extend(start_attack(side, mind, &units, senses, search));
    }
    told
}

fn worth(units: &[&OwnUnit]) -> f32 {
    units.iter().map(|unit| price(unit.def)).sum()
}

/// The first units that are worth so much together, and at least `band` of them.
fn worth_as_much<'a>(units: Vec<&'a OwnUnit>, wanted: f32, band: usize) -> Vec<&'a OwnUnit> {
    let mut sum = 0.0;
    let mut chosen = Vec::new();
    for unit in units {
        if sum >= wanted && chosen.len() >= band {
            break;
        }
        sum += price(unit.def);
        chosen.push(unit);
    }
    chosen
}

/// Whether a unit belongs to the army.
fn fights(unit: &OwnUnit) -> bool {
    let def = unit.def;
    def.speed > 0.0
        && (def.weapon.is_some() || def.aura_radius > 0.0 || def.support_shield_radius > 0.0)
}

pub(super) fn size(side: &Side) -> usize {
    side.units.iter().filter(|unit| fights(unit)).count()
}

/// What the army is worth.
pub(super) fn strength(side: &Side) -> f32 {
    side.units
        .iter()
        .filter(|unit| fights(unit))
        .map(|unit| price(unit.def))
        .sum()
}

/// What the units of enemies around a place are worth.
fn intruders(side: &Side, place: Vec3) -> f32 {
    side.seen
        .iter()
        .filter(|enemy| !enemy.is_building && xz_distance(enemy.place, place) < ALARM_M)
        .map(|enemy| price(enemy.def))
        .sum()
}

/// The place of the armed enemy closest to the base, if one is close to a building.
pub(super) fn threat(side: &Side) -> Option<Vec3> {
    let guards = side
        .units
        .iter()
        .filter(|unit| fights(unit) && xz_distance(unit.place(), side.home) < BASE_M * 1.5)
        .map(|unit| price(unit.def))
        .sum::<f32>();
    side.seen
        .iter()
        .filter(|enemy| !enemy.is_building && enemy.def.weapon.is_some())
        .filter(|enemy| {
            side.buildings.iter().any(|building| {
                let is_outpost = xz_distance(building.place, side.home) > BASE_M;
                xz_distance(building.place, enemy.place) < ALARM_M + building.def.radius
                    && (!is_outpost || guards > intruders(side, enemy.place) * OUTPOST_ODDS)
            })
        })
        .min_by(|a, b| xz_distance(side.home, a.place).total_cmp(&xz_distance(side.home, b.place)))
        .map(|enemy| enemy.place)
}

/// Sends units in formation. Those without a gun stand in the last rows.
fn march(units: &[&OwnUnit], to: Vec3, senses: &Senses) -> Option<PlayerCommand> {
    if units.is_empty() {
        return None;
    }
    let members = units
        .iter()
        .map(|unit| FormationMember::from_unit(&unit.transform, &unit.unit))
        .collect::<Vec<_>>();
    let places = formation_places(&members, to, &senses.grid, *senses.bounds);
    let orders = units
        .iter()
        .zip(places)
        .map(|(unit, place)| (unit.entity, UnitQueuedOrder::AttackMove(place)))
        .collect();
    Some(PlayerCommand::Orders {
        orders,
        queue: false,
    })
}

/// Where the army waits: in front of the base, on the side of the enemy.
fn gathering_place(side: &Side, senses: &Senses) -> Vec3 {
    let wanted = side.home + side.front() * 12.0;
    let wanted = senses.bounds.clamp_ground_point(wanted, 3.0);
    senses
        .grid
        .free_place(side.home + side.front() * 4.0, Plot::disc(wanted, 1.2), &[])
}

fn gather(side: &Side, reserve: &[&OwnUnit], senses: &Senses) -> Option<PlayerCommand> {
    let place = gathering_place(side, senses);
    // The more there are, the more room they take.
    let reach = CLOSE_M + (reserve.len() as f32).sqrt();
    let late = reserve
        .iter()
        .copied()
        .filter(|unit| unit.task == Task::Idle && xz_distance(unit.place(), place) > reach)
        .collect::<Vec<_>>();
    march(&late, place, senses)
}

/// Everybody at home goes for the intruder. When they are too weak for that, the attack comes back,
/// unless it is already at its target.
fn defend(
    side: &Side,
    mind: &mut Mind,
    threat: Vec3,
    reserve: &[&OwnUnit],
    senses: &Senses,
) -> Option<PlayerCommand> {
    let mut called = reserve.to_vec();
    let is_base = xz_distance(threat, side.home) < BASE_M + ALARM_M;
    if worth(reserve) < intruders(side, threat)
        && let Some(attack) = &mind.attack
        && (attack.staging.is_some() || is_base)
    {
        let members = side.units.iter();
        let members = members.filter(|unit| attack.units.contains(&unit.entity));
        let members = members.collect::<Vec<_>>();
        let is_there = |unit: &&&OwnUnit| xz_distance(unit.place(), attack.target) < STAGING_M;
        if members.iter().filter(is_there).count() * 2 < members.len() {
            called.extend(members);
            mind.attack = None;
        }
    }
    called.retain(|unit| match unit.task {
        Task::Fights | Task::Busy => false,
        Task::Marches(to) => xz_distance(to, threat) > CLOSE_M,
        _ => unit.def.weapon.is_some(),
    });
    march(&called, threat, senses)
}

/// The building an attack should go for: the nearest one it knows. Otherwise it searches, first
/// where enemies started.
fn next_target(side: &Side, mind: &Mind, from: Vec3) -> Option<Vec3> {
    let known = mind
        .known
        .values()
        .map(|building| (building.place, xz_distance(from, building.place)))
        .min_by(|a, b| a.1.total_cmp(&b.1))
        .map(|(place, _)| place);
    known.or_else(|| {
        let starts = side.enemy_starts.iter().copied();
        let fields = side.deposits.iter().step_by(5).map(|field| field.place);
        let others = side.neutral.iter().map(|building| building.place);
        let places = starts.chain(fields).chain(others).collect::<Vec<_>>();
        places.get(mind.searched % places.len().max(1)).copied()
    })
}

fn start_attack(
    side: &Side,
    mind: &mut Mind,
    units: &[&OwnUnit],
    senses: &Senses,
    search: &mut NavSearch,
) -> Option<PlayerCommand> {
    let from = gathering_place(side, senses);
    let target = next_target(side, mind, from)?;
    let to = Destination {
        target: Plot::point(target),
        within: 5.0,
    };
    let staging = senses
        .grid
        .find_way(search, from, to, 1.2, &[])
        .and_then(|route| before_the_end(from, &route.points, STAGING_M));
    mind.waves += 1;
    mind.attack = Some(Attack {
        units: units.iter().map(|unit| unit.entity).collect(),
        strength: worth(units),
        target,
        staging,
        since: side.clock,
        active: side.clock,
        progress: side.clock,
        standing: mind.known.len(),
    });
    march(units, staging.unwrap_or(target), senses)
}

/// The place on a way that is this far from its end, unless the way is not much longer than that.
fn before_the_end(from: Vec3, way: &[Vec3], left: f32) -> Option<Vec3> {
    let mut points = vec![from];
    points.extend_from_slice(way);
    let mut left = left;
    for leg in points.windows(2).rev() {
        let length = xz_distance(leg[0], leg[1]);
        if length >= left {
            let place = leg[1].lerp(leg[0], left / length);
            return (xz_distance(place, from) > 10.0).then_some(place);
        }
        left -= length;
    }
    None
}

/// Keeps an attack together, gives it new targets and takes it back when it is beaten.
fn lead_attack(
    side: &Side,
    mind: &mut Mind,
    skill: &Skill,
    senses: &Senses,
) -> Option<PlayerCommand> {
    let mut attack = mind.attack.take()?;
    let units = side
        .units
        .iter()
        .filter(|unit| attack.units.contains(&unit.entity))
        .collect::<Vec<_>>();
    if units.is_empty() {
        return None;
    }
    attack.units = units.iter().map(|unit| unit.entity).collect();
    if (units.iter()).any(|unit| matches!(unit.task, Task::Fights | Task::Marches(_))) {
        attack.active = side.clock;
    }
    if mind.known.len() < attack.standing {
        attack.progress = side.clock;
    }
    attack.standing = mind.known.len();
    let is_stranded = side.clock - attack.active > IDLE_SECONDS;
    if is_stranded || side.clock - attack.progress > FRUITLESS_SECONDS {
        // Whoever is left goes with the next one.
        return None;
    }
    let left = worth(&units);
    let middle = units.iter().map(|unit| unit.place()).sum::<Vec3>() / units.len() as f32;
    let against = side
        .seen
        .iter()
        .filter(|enemy| enemy.def.weapon.is_some() && xz_distance(enemy.place, middle) < ALARM_M)
        .map(|enemy| price(enemy.def))
        .sum::<f32>();
    let is_beaten = left < attack.strength * BEATEN || against > left * OUTNUMBERED;
    if skill.retreats && is_beaten && base::can_grow(side, senses) {
        let home = gathering_place(side, senses);
        let orders = units
            .iter()
            .map(|unit| (unit.entity, UnitQueuedOrder::Move(home)))
            .collect();
        return Some(PlayerCommand::Orders {
            orders,
            queue: false,
        });
    }
    if let Some(staging) = attack.staging {
        let there = units
            .iter()
            .filter(|unit| xz_distance(unit.place(), staging) < CLOSE_M + 2.0)
            .count();
        let fight = units
            .iter()
            .filter(|unit| unit.task == Task::Fights)
            .count();
        if there == 0 && side.clock - attack.since < 75.0 && fight * 3 < units.len() {
            mind.attack = Some(attack);
            return None;
        }
        // The first ones are there: from now on the others have some time to come.
        let waited = side.clock - attack.since;
        if there > 0 && waited > STAGING_SECONDS && attack.since > 0.0 {
            attack.since = -side.clock;
        }
        let since_first = if attack.since < 0.0 {
            side.clock + attack.since
        } else {
            0.0
        };
        let is_complete = there * 5 >= units.len() * 4;
        if !is_complete && since_first < STAGING_SECONDS && fight * 3 < units.len() {
            mind.attack = Some(attack);
            return None;
        }
        attack.staging = None;
        let command = march(&units, attack.target, senses);
        mind.attack = Some(attack);
        return command;
    }
    let is_over = mind
        .known
        .values()
        .all(|known| xz_distance(known.place, attack.target) > 3.0);
    let is_reached = units
        .iter()
        .any(|unit| xz_distance(unit.place(), attack.target) < CLOSE_M);
    let idle = units
        .iter()
        .copied()
        .filter(|unit| matches!(unit.task, Task::Idle | Task::Moves))
        .collect::<Vec<_>>();
    let mut command = None;
    if is_over && is_reached {
        match next_target(side, mind, middle) {
            Some(target) if xz_distance(target, attack.target) > 1.0 => {
                attack.target = target;
                command = march(&units, target, senses);
            }
            _ => {
                mind.searched += 1;
                attack.target = next_target(side, mind, middle)?;
                command = march(&idle, attack.target, senses);
            }
        }
    } else if !idle.is_empty() {
        command = march(&idle, attack.target, senses);
    }
    mind.attack = Some(attack);
    command
}

/// While an attack is at its target, those who have gathered at home in the meantime follow it.
fn reinforce(
    mind: &mut Mind,
    skill: &Skill,
    reserve: &[&OwnUnit],
    senses: &Senses,
) -> Option<PlayerCommand> {
    if skill.holds_back(mind.waves) || reserve.len() * 2 < skill.band {
        return None;
    }
    let attack = mind.attack.as_mut().filter(|it| it.staging.is_none())?;
    attack.units.extend(reserve.iter().map(|unit| unit.entity));
    attack.strength += worth(reserve);
    march(reserve, attack.target, senses)
}

/// A scout keeps so far away from where an enemy has begun. It sees who comes out of there, and is
/// not drawn into a fight.
const SCOUT_DISTANCE_M: f32 = 20.0;

/// One fast unit on the ground looks after the fields and the enemy. It does not stay to fight.
fn scout(side: &Side, mind: &mut Mind, senses: &Senses) -> Option<PlayerCommand> {
    let scout = mind
        .scout
        .and_then(|scout| side.units.iter().find(|unit| unit.entity == scout))
        .or_else(|| {
            side.units.iter().find(|unit| {
                unit.def.speed >= 4.5
                    && unit.def.domain != registry::MoveDomain::Air
                    && unit.def.weapon.is_some()
                    && unit.task == Task::Idle
            })
        });
    mind.scout = scout.map(|scout| scout.entity);
    let scout = scout.filter(|scout| matches!(scout.task, Task::Idle | Task::Fights))?;
    if let Some(found) = side
        .crates
        .iter()
        .min_by(|a, b| xz_distance(scout.place(), **a).total_cmp(&xz_distance(scout.place(), **b)))
    {
        let orders = vec![(scout.entity, UnitQueuedOrder::Move(*found))];
        return Some(PlayerCommand::Orders {
            orders,
            queue: false,
        });
    }
    let starts = side.enemy_starts.iter();
    let neutral = side.neutral.iter().map(|building| building.place);
    let fields = side
        .deposits
        .iter()
        .step_by(5)
        .map(|deposit| deposit.place)
        .filter(|place| xz_distance(*place, side.home) > 25.0);
    let is_quiet = |place: &Vec3| {
        let mut starts = side.enemy_starts.iter();
        starts.all(|start| xz_distance(*start, *place) > SCOUT_DISTANCE_M)
    };
    let places = starts
        .map(|start| (*start, SCOUT_DISTANCE_M))
        .chain(
            neutral
                .chain(fields)
                .filter(is_quiet)
                .map(|place| (place, 9.0)),
        )
        .collect::<Vec<_>>();
    let (place, distance) = *places.get(mind.scouting % places.len().max(1))?;
    mind.scouting += 1;
    let short = place + (scout.place() - place).normalize_or_zero() * distance;
    let room = Footprint::of(scout.def).half_width();
    let short = senses
        .grid
        .free_place(scout.place(), Plot::disc(short, room), &[]);
    let orders = vec![(scout.entity, UnitQueuedOrder::Move(short))];
    Some(PlayerCommand::Orders {
        orders,
        queue: false,
    })
}

/// Riflemen take the neutral buildings on the own half of the map, one after the other.
fn capture(side: &Side, senses: &Senses) -> Option<PlayerCommand> {
    if side.clock < 60.0 || side.units.iter().any(|unit| unit.task == Task::Busy) {
        return None;
    }
    let is_on_our_side = |place: Vec3| {
        side.enemy_starts
            .iter()
            .all(|enemy| xz_distance(*enemy, place) > xz_distance(side.home, place) * 0.8)
    };
    let building = side
        .neutral
        .iter()
        .filter(|building| building.is_building && is_on_our_side(building.place))
        .filter(|building| {
            side.seen
                .iter()
                .all(|enemy| xz_distance(enemy.place, building.place) > ALARM_M)
        })
        .min_by(|a, b| {
            xz_distance(side.home, a.place).total_cmp(&xz_distance(side.home, b.place))
        })?;
    let soldier = side
        .units
        .iter()
        .filter(|unit| can_unit_capture(&unit.unit) && unit.task == Task::Idle)
        .min_by(|a, b| {
            let way = |unit: &OwnUnit| xz_distance(unit.place(), building.place);
            way(a).total_cmp(&way(b))
        });
    if let Some(soldier) = soldier {
        let orders = vec![(soldier.entity, UnitQueuedOrder::Capture(building.entity))];
        return Some(PlayerCommand::Orders {
            orders,
            queue: false,
        });
    }
    let barracks = side
        .buildings
        .iter()
        .find(|building| building.def.id == "Barracks" && !building.is_site)?;
    if side.units.iter().any(|unit| can_unit_capture(&unit.unit))
        || senses.queue.length(barracks.entity) > 0
    {
        return None;
    }
    Some(PlayerCommand::Train {
        producers: vec![barracks.entity],
        product: "LightRifleInfantry",
        count: 1,
    })
}

fn fill_bunkers(side: &Side) -> Option<PlayerCommand> {
    let bunker = side
        .buildings
        .iter()
        .find(|building| building.free_beds > 1)?;
    let soldier = side.units.iter().find(|unit| {
        can_unit_garrison(&unit.unit)
            && unit.task == Task::Idle
            && xz_distance(unit.place(), bunker.place) < 25.0
    })?;
    let orders = vec![(soldier.entity, UnitQueuedOrder::Garrison(bunker.entity))];
    Some(PlayerCommand::Orders {
        orders,
        queue: false,
    })
}

fn use_powers(side: &Side, senses: &Senses) -> Option<PlayerCommand> {
    let usable = SupportPowerKind::ALL.into_iter().filter(|power| {
        let structures = &senses.sites.structures;
        let (economies, cooldowns) = (&senses.economies, &senses.cooldowns);
        support_power_usable(
            side.team,
            side.faction,
            *power,
            economies,
            cooldowns,
            structures,
        )
    });
    let usable = usable.collect::<Vec<_>>();
    if usable.is_empty() {
        return None;
    }
    let bodies = senses.power_targets(side);
    usable.into_iter().find_map(|power| {
        let target = ai_power_target(power, side.team, &senses.relations, &bodies)?;
        Some(PlayerCommand::Power { power, target })
    })
}
