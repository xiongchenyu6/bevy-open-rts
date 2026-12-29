//! Fighting: whom bodies shoot at, how guns turn and fire, how shots travel, and what a hit does.
//!
//! A shot takes its time to arrive. Damage is dealt when it lands, which is when the picture
//! shows it landing.

use registry::{Armour, WeaponKind};

use crate::*;

mod help;
mod support;
mod veterancy;
pub(crate) use help::help_friends;
pub(crate) use support::*;
pub(crate) use veterancy::*;

/// Radians per second.
const TURRET_TURN_RATE: f32 = 3.6;
/// A gun fires when it points this well at its target.
const AIMED_RADIANS: f32 = 0.14;
/// Units that picked their target themselves do not follow it further than this from their post.
const LEASH_M: f32 = 8.0;
/// Share of the damage at the rim of a blast.
const RIM_SHARE: f32 = 0.35;
/// Height of the middle of a body above the ground, where shots go.
pub(crate) const BODY_HEIGHT_M: f32 = 0.5;
/// Height of guns above the ground.
const MUZZLE_M: f32 = 1.2;

#[derive(Component, Clone, Copy, Debug)]
pub(crate) struct Health {
    pub(crate) current: f32,
    pub(crate) max: f32,
}

impl Health {
    pub(crate) fn new(max: f32) -> Self {
        Self { current: max, max }
    }

    pub(crate) fn ratio(self) -> f32 {
        (self.current / self.max).clamp(0.0, 1.0)
    }
}

#[derive(Component, Clone, Copy, Debug)]
pub(crate) struct Weapon {
    pub(crate) kind: WeaponKind,
    pub(crate) range: f32,
    /// Of one shot.
    pub(crate) damage: f32,
    pub(crate) shots: u8,
    pub(crate) gap: f32,
    pub(crate) cooldown: f32,
    pub(crate) splash_radius: f32,
    pub(crate) can_attack_air: bool,
    pub(crate) can_attack_ground: bool,
    pub(crate) cooldown_left: f32,
    /// Shots of the salvo that are still to come, and the time to the next one.
    pub(crate) salvo_left: u8,
    pub(crate) gap_left: f32,
}

impl From<registry::WeaponDef> for Weapon {
    fn from(def: registry::WeaponDef) -> Self {
        Self {
            kind: def.kind,
            range: def.range,
            damage: def.damage,
            shots: def.shots,
            gap: def.gap,
            cooldown: def.cooldown,
            splash_radius: def.splash_radius,
            can_attack_air: def.can_attack_air,
            can_attack_ground: def.can_attack_ground,
            cooldown_left: 0.0,
            salvo_left: 0,
            gap_left: 0.0,
        }
    }
}

impl Weapon {
    pub(crate) fn can_attack(&self, domain: MovementDomain) -> bool {
        match domain {
            MovementDomain::Air => self.can_attack_air,
            MovementDomain::Terrain => self.can_attack_ground,
        }
    }

    /// Whether a target with this gap between the shooter's middle and its own edge can be hit.
    fn reaches(&self, gap: f32) -> bool {
        gap <= self.range && gap >= self.kind.dead_zone()
    }
}

/// Where the gun of an armed body points.
#[derive(Component, Clone, Copy, Debug)]
pub(crate) struct Aim {
    /// Unit vector on the ground plane.
    pub(crate) direction: Vec2,
    /// The gun turns by itself. Otherwise the whole body has to.
    pub(crate) turret: bool,
    /// It has a target in reach.
    pub(crate) engaged: bool,
}

/// An order to attack, given by somebody or picked by the unit itself.
#[derive(Component, Clone, Copy, Debug)]
pub(crate) struct AttackOrder {
    pub(crate) target: Entity,
    /// Only for a target that the unit picked itself.
    pub(crate) post: Option<Post>,
}

/// Where a unit comes back to after a fight.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Post {
    at: Vec3,
    /// It goes so far away from there, and as far as its gun reaches.
    leash: f32,
}

