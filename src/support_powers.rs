//! What a base can do anywhere on the map: look, drop troops, help friends, strike enemies.
//!
//! A power that has been used is an entity of its own. It announces itself, takes its time, and
//! then acts once or several times at places that everybody can work out, so the picture and the
//! damage agree on every machine.

use registry::{Armour, WeaponKind};

use crate::*;

#[cfg(test)]
mod tests;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub(crate) enum SupportPowerKind {
    RadarSweep,
    Paradrop,
    NaniteRepairSwarm,
    EmpPulse,
    OrbitalStrike,
    ChronoRelay,
    StrategicMissile,
    ShieldOverdrive,
    WeatherStorm,
}

#[derive(Clone, Copy, Debug)]
pub(crate) struct SupportPowerDef {
    /// The building that has to stand.
    pub(crate) requirement: &'static str,
    /// Nobody else has it. None: every faction.
    pub(crate) faction: Option<SkirmishFaction>,
    pub(crate) cooldown: f32,
    /// Seconds from the end of the building to the first use.
    pub(crate) charge: f32,
    pub(crate) radius: f32,
    /// Seconds from the order to the first effect.
    pub(crate) delay: f32,
    pub(crate) hits: u8,
    pub(crate) gap: f32,
    /// Of one hit; hits are spread so that they stay inside `radius`.
    pub(crate) hit_radius: f32,
    /// Of one hit in its middle, before armour.
    pub(crate) damage: f32,
    pub(crate) damage_kind: WeaponKind,
    /// How long sight, stasis, haste or shields last.
    pub(crate) duration: f32,
    /// Factor of haste, share of damage under a shield, share of hit points repaired per hit.
    pub(crate) strength: f32,
    pub(crate) requires_power: bool,
    pub(crate) units: &'static [&'static str],
}

const PLAIN: SupportPowerDef = SupportPowerDef {
    requirement: "RadarUplink",
    faction: None,
    cooldown: 60.0,
    charge: 20.0,
    radius: 5.0,
    delay: 0.4,
    hits: 1,
    gap: 0.0,
    hit_radius: 5.0,
    damage: 0.0,
    damage_kind: WeaponKind::Bomb,
    duration: 0.0,
    strength: 1.0,
    requires_power: true,
    units: &[],
};

impl SupportPowerKind {
    pub(crate) const ALL: [Self; 9] = [
        Self::RadarSweep,
        Self::Paradrop,
        Self::NaniteRepairSwarm,
        Self::EmpPulse,
        Self::OrbitalStrike,
        Self::ChronoRelay,
        Self::StrategicMissile,
        Self::ShieldOverdrive,
        Self::WeatherStorm,
    ];

    pub(crate) fn idx(self) -> usize {
        self as usize
    }

