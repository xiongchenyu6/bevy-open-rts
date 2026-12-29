//! Where units stand when they attack: everybody at a place of their own on an arc around the
//! target, with room to the neighbours and no friend in front of the gun.

use super::*;

/// A place that a unit has chosen to shoot from.
#[derive(Component, Clone, Copy, Debug)]
pub(crate) struct FiringPlace {
    target: Entity,
    /// Where the target was then.
    aimed_at: Vec3,
    at: Vec3,
    /// How long it has stood there without a clear line, and how long it puts up with that.
    waited: f32,
    patience: f32,
}

/// Distances to the target, as shares of the range, the best one first.
const RINGS: [f32; 4] = [0.88, 0.74, 0.60, 0.46];
/// Units go around the target by no more than this to each side, in radians.
const WIDEST: f32 = 2.2;
/// They choose their place when they are this close to where they could shoot.
const NEAR_M: f32 = 4.0;
/// A place is no good any more when the target has gone so far.
const GONE_M: f32 = 2.5;
/// Seconds that a unit waits for a clear line at its place, and where there was no place for it.
const PATIENCE_SECONDS: f32 = 0.6;
const WAITING_SECONDS: f32 = 1.6;
/// A plane turns back to its target so long before its next salvo.
const RETURN_SECONDS: f32 = 1.4;
/// So many choose a place in one frame.
const CHOICES: usize = 8;
/// To stand in front of the gun of a friend, or to have a building of the enemy in front of the
/// own one, is as bad as a detour of this length.
const HINDRANCE_M: f32 = 7.0;

type AttackerItem<'a> = (
    Entity,
    &'a Transform,
    &'a Team,
    &'a Unit,
    &'a Footprint,
    (&'a Weapon, &'a VisionRadius),
    &'a AttackOrder,
    Option<&'a MoveOrder>,
    Option<&'a mut FiringPlace>,
    Option<&'a HoldPosition>,
    Has<AttackMoveOrder>,
    Has<PatrolOrder>,
);

/// A unit that needs a place.
struct Seeker<'a> {
    gunner: Gunner<'a>,
    body: Footprint,
    target: TargetSnapshot,
    gap: f32,
}