impl AttackOrder {
    pub(crate) fn commanded(target: Entity) -> Self {
        Self { target, post: None }
    }

    pub(crate) fn picked(target: Entity, here: Vec3) -> Self {
        Self::from_post(target, here, LEASH_M)
    }

    /// Goes no further than `leash` from a place, and as far as its gun reaches.
    fn from_post(target: Entity, at: Vec3, leash: f32) -> Self {
        Self {
            target,
            post: Some(Post { at, leash }),
        }
    }
}

/// A shot on its way.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Shot {
    kind: WeaponKind,
    shooter: Entity,
    team: Team,
    damage: f32,
    splash_radius: f32,
    can_attack_air: bool,
    can_attack_ground: bool,
    /// The one it follows.
    target: Option<Entity>,
    to: Vec3,
    /// Seconds until it lands.
    left: f32,
}

#[derive(Resource, Default)]
pub(crate) struct Shots(Vec<Shot>);

/// A gun has fired. For the picture and the sound.
#[derive(Message, Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub(crate) struct Fired {
    pub(crate) shooter: StableId,
    pub(crate) kind: WeaponKind,
    /// The one the shot follows; without one it goes to `to`.
    pub(crate) target: Option<StableId>,
    #[serde(with = "as_numbers")]
    pub(crate) to: Vec3,
    /// Seconds until it lands.
    pub(crate) flight: f32,
    /// Which shot of the salvo, for bodies with several barrels.
    pub(crate) barrel: u8,
}

/// A shot has landed.
#[derive(Message, Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub(crate) struct Struck {
    pub(crate) kind: WeaponKind,
    #[serde(with = "as_numbers")]
    pub(crate) at: Vec3,
    pub(crate) splash_radius: f32,
    pub(crate) on: Surface,
    pub(crate) team: Team,
}

/// What a shot has hit.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub(crate) enum Surface {
    Ground,
    Soldier,
    Metal,
    Building,
    Shield,
}

/// Somebody has been destroyed.
#[derive(Message, Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub(crate) struct Fell {
    pub(crate) thing: StableId,
    #[serde(deserialize_with = "known_id")]
    pub(crate) id: Id,
    pub(crate) team: Team,
    pub(crate) faction: Option<SkirmishFaction>,
    #[serde(with = "as_numbers")]
    pub(crate) place: Vec3,
    pub(crate) size: f32,
}

/// Who has destroyed somebody.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Kill {
    pub(crate) by: Team,
    /// The unit that did it. Powers have none.
    pub(crate) unit: Option<Entity>,
    pub(crate) was_building: bool,
}

#[derive(Resource, Default)]
pub(crate) struct KillCredits(pub(crate) Vec<Kill>);

/// Everything that can be shot at, as it was at the start of the frame.
#[derive(Clone, Copy)]
pub(crate) struct TargetSnapshot {
    pub(crate) entity: Entity,
    pub(crate) thing: StableId,
    pub(crate) team: Team,
    pub(crate) body: Plot,
    pub(crate) domain: MovementDomain,
    pub(crate) armour: Armour,
    pub(crate) is_armed: bool,
}

pub(crate) type TargetItem<'a> = (
    Entity,
    &'a Team,
    &'a Transform,
    &'a Footprint,
    &'a MovementDomain,
    &'a Health,
    Option<&'a Unit>,
    Option<&'a Structure>,
    Has<Weapon>,
    &'a StableId,
);

impl TargetSnapshot {
    pub(crate) fn take(
        (entity, team, transform, body, domain, health, unit, structure, is_armed, thing): (
            Entity,
            &Team,
            &Transform,
            &Footprint,
            &MovementDomain,
            &Health,
            Option<&Unit>,
            Option<&Structure>,
            bool,
            &StableId,
        ),
    ) -> Option<Self> {
        let id = unit
            .map(|unit| unit.id)
            .or(structure.map(|structure| structure.id))?;
        (health.current > 0.0).then_some(Self {
            entity,
            thing: *thing,
            team: *team,
            body: body.plot(transform),
            domain: *domain,
            armour: registry::entity(id).map_or(Armour::Light, |def| def.armour),
            is_armed,
        })
    }