    pub(crate) fn label(self) -> &'static str {
        match self {
            Self::RadarSweep => t("雷达扫描", "Radar Sweep"),
            Self::Paradrop => t("空降部队", "Paradrop"),
            Self::NaniteRepairSwarm => t("纳米修复", "Repair Swarm"),
            Self::EmpPulse => t("电磁脉冲", "EMP Pulse"),
            Self::OrbitalStrike => t("轨道打击", "Orbital Strike"),
            Self::ChronoRelay => t("战争狂热", "War Drums"),
            Self::StrategicMissile => t("战略导弹", "Doom Rocket"),
            Self::ShieldOverdrive => t("护盾超载", "Shield Surge"),
            Self::WeatherStorm => t("混沌风暴", "Rift Storm"),
        }
    }

    /// One sentence for tooltips.
    pub(crate) fn purpose(self) -> &'static str {
        match self {
            Self::RadarSweep => t("短时间显示一片区域。", "Reveals an area for a while."),
            Self::Paradrop => t(
                "在任意位置空降步兵。",
                "Drops infantry anywhere on the map.",
            ),
            Self::NaniteRepairSwarm => t(
                "修复范围内的友军与建筑。",
                "Repairs friendly units and buildings in the area.",
            ),
            Self::EmpPulse => t(
                "使敌方单位与防御暂时瘫痪。",
                "Disables enemy units and towers for a while.",
            ),
            Self::OrbitalStrike => t(
                "轨道光束灼烧目标区域。",
                "A beam from orbit burns the area.",
            ),
            Self::ChronoRelay => t(
                "友军短时间加速。",
                "Friendly units move faster for a while.",
            ),
            Self::StrategicMissile => t(
                "一枚巨型火箭,威力惊人。",
                "A single huge rocket that levels most of a base.",
            ),
            Self::ShieldOverdrive => t(
                "大幅削弱友军所受伤害。",
                "Friendly units take far less damage for a while.",
            ),
            Self::WeatherStorm => t(
                "闪电反复轰击目标区域。",
                "Lightning strikes the area repeatedly.",
            ),
        }
    }

    /// Announced to the enemy.
    pub(crate) fn is_superweapon(self) -> bool {
        matches!(
            self,
            Self::OrbitalStrike | Self::WeatherStorm | Self::StrategicMissile
        )
    }

    /// Helps friends instead of hurting enemies.
    pub(crate) fn is_for_friends(self) -> bool {
        matches!(
            self,
            Self::NaniteRepairSwarm | Self::ChronoRelay | Self::ShieldOverdrive
        )
    }

    pub(crate) fn definition(self) -> SupportPowerDef {
        use SkirmishFaction::{Alliance, Chaos, Demon};
        match self {
            Self::RadarSweep => SupportPowerDef {
                cooldown: 45.0,
                radius: 11.0,
                duration: 10.0,
                ..PLAIN
            },
            Self::Paradrop => SupportPowerDef {
                requirement: "TechAirport",
                cooldown: 110.0,
                charge: 30.0,
                radius: 2.4,
                delay: 2.6,
                requires_power: false,
                units: &[
                    "LightRifleInfantry",
                    "LightRifleInfantry",
                    "LightRifleInfantry",
                    "RocketInfantry",
                    "RocketInfantry",
                ],
                ..PLAIN
            },
            Self::NaniteRepairSwarm => SupportPowerDef {
                faction: Some(Alliance),
                cooldown: 85.0,
                delay: 0.5,
                hits: 8,
                gap: 0.6,
                strength: 0.06,
                ..PLAIN
            },
            Self::EmpPulse => SupportPowerDef {
                faction: Some(Alliance),
                cooldown: 120.0,
                charge: 60.0,
                delay: 1.0,
                duration: 9.0,
                ..PLAIN
            },
            Self::OrbitalStrike => SupportPowerDef {
                requirement: "TechLab",
                faction: Some(Alliance),
                cooldown: 200.0,
                charge: 120.0,
                radius: 4.2,
                delay: 3.0,
                hits: 10,
                gap: 0.3,
                hit_radius: 4.2,
                damage: 130.0,
                damage_kind: WeaponKind::Beam,
                ..PLAIN
            },
            Self::ChronoRelay => SupportPowerDef {
                faction: Some(Demon),
                cooldown: 80.0,
                duration: 12.0,
                strength: 1.5,
                ..PLAIN
            },
            Self::StrategicMissile => SupportPowerDef {
                requirement: "TechLab",
                faction: Some(Demon),
                cooldown: 240.0,
                charge: 150.0,
                radius: 6.0,
                delay: 4.5,
                hit_radius: 6.0,
                damage: 1100.0,
                ..PLAIN
            },
            Self::ShieldOverdrive => SupportPowerDef {
                faction: Some(Chaos),
                cooldown: 100.0,
                duration: 10.0,
                strength: 0.35,
                ..PLAIN
            },
            Self::WeatherStorm => SupportPowerDef {
                requirement: "TechLab",
                faction: Some(Chaos),
                cooldown: 220.0,
                charge: 140.0,
                radius: 6.5,
                delay: 3.0,
                hits: 16,
                gap: 0.32,
                hit_radius: 2.3,
                damage: 260.0,
                damage_kind: WeaponKind::Arc,
                ..PLAIN
            },
        }
    }
}

/// A power at work. Stands at its target.
#[derive(Component, Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub(crate) struct PowerInAction {
    pub(crate) kind: SupportPowerKind,
    pub(crate) team: Team,
    /// Seconds since the order.
    pub(crate) age: f32,
    pub(crate) hits_done: u8,
}

impl PowerInAction {
    pub(crate) fn new(kind: SupportPowerKind, team: Team) -> Self {
        Self {
            kind,
            team,
            age: 0.0,
            hits_done: 0,
        }
    }

    /// When a hit happens, counted from the order.
    pub(crate) fn hit_time(self, hit: u8) -> f32 {
        let def = self.kind.definition();
        def.delay + def.gap * hit as f32
    }

