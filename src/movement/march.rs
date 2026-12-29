//! Marching together. Those who go to the same place arrive as one body: who is ahead slows down, who
//! is behind hurries, and when the first ones meet an enemy, the others come to help while those who
//! cannot fight wait behind them.

use super::*;

/// Comrades of a march have goals this close to each other.
const SAME_GOAL_M: f32 = 14.0;
/// Who is further ahead or behind is not waited for.
const IN_TOUCH_M: f32 = 30.0;
/// Who is ahead of most of the others by the first distance slows down, from the second on to
/// [`SLOWEST_SHARE`] of the common pace. A column in a narrow pass has to get on.
const AHEAD_M: (f32, f32) = (1.0, 8.0);
const SLOWEST_SHARE: f32 = 0.6;
/// Who is so far behind goes as fast as it can.
const BEHIND_M: f32 = 1.5;
/// How far behind the fighters the others wait.
const BEHIND_THE_LINE_M: f32 = 6.5;
/// Seconds between two looks around.
const LOOK_SECONDS: f32 = 0.2;

struct Marcher {
    entity: Entity,
    team: Team,
    at: Vec3,
    goal: Vec3,
    /// Metres to its goal.
    left: f32,
    speed: f32,
    weapon: Option<Weapon>,
    /// What it shoots at.
    enemy: Option<MovementDomain>,
}

type ComradeItem<'a> = (
    Entity,
    &'a Team,
    &'a Unit,
    &'a Transform,
    Option<&'a Weapon>,
    Option<&'a Way>,
    Option<&'a AttackMoveOrder>,
    Option<&'a PatrolOrder>,
    Option<&'a AttackOrder>,
);

impl Marcher {
    fn of(item: ComradeItem<'_>, domains: &Query<&MovementDomain>) -> Option<Self> {
        let (entity, team, unit, place, weapon, way, march, patrol, attack) = item;
        let goal = match (march, patrol) {
            (Some(march), _) => march.destination,
            (_, Some(patrol)) if patrol.moving_to_destination => patrol.destination,
            (_, Some(patrol)) => patrol.origin,
            _ => return None,
        };
        // Planes go their own way.
        if registry::entity(unit.id).is_some_and(|def| def.has_wings) {
            return None;
        }
        let at = place.translation;
        let enemy = attack.map(|attack| {
            let domain = domains.get(attack.target);
            domain.copied().unwrap_or(MovementDomain::Terrain)
        });
        Some(Self {
            entity,
            team: *team,
            at,
            goal,
            left: way
                .filter(|way| xz_distance(way.order.target.at, goal) < 0.05)
                .map_or(xz_distance(at, goal), |way| way.left(at)),
            speed: unit.speed,
            weapon: weapon.copied(),
            enemy,
        })
    }

    /// How fast it goes, `None` for as fast as it can.
    fn pace(&self, marchers: &[Marcher]) -> Option<f32> {
        if self.enemy.is_some() {
            return None;
        }
        let comrades = marchers
            .iter()
            .filter(|other| other.team == self.team)
            .filter(|other| xz_distance(other.goal, self.goal) < SAME_GOAL_M);
        let mut lefts = Vec::new();
        let mut slowest = f32::MAX;
        let (mut can_help, mut fight) = (false, f32::MAX);
        for other in comrades {
            if let Some(enemy) = other.enemy {
                fight = fight.min(xz_distance(other.at, self.at));
                can_help |= self.weapon.is_some_and(|weapon| weapon.can_attack(enemy));
            } else if (other.left - self.left).abs() < IN_TOUCH_M {
                lefts.push(other.left);
                slowest = slowest.min(other.speed);
            }
        }
        if fight < IN_TOUCH_M {
            return match can_help {
                true => None,
                false if fight < BEHIND_THE_LINE_M => Some(0.0),
                false => Some(slowest),
            };
        }
        lefts.sort_by(f32::total_cmp);
        let ahead = lefts[lefts.len() / 2] - self.left;
        if ahead < -BEHIND_M {
            return None;
        }
        let slower = ahead.remap(AHEAD_M.0, AHEAD_M.1, 0.0, 1.0).clamp(0.0, 1.0);
        Some(slowest * 1.0f32.lerp(SLOWEST_SHARE, slower))
    }
}

pub(crate) fn keep_together(
    time: Res<Time>,
    mut next_look: Local<f32>,
    domains: Query<&MovementDomain>,
    units: Query<ComradeItem>,
    mut motions: Query<(Entity, &mut Motion)>,
) {
    *next_look -= time.delta_secs();
    if *next_look > 0.0 {
        return;
    }
    *next_look = LOOK_SECONDS;
    let marchers = units
        .iter()
        .filter_map(|item| Marcher::of(item, &domains))
        .collect::<Vec<_>>();
    let paces = marchers
        .iter()
        .map(|marcher| (marcher.entity, marcher.pace(&marchers)))
        .collect::<HashMap<_, _>>();
    for (entity, mut motion) in &mut motions {
        let pace = paces.get(&entity).copied().flatten();
        if motion.pace != pace {
            motion.pace = pace;
        }
    }
}