    fn gap_from(&self, position: Vec3) -> f32 {
        self.body.gap(position).max(0.0)
    }

    fn middle(&self) -> Vec3 {
        middle_of(self.body.at, self.armour == Armour::Structure)
    }

    fn is_in_air(&self) -> bool {
        self.domain == MovementDomain::Air
    }
}

/// Somebody with a weapon.
#[derive(Clone, Copy)]
pub(crate) struct Gunner<'a> {
    pub(crate) team: Team,
    pub(crate) at: Vec3,
    pub(crate) weapon: &'a Weapon,
    pub(crate) is_in_air: bool,
}

impl Gunner<'_> {
    /// Whether a shot gets to a point: cliffs and boulders stop what flies straight.
    fn has_line_to(&self, point: Vec3, is_in_air: bool, field: &TerrainField) -> bool {
        self.is_in_air
            || is_in_air
            || self.weapon.kind.is_lobbed()
            || field.is_clear(self.at + Vec3::Y * MUZZLE_M, point)
    }
}

/// What there is to shoot at, and what stands in the way.
#[derive(SystemParam)]
pub(crate) struct Lookout<'w, 's> {
    relations: Res<'w, TeamRelations>,
    field: Res<'w, TerrainField>,
    bodies: Query<'w, 's, TargetItem<'static>>,
    eyes: Query<'w, 's, EyeItem<'static>>,
}

impl Lookout<'_, '_> {
    pub(crate) fn look(&self) -> Targets<'_> {
        Targets {
            relations: &self.relations,
            field: &self.field,
            bodies: self
                .bodies
                .iter()
                .filter_map(TargetSnapshot::take)
                .collect(),
            eyes: self.eyes.iter().map(Eye::of).collect(),
        }
    }
}

/// All targets as they were at the start of the frame.
pub(crate) struct Targets<'a> {
    relations: &'a TeamRelations,
    field: &'a TerrainField,
    bodies: Vec<TargetSnapshot>,
    eyes: Vec<Eye>,
}

impl Targets<'_> {
    fn get(&self, entity: Entity) -> Option<TargetSnapshot> {
        let mut bodies = self.bodies.iter();
        bodies.find(|target| target.entity == entity).copied()
    }

    fn can_hit(&self, gunner: &Gunner, target: &TargetSnapshot) -> bool {
        gunner.weapon.reaches(target.gap_from(gunner.at))
            && gunner.has_line_to(target.middle(), target.is_in_air(), self.field)
    }

    /// Whether a gunner knows of a target without being told. Howitzers fire over cliffs at what
    /// others see.
    fn is_noticed(&self, gunner: &Gunner, target: &TargetSnapshot) -> bool {
        if gunner.weapon.kind == WeaponKind::Mortar {
            self.is_seen_by(gunner.team, target)
        } else {
            gunner.has_line_to(target.middle(), target.is_in_air(), self.field)
        }
    }

    /// Whether a team or its allies see a target.
    fn is_seen_by(&self, team: Team, target: &TargetSnapshot) -> bool {
        self.eyes.iter().any(|eye| {
            self.relations.are_allied(team, eye.team)
                && eye.sees(target.middle(), target.is_in_air(), self.field)
        })
    }

    /// The best thing to shoot at within `sight`: what the weapon hurts most, what can shoot back,
    /// what is close. Things in reach come first.
    pub(crate) fn pick(&self, gunner: &Gunner, sight: f32) -> Option<TargetSnapshot> {
        let weapon = gunner.weapon;
        let mut best: Option<(f32, TargetSnapshot)> = None;
        for target in &self.bodies {
            if !self.relations.are_enemies(gunner.team, target.team)
                || !weapon.can_attack(target.domain)
            {
                continue;
            }
            let gap = target.gap_from(gunner.at);
            if gap > sight {
                continue;
            }
            let role = match (target.is_armed, target.armour) {
                (true, _) => 1.0,
                (false, Armour::Structure) => 0.3,
                (false, _) => 0.55,
            };
            let reach = if weapon.reaches(gap) { 2.0 } else { 1.0 };
            let worth = weapon.kind.against(target.armour) * role * reach / (5.0 + gap);
            if best.is_none_or(|(most, _)| worth > most) && self.is_noticed(gunner, target) {
                best = Some((worth, *target));
            }
        }
        best.map(|(_, target)| target)
    }
}