    pub(crate) fn end(self) -> f32 {
        let def = self.kind.definition();
        let lasting = if self.kind == SupportPowerKind::RadarSweep {
            def.duration
        } else {
            1.5
        };
        self.hit_time(def.hits.saturating_sub(1)) + lasting
    }

    /// Where a hit lands around `target`: spread over the area, never in the same order.
    pub(crate) fn hit_place(self, target: Vec3, hit: u8) -> Vec3 {
        let def = self.kind.definition();
        let reach = def.radius - def.hit_radius;
        if reach <= 0.0 {
            return target;
        }
        let seed = (target.x * 3.7 + target.z * 9.1).abs();
        let angle = seed + hit as f32 * 2.399_963;
        let far = ((hit as f32 * 0.618_034 + seed).fract()).sqrt() * reach;
        target + Vec3::new(angle.cos(), 0.0, angle.sin()) * far
    }
}

#[derive(Resource, Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub(crate) struct SupportCooldowns {
    pub(crate) remaining: Vec<[f32; SupportPowerKind::ALL.len()]>,
    /// The building stands and the first charge has begun.
    pub(crate) charging: Vec<[bool; SupportPowerKind::ALL.len()]>,
}

impl SupportCooldowns {
    pub(crate) fn ensure_team(&mut self, team: Team) -> Option<usize> {
        let index = team.economy_index()?;
        if self.remaining.len() <= index {
            self.remaining
                .resize(index + 1, [0.0; SupportPowerKind::ALL.len()]);
            self.charging
                .resize(index + 1, [false; SupportPowerKind::ALL.len()]);
        }
        Some(index)
    }

    pub(crate) fn ready(&self, team: Team, power: SupportPowerKind) -> bool {
        let charged = team
            .economy_index()
            .and_then(|index| self.charging.get(index))
            .is_some_and(|charging| charging[power.idx()]);
        charged && self.remaining_for(team, power) <= 0.0
    }

    pub(crate) fn remaining_for(&self, team: Team, power: SupportPowerKind) -> f32 {
        team.economy_index()
            .and_then(|index| self.remaining.get(index))
            .map_or(0.0, |remaining| remaining[power.idx()])
    }

    pub(crate) fn set(&mut self, team: Team, power: SupportPowerKind, seconds: f32) {
        if let Some(index) = self.ensure_team(team) {
            self.remaining[index][power.idx()] = seconds;
            self.charging[index][power.idx()] = true;
        }
    }
}

pub(crate) fn faction_has_power(faction: SkirmishFaction, power: SupportPowerKind) -> bool {
    power
        .definition()
        .faction
        .is_none_or(|owner| owner == faction)
}

/// Whether the building for a power stands.
pub(crate) fn support_power_unlocked(
    team: Team,
    faction: SkirmishFaction,
    power: SupportPowerKind,
    structures: &Query<StructurePrereqItem<'_>>,
) -> bool {
    faction_has_power(faction, power)
        && team_has_constructed_structure(team, power.definition().requirement, structures)
}

pub(crate) fn support_power_usable(
    team: Team,
    faction: SkirmishFaction,
    power: SupportPowerKind,
    economies: &Economies,
    cooldowns: &SupportCooldowns,
    structures: &Query<StructurePrereqItem<'_>>,
) -> bool {
    cooldowns.ready(team, power)
        && !(power.definition().requires_power && economies.get(team).low_power())
        && support_power_unlocked(team, faction, power, structures)
}

/// Charges powers.
pub(crate) fn update_support_cooldowns(
    time: Res<Time>,
    active_teams: Res<ActiveTeams>,
    factions: Res<PlayerFactions>,
    mut cooldowns: ResMut<SupportCooldowns>,
    mut news: MessageWriter<News>,
    structures: Query<StructurePrereqItem<'_>>,
) {
    for team in player_teams(active_teams.0.len()) {
        if !team_is_active(team, Some(&*active_teams)) {
            continue;
        }
        let Some(index) = cooldowns.ensure_team(team) else {
            continue;
        };
        let faction = factions.slot_faction(team);
        for power in SupportPowerKind::ALL {
            let i = power.idx();
            if !support_power_unlocked(team, faction, power, &structures) {
                cooldowns.charging[index][i] = false;
                cooldowns.remaining[index][i] = 0.0;
                continue;
            }
            if !cooldowns.charging[index][i] {
                cooldowns.set(team, power, power.definition().charge);
                news.write(News::new(team, Happening::PowerCharging(power)));
                continue;
            }
            let before = cooldowns.remaining[index][i];
            let now = (before - time.delta_secs()).max(0.0);
            cooldowns.remaining[index][i] = now;
            if before > 0.0 && now <= 0.0 {
                news.write(News::new(team, Happening::PowerReady(power)));
            }
        }
    }
}

