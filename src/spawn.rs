//! Puts units, buildings and start positions into the world. Nothing here knows how they look.

use crate::*;

/// Buildings turn their gate towards the default camera, a little to the side.
pub(crate) const GATE_YAW: f32 = 200.0 * std::f32::consts::PI / 180.0;

pub(crate) fn setup_team(
    commands: &mut Commands,
    next_id: &mut NextSpawnId,
    terrain: &TerrainField,
    bounds: MapBounds,
    team: Team,
    faction: SkirmishFaction,
    visible_team: Team,
    base: Vec3,
    loadout: StartupLoadoutMode,
) {
    let startup = startup_for(loadout);
    let mut taken = Vec::new();
    for spawn in startup.structures {
        let Some(def) = registry::entity(spawn.id) else {
            continue;
        };
        let wanted = base + spawn_offset_to_ground_vec(spawn);
        let place = building_place(terrain, bounds, def, wanted, &taken).unwrap_or(wanted);
        taken.push(plan_plot(def, place, GATE_YAW));
        spawn_structure(
            commands,
            next_id,
            spawn.id,
            team,
            Some(faction),
            place,
            GATE_YAW,
            visible_team,
        );
    }
    for spawn in startup.units {
        let place = base + spawn_offset_to_ground_vec(spawn);
        let unit = spawn_unit(
            commands,
            next_id,
            spawn.id,
            team,
            Some(faction),
            place,
            0,
            visible_team,
        );
        if registry::entity(spawn.id).is_some_and(|def| def.resource_capacity > 0) {
            let order = HarvestOrder::new(None, HarvestState::MovingToResource);
            commands.entity(unit).try_insert(order);
        }
    }
}

/// The nearest open and level place to `wanted` with a lane for vehicles to `taken` buildings.
pub(crate) fn building_place(
    terrain: &TerrainField,
    bounds: MapBounds,
    def: &registry::EntityDef,
    wanted: Vec3,
    taken: &[Plot],
) -> Option<Vec3> {
    const LANE_M: f32 = 2.6;
    let fits = |place: Vec3| {
        let plan = plan_plot(def, place, GATE_YAW);
        terrain.is_buildable(&plan)
            && xz_distance(place, bounds.clamp_ground_point(place, plan.body.reach())) < 1e-3
            && taken.iter().all(|other| other.room_to(&plan) >= LANE_M)
    };
    (0..40)
        .flat_map(|ring| {
            let count = if ring == 0 { 1 } else { ring * 6 };
            (0..count).map(move |i| {
                let angle = i as f32 / count as f32 * std::f32::consts::TAU;
                wanted + Vec3::new(angle.cos(), 0.0, angle.sin()) * ring as f32 * 0.5
            })
        })
        .find(|place| fits(*place))
}

pub(crate) fn spawn_unit(
    commands: &mut Commands,
    next_id: &mut NextSpawnId,
    id: &'static str,
    team: Team,
    faction: Option<SkirmishFaction>,
    position: Vec3,
    rank: u8,
    visible_team: Team,
) -> Entity {
    let Some(def) = registry::entity(id) else {
        warn!("unknown unit {id}");
        return commands.spawn_empty().id();
    };
    let thing = next_id.take();
    let mut health = Health::new(def.health);
    let mut sight = VisionRadius(unit_vision_radius(def));
    let rank = if def.weapon.is_some() {
        rank.min(VETERANCY_MAX_RANK)
    } else {
        0
    };
    let mut weapon = def.weapon.map(Weapon::from);
    apply_rank(def, faction, rank, &mut health, weapon.as_mut(), &mut sight);
    let shield = FactionShield::full(health.max);
    let looks = Vec2::from_angle(thing.0 as f32 * 1.7);
    let entity = commands
        .spawn((
            Name::new(format!("{} {id}", team.label())),
            Transform::from_translation(position).with_rotation(rotation_towards(looks)),
            Unit::of(def),
            HoldPosition { enabled: false },
            team,
            Footprint::of(def),
            health,
            sight,
            initial_visibility_state(team, visible_team),
            MovementDomain::from_registry(def.domain),
            thing,
            MatchScopedEntity,
        ))
        .id();
    if let Some(faction) = faction {
        commands.entity(entity).try_insert(VisualFaction(faction));
    }
    if faction == Some(SkirmishFaction::Chaos) {
        commands.entity(entity).try_insert(shield);
    }
    if let Some(weapon) = weapon {
        commands.entity(entity).try_insert((
            weapon,
            Aim {
                direction: looks,
                turret: def.has_turret,
                engaged: false,
            },
            Veterancy {
                rank,
                experience_points: kills_for_rank(rank),
            },
        ));
    }
    if def.resource_capacity > 0 {
        commands.entity(entity).try_insert(ResourceCargo {
            capacity: def.resource_capacity,
            ore: 0,
            crystal: 0,
        });
    }
    attach_support_effects(commands, entity, def);
    entity
}

pub(crate) fn spawn_structure(
    commands: &mut Commands,
    next_id: &mut NextSpawnId,
    id: &'static str,
    team: Team,
    faction: Option<SkirmishFaction>,
    position: Vec3,
    yaw: f32,
    visible_team: Team,
) -> Entity {
    let Some(def) = registry::entity(id) else {
        warn!("unknown building {id}");
        return commands.spawn_empty().id();
    };
    let thing = next_id.take();
    let rotation = Quat::from_rotation_y(yaw);
    let entity = commands
        .spawn((
            Name::new(format!("{} {id}", team.label())),
            Transform::from_translation(position).with_rotation(rotation),
            Structure { id },
            team,
            Footprint::of(def),
            Health::new(def.health),
            VisionRadius(def.sight_range),
            initial_visibility_state(team, visible_team),
            MovementDomain::Terrain,
            thing,
            MatchScopedEntity,
        ))
        .id();
    if let Some(faction) = faction {
        commands.entity(entity).try_insert(VisualFaction(faction));
    }
    if let Some(weapon) = def.weapon {
        commands.entity(entity).try_insert((
            Weapon::from(weapon),
            Aim {
                direction: heading_of(rotation),
                turret: def.has_turret,
                engaged: false,
            },
        ));
    }
    if is_producer(id) {
        commands.entity(entity).try_insert(RallyPoint {
            target: None,
            target_unit: None,
            mode: RallyMode::Move,
        });
    }
    attach_support_effects(commands, entity, def);
    entity
}

pub(crate) fn unit_vision_radius(def: &registry::EntityDef) -> f32 {
    def.sight_range
}

/// Puts a group of units on free ground around a place.
pub(crate) fn spawn_group(
    commands: &mut Commands,
    next_id: &mut NextSpawnId,
    grid: &NavGrid,
    target: Vec3,
    team: Team,
    faction: SkirmishFaction,
    visible_team: Team,
    unit_ids: &[Id],
) -> Vec<Entity> {
    let mut taken = Vec::new();
    let mut group = Vec::new();
    for (i, id) in unit_ids.iter().enumerate() {
        let body = registry::entity(id).map_or(Footprint::disc(0.4), Footprint::of);
        let offset = Vec2::from_angle(i as f32 * 2.4) * (0.4 + i as f32 * 0.35);
        let wanted = target + Vec3::new(offset.x, 0.0, offset.y);
        // Whatever way it will look there.
        let place = grid.free_place(target, Plot::disc(wanted, body.half_length()), &taken);
        taken.push(Plot::disc(place, body.half_length()));
        let faction = Some(faction);
        group.push(spawn_unit(
            commands,
            next_id,
            id,
            team,
            faction,
            place,
            0,
            visible_team,
        ));
    }
    group
}