/// Sends units after what they attack, and back when a target they picked leads them away.
pub(crate) fn chase_attack_targets(
    mut commands: Commands,
    relations: Res<TeamRelations>,
    field: Res<TerrainField>,
    attackers: Query<(
        Entity,
        &Transform,
        &Team,
        &Unit,
        &Weapon,
        &VisionRadius,
        &AttackOrder,
        Option<&MoveOrder>,
        Option<&HoldPosition>,
        Has<AttackMoveOrder>,
        Has<PatrolOrder>,
    )>,
    targets: Query<(
        &Transform,
        &Team,
        &Footprint,
        &MovementDomain,
        &Health,
        Has<Structure>,
    )>,
) {
    for (entity, transform, team, unit, weapon, sight, attack, order, hold, on_march, on_patrol) in
        &attackers
    {
        let mut unit_commands = commands.entity(entity);
        let target = targets
            .get(attack.target)
            .ok()
            .filter(|(_, other, _, domain, health, _)| {
                health.current > 0.0
                    && relations.are_enemies(*team, **other)
                    && weapon.can_attack(**domain)
            });
        let Some((target, _, body, domain, _, is_building)) = target else {
            unit_commands.try_remove::<(AttackOrder, MoveOrder)>();
            if let Some(post) = attack.post
                && !on_march
                && !on_patrol
                && xz_distance(transform.translation, post.at) > MARCH_REACHED_M
            {
                // There may be more of them on the way back.
                let destination = post.at;
                unit_commands.try_insert(AttackMoveOrder { destination });
            }
            continue;
        };
        let gap = body.plot(target).gap(transform.translation);
        let gunner = Gunner {
            team: *team,
            at: transform.translation,
            weapon,
            is_in_air: is_aircraft(Some(unit)),
        };
        let point = middle_of(target.translation, is_building);
        let has_line = gunner.has_line_to(point, *domain == MovementDomain::Air, &field);
        let stays = unit.speed <= 0.0 || hold.is_some_and(|hold| hold.enabled);
        if stays {
            if !weapon.reaches(gap) || !has_line {
                unit_commands.try_remove::<(AttackOrder, MoveOrder)>();
            }
            continue;
        }
        if let Some(post) = attack.post {
            let astray = xz_distance(target.translation, post.at) > weapon.range + post.leash;
            let out_of_sight = gap > sight.0.max(weapon.range).max(post.leash) + 2.0;
            if out_of_sight || (astray && !on_march && !on_patrol) {
                unit_commands.try_remove::<(AttackOrder, MoveOrder)>();
                if !on_march && !on_patrol {
                    unit_commands.try_insert(MoveOrder::to(post.at));
                }
                continue;
            }
        }
        // It walks until it is well in reach, and starts again only when the target leaves. Behind
        // a cliff it goes on until nothing is in the way.
        let enough = weapon.range * if order.is_some() { 0.88 } else { 1.0 };
        if gap > enough || !has_line {
            let near = if has_line { weapon.range * 0.85 } else { 0.5 };
            let chase = MoveOrder::near(body.plot(target), near);
            if order.is_none_or(|order| !order.covers(&chase, 0.4)) {
                unit_commands.try_insert(chase);
            }
        } else if order.is_some() {
            unit_commands.try_remove::<MoveOrder>();
        }
    }
}