/// Uses a power if it can be used.
pub(crate) fn activate_support_power(
    commands: &mut Commands,
    next_id: &mut NextSpawnId,
    target: Vec3,
    power: SupportPowerKind,
    team: Team,
    faction: SkirmishFaction,
    economies: &Economies,
    cooldowns: &mut SupportCooldowns,
    structures: &Query<StructurePrereqItem<'_>>,
) -> bool {
    if !support_power_usable(team, faction, power, economies, cooldowns, structures) {
        return false;
    }
    spawn_power(
        commands,
        next_id,
        PowerInAction::new(power, team),
        team,
        target,
    );
    cooldowns.set(team, power, power.definition().cooldown);
    true
}

pub(crate) fn spawn_power(
    commands: &mut Commands,
    next_id: &mut NextSpawnId,
    power: PowerInAction,
    team: Team,
    target: Vec3,
) -> Entity {
    let mut entity = commands.spawn((
        Name::new(power.kind.label()),
        power,
        team,
        next_id.take(),
        Transform::from_translation(target),
        MatchScopedEntity,
    ));
    if power.kind == SupportPowerKind::RadarSweep {
        let sight = VisionRadius(power.kind.definition().radius);
        entity.insert((VisibilityState { visible: true }, sight));
    }
    entity.id()
}

/// Lets powers act when their time has come.
pub(crate) fn advance_powers(
    mut commands: Commands,
    time: Res<Time>,
    grid: Res<NavGrid>,
    factions: Res<PlayerFactions>,
    visible_player: Option<Res<VisiblePlayer>>,
    mut next_id: ResMut<NextSpawnId>,
    mut match_state: ResMut<MatchState>,
    mut powers: Query<(Entity, &Transform, &mut PowerInAction)>,
    mut victims: Victims,
) {
    let player = visible_player_team(visible_player.as_deref());
    for (entity, transform, mut power) in &mut powers {
        power.age += time.delta_secs();
        let def = power.kind.definition();
        while power.hits_done < def.hits && power.age >= power.hit_time(power.hits_done) {
            let place = power.hit_place(transform.translation, power.hits_done);
            power.hits_done += 1;
            match power.kind {
                SupportPowerKind::RadarSweep => {}
                SupportPowerKind::Paradrop => {
                    let faction = factions.slot_faction(power.team);
                    let group = spawn_group(
                        &mut commands,
                        &mut next_id,
                        &grid,
                        place,
                        power.team,
                        faction,
                        player,
                        def.units,
                    );
                    match_state.welcome(power.team, group.len());
                }
                SupportPowerKind::NaniteRepairSwarm => {
                    victims.mend_around(power.team, place, def.hit_radius, def.strength);
                }
                SupportPowerKind::EmpPulse => {
                    for enemy in victims.enemies_around(power.team, place, def.hit_radius) {
                        queue_apply_emp_disabled(&mut commands, enemy, def.duration);
                    }
                }
                SupportPowerKind::ChronoRelay => {
                    for friend in victims.friends_around(power.team, place, def.hit_radius) {
                        queue_apply_chrono_relay(&mut commands, friend, def.duration, def.strength);
                    }
                }
                SupportPowerKind::ShieldOverdrive => {
                    for friend in victims.friends_around(power.team, place, def.hit_radius) {
                        queue_apply_support_shield(
                            &mut commands,
                            friend,
                            def.duration,
                            def.strength,
                        );
                    }
                }
                SupportPowerKind::OrbitalStrike
                | SupportPowerKind::StrategicMissile
                | SupportPowerKind::WeatherStorm => {
                    victims.blast(power.team, place, def.hit_radius, None, |armour: Armour| {
                        def.damage * def.damage_kind.against(armour).max(0.3)
                    });
                }
            }
        }
        if power.age >= power.end() {
            commands.entity(entity).try_despawn();
        }
    }
}