/// Sends units after what they attack, and back when a target they picked leads them away.
#[allow(clippy::too_many_arguments)]
pub(crate) fn chase_attack_targets(
    mut commands: Commands,
    time: Res<Time>,
    grid: Res<NavGrid>,
    bounds: Res<MapBounds>,
    lookout: Lookout,
    mut attackers: Query<AttackerItem>,
    plans: Query<(Option<&MoveOrder>, Option<&AttackOrder>), With<Unit>>,
    lost: Query<Entity, (With<FiringPlace>, Without<AttackOrder>)>,
) {
    for entity in &lost {
        commands.entity(entity).try_remove::<FiringPlace>();
    }
    if attackers.is_empty() {
        return;
    }
    let targets = lookout.look();
    let mut seekers = Vec::new();
    for (
        entity,
        transform,
        team,
        unit,
        body,
        (weapon, sight),
        attack,
        order,
        place,
        hold,
        on_march,
        on_patrol,
    ) in &mut attackers
    {
        let mut unit_commands = commands.entity(entity);
        let here = transform.translation;
        let target = targets.get(attack.target).filter(|target| {
            targets.relations.are_enemies(*team, target.team) && weapon.can_attack(target.domain)
        });
        let Some(target) = target else {
            unit_commands.try_remove::<(AttackOrder, MoveOrder)>();
            if let Some(post) = attack.post
                && !on_march
                && !on_patrol
                && xz_distance(here, post.at) > MARCH_REACHED_M
            {
                // There may be more of them on the way back.
                let destination = post.at;
                unit_commands.try_insert(AttackMoveOrder { destination });
            }
            continue;
        };
        let gunner = Gunner::new(entity, *team, here, weapon, Some(unit));
        let can_hit = targets.can_hit(&gunner, &target);
        if unit.speed <= 0.0 || hold.is_some_and(|hold| hold.enabled) {
            if !can_hit {
                unit_commands.try_remove::<(AttackOrder, MoveOrder)>();
            }
            continue;
        }
        let gap = target.gap_from(here);
        if let Some(post) = attack.post {
            let astray = xz_distance(target.body.at, post.at) > weapon.range + post.leash;
            let out_of_sight = gap > sight.0.max(weapon.range).max(post.leash) + 2.0;
            if out_of_sight || (astray && !on_march && !on_patrol) {
                unit_commands.try_remove::<(AttackOrder, MoveOrder)>();
                if !on_march && !on_patrol {
                    unit_commands.try_insert(MoveOrder::to(post.at));
                }
                continue;
            }
        }
        let is_at_rest = order.is_none();
        let come_close = |within: f32| {
            let chase = MoveOrder::near(target.body, within);
            order
                .is_none_or(|order| !order.covers(&chase, 0.4))
                .then_some(chase)
        };
        if registry::entity(unit.id).is_some_and(|def| def.has_wings) {
            // It flies over its target, turns while it loads and comes back.
            let is_loaded = weapon.salvo_left > 0 || weapon.cooldown_left < RETURN_SECONDS;
            if (is_loaded || gap > weapon.range + NEAR_M)
                && let Some(pass) = come_close(0.0)
            {
                unit_commands.try_insert(pass);
            } else if !is_loaded && !is_at_rest && gap < weapon.range {
                unit_commands.try_remove::<MoveOrder>();
            }
            continue;
        }
        if gunner.is_in_air {
            // It flies until it is well in reach, and starts again only when the target leaves.
            if gap > weapon.range * if is_at_rest { 1.0 } else { 0.88 } {
                if let Some(chase) = come_close(weapon.range * 0.85) {
                    unit_commands.try_insert(chase);
                }
            } else if !is_at_rest {
                unit_commands.try_remove::<MoveOrder>();
            }
            continue;
        }

        let place = place.filter(|place| {
            let from_there = Gunner {
                at: place.at,
                ..gunner
            };
            let is_still_there = place.target == target.entity
                && xz_distance(place.aimed_at, target.body.at) < GONE_M;
            is_still_there || targets.can_hit(&from_there, &target)
        });
        if let Some(mut place) = place {
            if !is_at_rest || can_hit {
                place.waited = 0.0;
                continue;
            }
            place.waited += time.delta_secs();
            if place.waited < place.patience {
                continue;
            }
        } else if is_at_rest && can_hit && !targets.is_crowded(entity, &body.plot(transform)) {
            continue;
        }
        if gap <= weapon.range + NEAR_M {
            seekers.push(Seeker {
                gunner,
                body: *body,
                target,
                gap,
            });
        } else if let Some(chase) = come_close(weapon.range * 0.85) {
            unit_commands.try_insert(chase).try_remove::<FiringPlace>();
        }
    }
    if seekers.is_empty() {
        return;
    }

    // Those in front choose first.
    seekers.sort_by(|a, b| a.gap.total_cmp(&b.gap));
    let mut ground = Ground::new(&targets, &plans);
    for seeker in seekers.iter().take(CHOICES) {
        let Gunner { entity, at, .. } = seeker.gunner;
        let chosen = ground.choose(seeker, &grid, *bounds);
        let order = match chosen {
            Some(place) if xz_distance(place, at) < ARRIVED_M => None,
            Some(place) => Some(MoveOrder::to(place)),
            // Behind a cliff it goes on until nothing is in the way, behind friends it waits.
            None if !seeker.gunner.has_line_to(&seeker.target, targets.field) => {
                Some(MoveOrder::near(seeker.target.body, 0.5))
            }
            None if seeker.gap > seeker.gunner.weapon.range + 1.5 => {
                let within = seeker.gunner.weapon.range + 1.0;
                Some(MoveOrder::near(seeker.target.body, within))
            }
            None => None,
        };
        let mut unit_commands = commands.entity(entity);
        match order {
            Some(order) => unit_commands.try_insert(order),
            None => unit_commands.try_remove::<MoveOrder>(),
        };
        let place = chosen.unwrap_or(at);
        unit_commands.try_insert(FiringPlace {
            target: seeker.target.entity,
            aimed_at: seeker.target.body.at,
            at: place,
            waited: 0.0,
            patience: if chosen.is_some() {
                PATIENCE_SECONDS
            } else {
                WAITING_SECONDS
            },
        });
        ground.settle(entity, place, seeker.target.body.at);
    }
}

impl Targets<'_> {
    /// Whether somebody on the ground stands too close to this one.
    fn is_crowded(&self, entity: Entity, plot: &Plot) -> bool {
        self.bodies.iter().any(|other| {
            other.entity != entity
                && !other.is_in_air()
                && other.armour != Armour::Structure
                && xz_distance(other.body.at, plot.at) < 4.0
                && other.body.room_to(plot) < elbow_room(&plot.body, &other.body.body) * CROWDED
        })
    }
}

/// Somebody on the ground, where they stand or will stand.
struct Stander {
    entity: Entity,
    team: Team,
    plot: Plot,
    is_building: bool,
    /// Stops low shots.
    is_in_the_way: bool,
    /// What it shoots at.
    aims_at: Option<Vec3>,
}

/// The ground around a fight, with the places that are taken.
struct Ground<'a> {
    targets: &'a Targets<'a>,
    standers: Vec<Stander>,
}