/// Looks for targets, turns guns and fires them.
pub(crate) fn fight(
    mut commands: Commands,
    time: Res<Time>,
    economies: Res<Economies>,
    player_factions: Res<PlayerFactions>,
    lookout: Lookout,
    mut shots: ResMut<Shots>,
    mut fired: MessageWriter<Fired>,
    mut shooters: Query<
        (
            (Entity, &StableId),
            &Transform,
            &Team,
            &mut Weapon,
            &mut Aim,
            &VisionRadius,
            &Health,
            Option<&Unit>,
            Option<&Structure>,
            Option<&HoldPosition>,
            Option<&mut AttackOrder>,
            Option<&FollowOrder>,
            Option<&Garrison>,
            Option<&MoveOrder>,
            Option<&EmpDisabled>,
        ),
        Without<UnderConstruction>,
    >,
) {
    let dt = time.delta_secs();
    let targets = lookout.look();
    // Everybody looks around twice a second, not all in the same frame.
    let beat = (time.elapsed_secs() * 2.0) as u32;
    let last_beat = ((time.elapsed_secs() - dt) * 2.0) as u32;
    for (
        (entity, thing),
        transform,
        team,
        mut weapon,
        mut aim,
        sight,
        health,
        unit,
        structure,
        hold,
        mut attack,
        follow,
        garrison,
        order,
        emp,
    ) in &mut shooters
    {
        aim.engaged = false;
        if health.current <= 0.0
            || emp.is_some_and(|emp| emp.remaining > 0.0)
            || powered_combat_offline(team, structure, &economies)
        {
            continue;
        }
        weapon.cooldown_left = (weapon.cooldown_left - dt).max(0.0);
        weapon.gap_left -= dt;
        let here = transform.translation;
        let is_mobile = unit.is_some_and(|unit| unit.speed > 0.0);
        let is_in_air = is_aircraft(unit);
        let moving = order.is_some() && is_mobile;
        let shoots_moving = is_in_air || (aim.turret && weapon.kind.dead_zone() == 0.0);
        let damage = garrison.map_or(weapon.damage, |garrison| {
            garrison.count as f32 * garrison.damage_per_unit
        });
        if damage <= 0.0 || (moving && !shoots_moving) || follow.is_some_and(|f| f.allow_enemy) {
            weapon.salvo_left = 0;
            face(&mut commands, entity, &aim, is_mobile, None);
            continue;
        }

        let gunner = Gunner {
            team: *team,
            at: here,
            weapon: &weapon,
            is_in_air,
        };
        let chosen = attack
            .as_ref()
            .and_then(|attack| targets.get(attack.target));
        let looks_around = beat.wrapping_add(entity.index_u32()) % 2 == 0 && beat != last_beat;
        let holds = hold.is_some_and(|hold| hold.enabled) || !is_mobile;
        let sight = if holds || moving {
            weapon.range
        } else {
            sight.0.max(weapon.range)
        };
        let target = match (chosen, &mut attack) {
            (Some(target), Some(attack)) if attack.post.is_some() => {
                // It may change its own mind for something better.
                if looks_around && let Some(better) = targets.pick(&gunner, sight) {
                    attack.target = better.entity;
                    Some(better)
                } else {
                    Some(target)
                }
            }
            (Some(target), _) => {
                // On the way to its target it shoots at what is in reach.
                if targets.can_hit(&gunner, &target) {
                    Some(target)
                } else {
                    targets.pick(&gunner, weapon.range)
                }
            }
            (None, _) => targets.pick(&gunner, sight),
        };
        let in_reach = target.is_some_and(|target| targets.can_hit(&gunner, &target));
        let Some(target) = target else {
            weapon.salvo_left = 0;
            face(&mut commands, entity, &aim, is_mobile, None);
            continue;
        };
        if attack.is_none() && !moving {
            commands
                .entity(entity)
                .try_insert(AttackOrder::picked(target.entity, here));
        }

        // Turn the gun.
        let line = (target.body.at - here).xz();
        let gap = target.gap_from(here);
        let towards = line.normalize_or(aim.direction);
        aim.engaged = in_reach;
        if aim.turret {
            if in_reach || gap < weapon.range * 1.3 {
                aim.direction = turn_towards(aim.direction, towards, TURRET_TURN_RATE * dt);
            }
        } else if is_mobile {
            aim.direction = heading_of(transform.rotation);
            face(
                &mut commands,
                entity,
                &aim,
                is_mobile,
                in_reach.then_some(towards),
            );
        } else {
            aim.direction = towards;
        }
        let aimed = weapon.kind == WeaponKind::Bomb
            || aim.direction.angle_to(towards).abs() < AIMED_RADIANS;
        if !in_reach || !aimed {
            weapon.salvo_left = 0;
            continue;
        }

        // Fire.
        let faction = player_factions.faction(*team);
        let fury = demon_fury_active(faction, unit.is_some(), Some(health.ratio()));
        if weapon.salvo_left == 0 && weapon.cooldown_left <= 0.0 {
            weapon.salvo_left = weapon.shots.max(1);
            weapon.gap_left = 0.0;
            weapon.cooldown_left = weapon.cooldown
                * if fury {
                    DEMON_FURY_COOLDOWN_MULTIPLIER
                } else {
                    1.0
                };
        }
        while weapon.salvo_left > 0 && weapon.gap_left <= 0.0 {
            let barrel = weapon.shots.max(1) - weapon.salvo_left;
            weapon.salvo_left -= 1;
            weapon.gap_left += weapon.gap.max(1e-3);
            let to = target.body.at + Vec3::Y * BODY_HEIGHT_M;
            let flight = weapon
                .kind
                .speed()
                .map_or(0.0, |speed| here.distance(to) / speed);
            let follows = weapon.kind.follows();
            shots.0.push(Shot {
                kind: weapon.kind,
                shooter: entity,
                team: *team,
                damage: damage
                    * if fury {
                        DEMON_FURY_DAMAGE_MULTIPLIER
                    } else {
                        1.0
                    },
                splash_radius: weapon.splash_radius,
                can_attack_air: weapon.can_attack_air,
                can_attack_ground: weapon.can_attack_ground,
                target: follows.then_some(target.entity),
                to,
                left: flight,
            });
            fired.write(Fired {
                shooter: *thing,
                kind: weapon.kind,
                target: follows.then_some(target.thing),
                to,
                flight,
                barrel,
            });
        }
    }
}