/// The best place for a power, as a computer player sees it.
pub(crate) fn ai_power_target(
    power: SupportPowerKind,
    team: Team,
    relations: &TeamRelations,
    bodies: &[PowerTarget],
) -> Option<Vec3> {
    let def = power.definition();
    // What one body in the area is worth, in ore.
    let worth = |body: &PowerTarget| -> f32 {
        let is_friend = relations.are_allied(team, body.team);
        if is_friend != power.is_for_friends() || body.team == Team::Neutral {
            return 0.0;
        }
        match power {
            SupportPowerKind::NaniteRepairSwarm => body.value * (1.0 - body.health.ratio()),
            SupportPowerKind::ChronoRelay if body.is_mobile && body.is_armed => body.value * 0.5,
            SupportPowerKind::ShieldOverdrive if body.is_armed && body.is_hit => body.value * 0.6,
            SupportPowerKind::ChronoRelay | SupportPowerKind::ShieldOverdrive => 0.0,
            SupportPowerKind::EmpPulse if !body.is_armed => 0.0,
            SupportPowerKind::EmpPulse => body.value * 0.6,
            _ => body.value,
        }
    };
    let least = match power {
        // It sees well enough without.
        SupportPowerKind::RadarSweep => return None,
        // Troops land next to a building of the enemy.
        SupportPowerKind::Paradrop => {
            return bodies
                .iter()
                .filter(|body| relations.are_enemies(team, body.team) && !body.is_mobile)
                .min_by(|a, b| a.value.total_cmp(&b.value))
                .map(|body| body.position + Vec3::new(2.5, 0.0, 2.5));
        }
        SupportPowerKind::NaniteRepairSwarm => 700.0,
        SupportPowerKind::ChronoRelay | SupportPowerKind::ShieldOverdrive => 1200.0,
        SupportPowerKind::EmpPulse => 1000.0,
        _ => 1800.0,
    };
    bodies
        .iter()
        .filter(|body| worth(body) > 0.0)
        .map(|middle| {
            let sum = bodies
                .iter()
                .filter(|body| xz_distance(body.position, middle.position) <= def.radius)
                .map(worth)
                .sum::<f32>();
            (middle.position, sum)
        })
        .max_by(|a, b| a.1.total_cmp(&b.1))
        .filter(|(_, sum)| *sum >= least)
        .map(|(place, _)| place)
}

/// What a computer player knows about a body when it looks for a target.
#[derive(Clone, Copy, Debug)]
pub(crate) struct PowerTarget {
    pub(crate) team: Team,
    pub(crate) position: Vec3,
    pub(crate) health: Health,
    /// Its price in ore; crystal counts three times.
    pub(crate) value: f32,
    pub(crate) is_mobile: bool,
    pub(crate) is_armed: bool,
    pub(crate) is_hit: bool,
}

pub(crate) type PowerTargetItem<'a> = (
    &'a Team,
    &'a Transform,
    &'a Health,
    Option<&'a Unit>,
    Option<&'a Structure>,
    Has<Weapon>,
    Has<RecentDamage>,
);

impl PowerTarget {
    pub(crate) fn take(
        (team, transform, health, unit, structure, is_armed, is_hit): (
            &Team,
            &Transform,
            &Health,
            Option<&Unit>,
            Option<&Structure>,
            bool,
            bool,
        ),
    ) -> Option<Self> {
        let id = unit
            .map(|unit| unit.id)
            .or(structure.map(|structure| structure.id))?;
        let def = registry::entity(id).filter(|_| health.current > 0.0)?;
        Some(Self {
            team: *team,
            position: transform.translation,
            health: *health,
            value: (def.cost.ore + def.cost.crystal * 3) as f32,
            is_mobile: unit.is_some_and(|unit| unit.speed > 0.0),
            is_armed,
            is_hit,
        })
    }
}

/// A click uses the chosen power at its place.
pub(crate) fn fire_support_power(
    mut pointer: BattlePointer,
    terrain: Res<TerrainField>,
    visible_player: Res<VisiblePlayer>,
    mut mode: ResMut<CommandMode>,
    mut told: MessageWriter<TeamCommand>,
) {
    let team = controlled_player_team(Some(&*visible_player));
    let Some((power, team)) = mode.support_power.zip(team) else {
        return;
    };
    let click = pointer.input.click.take();
    let Some(target) = click.and_then(|at| pointer.ground_at(at, &terrain)) else {
        return;
    };
    let command = PlayerCommand::Power { power, target };
    told.write(TeamCommand { team, command });
    mode.support_power = None;
}