impl<'a> Ground<'a> {
    fn new(
        targets: &'a Targets<'a>,
        plans: &Query<(Option<&MoveOrder>, Option<&AttackOrder>), With<Unit>>,
    ) -> Self {
        let standers = targets.bodies.iter().filter(|body| !body.is_in_air());
        let standers = standers.map(|body| {
            let (order, attack) = plans.get(body.entity).unwrap_or_default();
            let goal = order.filter(|order| order.within <= 0.0);
            let at = goal.map_or(body.body.at, |order| order.target.at);
            Stander {
                entity: body.entity,
                team: body.team,
                plot: Plot { at, ..body.body },
                is_building: body.armour == Armour::Structure,
                is_in_the_way: body.is_in_the_way(),
                aims_at: attack
                    .and_then(|attack| targets.get(attack.target))
                    .map(|target| target.body.at),
            }
        });
        Self {
            targets,
            standers: standers.collect(),
        }
    }

    fn settle(&mut self, entity: Entity, at: Vec3, aims_at: Vec3) {
        if let Some(stander) = self.standers.iter_mut().find(|it| it.entity == entity) {
            stander.plot.at = at;
            stander.aims_at = Some(aims_at);
        }
    }

    /// The place to shoot from with the shortest way there.
    fn choose(&self, seeker: &Seeker, grid: &NavGrid, bounds: MapBounds) -> Option<Vec3> {
        let Seeker {
            gunner,
            body,
            target,
            ..
        } = seeker;
        let (from, range) = (gunner.at, gunner.weapon.range);
        let shoots_low = gunner.shoots_low(target);
        let near = self
            .standers
            .iter()
            .filter(|it| it.entity != gunner.entity && it.entity != target.entity)
            .filter(|it| {
                xz_distance(it.plot.at, target.body.at) < range + target.body.body.reach() + 3.0
            })
            .collect::<Vec<_>>();

        let mut places = Vec::new();
        if seeker.gap <= range * 0.92 {
            places.push((0.0, from));
        }
        let bearing = (from - target.body.at).xz().normalize_or(Vec2::Y);
        for ring in RINGS {
            let gap = (range * ring).max(gunner.weapon.kind.dead_zone() + 0.5);
            let around = gap + target.body.body.size();
            let step = (body.half_width() * 2.0 + elbow_room(body, body)) * 0.5 / around;
            let steps = (WIDEST / step) as i32;
            for i in -steps..=steps {
                let out = Vec2::from_angle(i as f32 * step).rotate(bearing);
                let way = out * (target.body.extent(out) + gap);
                let at = target.body.at + Vec3::new(way.x, 0.0, way.y);
                let at = at.with_y(self.targets.field.height_at(at));
                places.push((xz_distance(at, from), at));
            }
        }
        places.sort_by(|a, b| a.0.total_cmp(&b.0));

        let mut best: Option<(f32, Vec3)> = None;
        for (walk, at) in places {
            if best.is_some_and(|(cost, _)| cost <= walk) {
                break;
            }
            let there = Gunner { at, ..*gunner };
            let is_open = gunner.weapon.reaches(target.gap_from(at))
                && bounds.clamp_ground_point(at, body.half_length()) == at
                && grid.can_reach(from, at, body.half_width())
                && there.has_line_to(target, self.targets.field);
            if !is_open {
                continue;
            }
            let towards = (target.body.at - at).xz().normalize_or(Vec2::NEG_Y);
            let plot = Plot {
                at,
                ahead: towards,
                body: *body,
            };
            let has_room = near
                .iter()
                .filter(|it| !it.is_building)
                .all(|it| plot.room_to(&it.plot) >= elbow_room(body, &it.plot.body) - 0.01);
            if !has_room {
                continue;
            }
            let mut hindrances = 0;
            let mut is_covered = false;
            for other in near.iter().filter(|_| shoots_low) {
                if other.is_in_the_way && other.plot.entry(at, target.body.at).is_some() {
                    let is_enemy = self.targets.relations.are_enemies(gunner.team, other.team);
                    is_covered |= !is_enemy;
                    hindrances += i32::from(is_enemy && other.is_building);
                }
            }
            if is_covered {
                continue;
            }
            let stands_before = |other: &Stander| {
                let aim = other.aims_at.filter(|_| !other.is_building);
                aim.is_some_and(|aim| plot.entry(other.plot.at, aim).is_some())
                    && !self.targets.relations.are_enemies(gunner.team, other.team)
            };
            if !body.is_person() && near.iter().any(|other| stands_before(other)) {
                hindrances += 1;
            }
            let cost = walk + hindrances as f32 * HINDRANCE_M;
            if best.is_none_or(|(least, _)| cost < least) {
                best = Some((cost, at));
            }
        }
        best.map(|(_, at)| at)
    }
}