fn is_aircraft(unit: Option<&Unit>) -> bool {
    unit.and_then(|unit| registry::entity(unit.id))
        .is_some_and(|def| def.domain == registry::MoveDomain::Air)
}

/// Makes a body without a turret turn towards its target.
fn face(commands: &mut Commands, entity: Entity, aim: &Aim, is_mobile: bool, to: Option<Vec2>) {
    if aim.turret || !is_mobile {
        return;
    }
    match to {
        Some(to) => commands.entity(entity).try_insert(FaceTowards(to)),
        None => commands.entity(entity).try_remove::<FaceTowards>(),
    };
}

/// Everybody who can be hurt, and what has to be told when somebody is.
#[derive(SystemParam)]
pub(crate) struct Victims<'w, 's> {
    commands: Commands<'w, 's>,
    relations: Res<'w, TeamRelations>,
    news: MessageWriter<'w, News>,
    kill_credits: ResMut<'w, KillCredits>,
    recently_hit: Query<'w, 's, (), With<RecentDamage>>,
    bodies: Query<
        'w,
        's,
        (
            Entity,
            &'static Transform,
            &'static Team,
            &'static Footprint,
            &'static MovementDomain,
            Option<&'static Unit>,
            Option<&'static Structure>,
            &'static mut Health,
            Option<&'static SupportShield>,
            Option<&'static mut FactionShield>,
        ),
    >,
}

/// A body near a blast.
struct Near {
    entity: Entity,
    armour: Armour,
    domain: MovementDomain,
    gap: f32,
}

impl Victims<'_, '_> {
    /// Enemies of `team` around a place.
    pub(crate) fn enemies_around(&self, team: Team, at: Vec3, radius: f32) -> Vec<Entity> {
        self.near(team, at, radius)
            .into_iter()
            .map(|near| near.entity)
            .collect()
    }

    /// Units and buildings of `team` and its allies around a place.
    pub(crate) fn friends_around(&self, team: Team, at: Vec3, radius: f32) -> Vec<Entity> {
        self.bodies
            .iter()
            .filter(|(_, transform, other, body, _, _, _, health, ..)| {
                health.current > 0.0
                    && self.relations.are_allied(team, **other)
                    && body.plot(transform).gap(at) <= radius
            })
            .map(|(entity, ..)| entity)
            .collect()
    }

    /// Gives friends around a place back a share of their full health.
    pub(crate) fn mend_around(&mut self, team: Team, at: Vec3, radius: f32, share: f32) {
        for friend in self.friends_around(team, at, radius) {
            if let Ok((.., mut health, _, _)) = self.bodies.get_mut(friend) {
                health.current = (health.current + health.max * share).min(health.max);
            }
        }
    }

    /// Enemies of `team` whose edge is at most `radius` away.
    fn near(&self, team: Team, at: Vec3, radius: f32) -> Vec<Near> {
        self.bodies
            .iter()
            .filter(|(_, _, other, _, _, _, _, health, ..)| {
                health.current > 0.0 && self.relations.are_enemies(team, **other)
            })
            .filter_map(
                |(entity, transform, _, body, domain, unit, structure, ..)| {
                    let gap = body.plot(transform).gap(at).max(0.0);
                    let id = unit
                        .map(|unit| unit.id)
                        .or(structure.map(|structure| structure.id))?;
                    (gap <= radius).then(|| Near {
                        entity,
                        armour: registry::entity(id).map_or(Armour::Light, |def| def.armour),
                        domain: *domain,
                        gap,
                    })
                },
            )
            .collect()
    }

    /// Takes hit points, shields first. Returns what was hit.
    pub(crate) fn hurt(
        &mut self,
        victim: Entity,
        amount: f32,
        by: Team,
        source: Option<Entity>,
    ) -> Option<Surface> {
        let was_hit_before = self.recently_hit.contains(victim);
        let (_, transform, team, _, _, unit, structure, mut health, cover, shield) =
            self.bodies.get_mut(victim).ok()?;
        if health.current <= 0.0 || amount <= 0.0 {
            return None;
        }
        let amount = amount * cover.map_or(1.0, |cover| cover.damage_scale);
        let through = match shield {
            Some(mut shield) => drain_faction_shield(&mut shield, amount),
            None => amount,
        };
        health.current -= through;
        self.commands
            .entity(victim)
            .try_insert(RecentDamage::new(source));
        if health.current <= 0.0 {
            self.kill_credits.0.push(Kill {
                by,
                unit: source,
                was_building: structure.is_some(),
            });
        }
        if !was_hit_before {
            let attack = Happening::UnderAttack(match unit {
                _ if structure.is_some() => Attacked::Base,
                Some(unit) if is_worker(unit) => Attacked::Worker,
                _ => Attacked::Unit,
            });
            self.news
                .write(News::at(*team, attack, transform.translation));
        }
        Some(if through <= 0.0 {
            Surface::Shield
        } else if structure.is_some() {
            Surface::Building
        } else if unit.is_some_and(is_infantry_unit) {
            Surface::Soldier
        } else {
            Surface::Metal
        })
    }

    /// Hurts every enemy of `team` around a place, less towards the rim.
    pub(crate) fn blast(
        &mut self,
        team: Team,
        at: Vec3,
        radius: f32,
        source: Option<Entity>,
        damage_to: impl Fn(Armour) -> f32,
    ) {
        for near in self.near(team, at, radius) {
            let share = 1.0 - (1.0 - RIM_SHARE) * (near.gap / radius.max(0.01));
            self.hurt(near.entity, damage_to(near.armour) * share, team, source);
        }
    }
}

/// Moves shots on and lets them hit when their time has come.
pub(crate) fn land_shots(
    time: Res<Time>,
    mut shots: ResMut<Shots>,
    mut struck: MessageWriter<Struck>,
    mut victims: Victims,
) {
    let dt = time.delta_secs();
    let mut landed = Vec::new();
    shots.0.retain_mut(|shot| {
        if let Some((_, transform, .., health, _, _)) = shot
            .target
            .and_then(|target| victims.bodies.get(target).ok())
        {
            if health.current > 0.0 {
                shot.to = transform.translation + Vec3::Y * BODY_HEIGHT_M;
            }
        }
        shot.left -= dt;
        if shot.left <= 0.0 {
            landed.push(*shot);
        }
        shot.left > 0.0
    });
    for shot in landed {
        let mut on = Surface::Ground;
        let near = victims.near(shot.team, shot.to, shot.splash_radius.max(0.05));
        for near in near {
            let is_target = shot.target == Some(near.entity);
            let in_domain = match near.domain {
                MovementDomain::Air => shot.can_attack_air,
                MovementDomain::Terrain => shot.can_attack_ground,
            };
            if !is_target && (shot.splash_radius <= 0.0 || !in_domain) {
                continue;
            }
            let share = if is_target || shot.splash_radius <= 0.0 {
                1.0
            } else {
                1.0 - (1.0 - RIM_SHARE) * (near.gap / shot.splash_radius)
            };
            let damage = shot.damage * share * shot.kind.against(near.armour);
            let surface = victims.hurt(near.entity, damage, shot.team, Some(shot.shooter));
            if near.gap <= 0.0
                && let Some(surface) = surface
            {
                on = surface;
            }
        }
        struck.write(Struck {
            kind: shot.kind,
            at: shot.to,
            splash_radius: shot.splash_radius,
            on,
            team: shot.team,
        });
    }
}

/// Kills those who got under the tracks.
pub(crate) fn crush_victims(mut rolled_over: MessageReader<RolledOver>, mut victims: Victims) {
    for event in rolled_over.read() {
        let Ok(team) = victims.bodies.get(event.by).map(|body| *body.2) else {
            continue;
        };
        victims.hurt(event.victim, f32::MAX, team, Some(event.by));
    }
}

/// Removes the dead, counts them and tells everybody who draws or sounds them.
pub(crate) fn bury_dead(
    mut commands: Commands,
    mut match_state: ResMut<MatchState>,
    mut news: MessageWriter<News>,
    mut fell: MessageWriter<Fell>,
    bodies: Query<(
        Entity,
        &Transform,
        &Team,
        &Footprint,
        &Health,
        Option<&Structure>,
        Option<&Unit>,
        Option<&VisualFaction>,
        &StableId,
    )>,
) {
    for (entity, transform, team, body, health, structure, unit, faction, thing) in &bodies {
        let id = unit
            .map(|unit| unit.id)
            .or(structure.map(|structure| structure.id));
        let Some(id) = id.filter(|_| health.current <= 0.0) else {
            continue;
        };
        if let Some(tally) = match_state.tally_mut(*team) {
            tally.units_lost += u32::from(unit.is_some());
            tally.buildings_lost += u32::from(structure.is_some());
        }
        let loss = match structure {
            Some(structure) => Happening::BuildingLost(structure.id),
            None => Happening::UnitLost,
        };
        news.write(News::at(*team, loss, transform.translation));
        fell.write(Fell {
            thing: *thing,
            id,
            team: *team,
            faction: faction.map(|faction| faction.0),
            place: transform.translation,
            size: body.size(),
        });
        commands.entity(entity).try_despawn();
    }
}

#[cfg(test)]
mod tests;
