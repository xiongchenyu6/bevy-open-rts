use std::time::Duration;

use bevy::time::TimeUpdateStrategy;

use super::*;

fn at(x: f32, z: f32) -> Vec3 {
    Vec3::new(x, 0.0, z)
}

fn field(terrain: TerrainField, half: Vec2) -> App {
    let mut app = App::new();
    app.add_plugins(MinimalPlugins)
        .insert_resource(TimeUpdateStrategy::ManualDuration(Duration::from_millis(
            25,
        )))
        .insert_resource(MapBounds {
            half_width: half.x,
            half_depth: half.y,
        })
        .insert_resource(terrain)
        .init_resource::<NavGrid>()
        .init_resource::<NextSpawnId>()
        .init_resource::<TeamRelations>()
        .add_message::<RolledOver>()
        .add_systems(Update, (rebuild_nav_grid, plan_ways, move_units).chain());
    app.update();
    app
}

fn plain() -> App {
    field(TerrainField::default(), Vec2::splat(40.0))
}

fn spawn(app: &mut App, id: &'static str, team: usize, place: Vec3) -> Entity {
    app.world_mut()
        .run_system_cached_with(
            |In((id, team, place)): In<(&'static str, usize, Vec3)>,
             mut commands: Commands,
             mut next_id: ResMut<NextSpawnId>| {
                let team = Team::Player(team);
                spawn_unit(&mut commands, &mut next_id, id, team, None, place, 0, team)
            },
            (id, team, place),
        )
        .unwrap()
}

/// A square building.
fn place_building(app: &mut App, place: Vec3, half: f32) -> Plot {
    let def = registry::EntityDef {
        radius: half,
        ..*registry::entity("Barracks").unwrap()
    };
    let (transform, footprint) = (Transform::from_translation(place), Footprint::of(&def));
    app.world_mut().spawn((
        Structure { id: "Barracks" },
        transform,
        footprint,
        Health::new(100.0),
    ));
    app.update();
    footprint.plot(&transform)
}

fn order(app: &mut App, unit: Entity, order: MoveOrder) {
    app.world_mut().entity_mut(unit).insert(order);
}

fn send_group(app: &mut App, units: &[Entity], target: Vec3) {
    let members = units
        .iter()
        .map(|unit| {
            let world = app.world();
            FormationMember::from_unit(
                world.get::<Transform>(*unit).unwrap(),
                world.get::<Unit>(*unit).unwrap(),
            )
        })
        .collect::<Vec<_>>();
    let bounds = *app.world().resource::<MapBounds>();
    let places = formation_places(&members, target, app.world().resource(), bounds);
    for (unit, place) in units.iter().zip(places) {
        order(app, *unit, MoveOrder::to(place));
    }
}

fn place_of(app: &App, unit: Entity) -> Vec3 {
    app.world().get::<Transform>(unit).unwrap().translation
}

fn is_going(app: &App, unit: Entity) -> bool {
    app.world().get::<MoveOrder>(unit).is_some()
}

fn outline_of(app: &App, unit: Entity) -> Plot {
    let world = app.world();
    world
        .get::<Footprint>(unit)
        .unwrap()
        .plot(world.get::<Transform>(unit).unwrap())
}

/// Where a disc of its width just fills the front and the back of a unit.
fn ends_of(outline: &Plot) -> [Vec3; 2] {
    let reach = Vec3::new(outline.ahead.x, 0.0, outline.ahead.y) * outline.body.spine();
    [outline.at + reach, outline.at - reach]
}

/// Depth of the deepest overlap between two of these units.
fn worst_overlap(app: &App, units: &[Entity]) -> f32 {
    let bodies = units
        .iter()
        .map(|unit| outline_of(app, *unit))
        .collect::<Vec<_>>();
    let mut worst = 0.0f32;
    for (i, a) in bodies.iter().enumerate() {
        for b in &bodies[i + 1..] {
            worst = worst.max(-a.room_to(b));
        }
    }
    worst
}

fn run(app: &mut App, seconds: f32) {
    for _ in 0..(seconds / 0.025) as usize {
        app.update();
    }
}

#[test]
fn a_mixed_group_arrives_in_order_behind_a_building() {
    let mut app = plain();
    place_building(&mut app, at(0.0, 0.0), 2.6);
    let mut units = Vec::new();
    for i in 0..8 {
        let place = at(-16.0 + (i % 4) as f32 * 2.2, -2.0 + (i / 4) as f32 * 2.2);
        units.push(spawn(&mut app, "Tank", 0, place));
    }
    for i in 0..12 {
        let place = at(-19.0 + (i % 3) as f32 * 0.8, -2.0 + (i / 3) as f32 * 0.8);
        units.push(spawn(&mut app, "LightRifleInfantry", 0, place));
    }
    app.update();
    let target = at(14.0, 1.0);
    send_group(&mut app, &units, target);
    let mut deepest = 0.0f32;
    for _ in 0..80 {
        run(&mut app, 0.5);
        deepest = deepest.max(worst_overlap(&app, &units));
    }
    assert!(
        units.iter().all(|unit| !is_going(&app, *unit)),
        "somebody still walks"
    );
    for unit in &units {
        let left = xz_distance(place_of(&app, *unit), target);
        assert!(left < 9.0, "one is {left} m away");
    }
    assert!(
        worst_overlap(&app, &units) < 0.06,
        "{}",
        worst_overlap(&app, &units)
    );
    assert!(
        deepest < 0.35,
        "bodies went {deepest} m into each other on the way"
    );
}

#[test]
fn nobody_enters_blocked_ground_on_any_map() {
    for map in SKIRMISH_MAPS.iter() {
        let terrain = TerrainField::of(map);
        let half = terrain.spec().half;
        let mut app = field(terrain.clone(), half);
        let mut seed = 7u32;
        let mut random = move |half: Vec2| {
            let mut next = || {
                seed = seed.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
                (seed >> 8) as f32 / (1u32 << 24) as f32 * 2.0 - 1.0
            };
            at(next() * half.x, next() * half.y)
        };
        let ids = [
            "LightRifleInfantry",
            "Tank",
            "Worker",
            "SiegeDrillTank",
            "HeavySiegeWalker",
        ];
        let mut units = Vec::new();
        while units.len() < 30 {
            let id = ids[units.len() % ids.len()];
            let radius = registry::entity(id).unwrap().radius;
            let place = random(half);
            // Not in a hole, from which it would have to squeeze out.
            let grid = app.world().resource::<NavGrid>();
            if grid.can_reach(place, place, radius) {
                units.push((spawn(&mut app, id, 0, place), radius));
            }
        }
        app.update();
        for _ in 0..4 {
            for (unit, _) in &units {
                order(&mut app, *unit, MoveOrder::to(random(half)));
            }
            for _ in 0..320 {
                app.update();
                for (unit, radius) in &units {
                    let place = place_of(&app, *unit);
                    assert!(
                        terrain.ground_at(place).is_passable(),
                        "{}: somebody stands on {:?} at {place}",
                        map.id,
                        terrain.ground_at(place)
                    );
                    let grid = app.world().resource::<NavGrid>();
                    let room = grid.room_at(place.xz());
                    assert!(
                        room > radius * 0.8,
                        "{}: {room} m of room at {place}",
                        map.id
                    );
                    for end in ends_of(&outline_of(&app, *unit)) {
                        let room = grid.room_at(end.xz());
                        assert!(
                            room > radius * 0.6,
                            "{}: {room} m of room at the end {end}",
                            map.id
                        );
                    }
                }
            }
        }
    }
}

#[test]
fn a_truck_gets_out_of_a_hole_between_buildings() {
    let mut app = plain();
    let walls = [
        place_building(&mut app, at(-4.4, 0.0), 2.5),
        place_building(&mut app, at(0.0, -4.4), 2.5),
        place_building(&mut app, at(0.0, 4.4), 2.5),
        place_building(&mut app, at(4.5, 0.0), 1.0),
    ];
    let truck = spawn(&mut app, "Worker", 0, at(0.0, 0.0));
    app.update();
    let goal = at(14.0, 2.0);
    let radius = registry::entity("Worker").unwrap().radius;
    let grid = app.world().resource::<NavGrid>();
    assert!(!grid.connects(at(0.0, 0.0), goal, radius), "it has a way");
    order(&mut app, truck, MoveOrder::to(goal));
    for _ in 0..40 {
        run(&mut app, 0.5);
        let place = place_of(&app, truck);
        let gap = walls.iter().map(|wall| wall.gap(place));
        assert!(
            gap.fold(f32::MAX, f32::min) > 0.25,
            "into a wall at {place}"
        );
    }
    let left = xz_distance(place_of(&app, truck), goal);
    assert!(left < 0.3, "it is still {left} m away");
}

#[test]
fn a_vehicle_turns_before_it_drives() {
    let mut app = plain();
    let tank = spawn(&mut app, "Tank", 0, at(0.0, 0.0));
    app.update();
    let looks = heading_of(app.world().get::<Transform>(tank).unwrap().rotation);
    let behind = -looks * 12.0;
    order(&mut app, tank, MoveOrder::to(at(behind.x, behind.y)));
    for _ in 0..400 {
        let before = place_of(&app, tank);
        app.update();
        let step = (place_of(&app, tank) - before).xz();
        if step.length() > 0.004 {
            let looks = heading_of(app.world().get::<Transform>(tank).unwrap().rotation);
            assert!(step.normalize().dot(looks) > 0.95, "it slides sideways");
        }
    }
    assert!(xz_distance(place_of(&app, tank), at(behind.x, behind.y)) < 0.2);
}

#[test]
fn idle_friends_make_way() {
    let mut app = plain();
    // Two buildings leave a lane that is filled by idle soldiers.
    place_building(&mut app, at(0.0, -5.0), 3.0);
    place_building(&mut app, at(0.0, 5.0), 3.0);
    let idle = (0..5)
        .map(|i| {
            spawn(
                &mut app,
                "LightRifleInfantry",
                0,
                at(0.0, -1.5 + i as f32 * 0.75),
            )
        })
        .collect::<Vec<_>>();
    let tank = spawn(&mut app, "Tank", 0, at(-8.0, 0.0));
    app.update();
    order(&mut app, tank, MoveOrder::to(at(8.0, 0.0)));
    run(&mut app, 8.0);
    assert!(
        xz_distance(place_of(&app, tank), at(8.0, 0.0)) < 0.3,
        "{}",
        place_of(&app, tank)
    );
    assert!(
        idle.iter()
            .all(|unit| app.world().get::<Health>(*unit).unwrap().current > 0.0)
    );
}

#[test]
fn a_tank_rolls_over_enemy_soldiers_only() {
    for (team, crushed) in [(1, true), (0, false)] {
        let mut app = plain();
        let tank = spawn(&mut app, "Tank", 0, at(-5.0, 0.0));
        let soldier = spawn(&mut app, "LightRifleInfantry", team, at(0.0, 0.0));
        app.insert_resource(TeamRelations::default());
        order(&mut app, tank, MoveOrder::to(at(6.0, 0.0)));
        let mut victims = Vec::new();
        for _ in 0..240 {
            app.update();
            victims.extend(
                app.world_mut()
                    .resource_mut::<Messages<RolledOver>>()
                    .drain()
                    .map(|event| (event.by, event.victim)),
            );
        }
        assert_eq!(victims.contains(&(tank, soldier)), crushed, "team {team}");
        assert!(xz_distance(place_of(&app, tank), at(6.0, 0.0)) < 0.3);
    }
}

#[test]
fn a_unit_stops_next_to_what_it_was_sent_to() {
    let mut app = plain();
    let house = place_building(&mut app, at(0.0, 0.0), 2.2);
    let worker = spawn(&mut app, "Worker", 0, at(-12.0, 3.0));
    app.update();
    let half = outline_of(&app, worker).body.half_length();
    order(
        &mut app,
        worker,
        MoveOrder::near(house, half + CONTACT_MARGIN_M),
    );
    run(&mut app, 9.0);
    assert!(!is_going(&app, worker));
    let gap = house.gap(place_of(&app, worker));
    assert!(
        gap <= half + CONTACT_MARGIN_M && gap >= half * 0.95,
        "{gap}"
    );
}

#[test]
fn places_of_a_group_are_reachable_and_apart() {
    let mut app = plain();
    place_building(&mut app, at(0.0, 0.0), 2.6);
    let ids = [
        "Tank",
        "LightRifleInfantry",
        "SiegeArtilleryVehicle",
        "Helicopter",
    ];
    let members = (0..24)
        .map(|i| {
            let place = at(-20.0 + (i % 6) as f32 * 2.5, 10.0 + (i / 6) as f32 * 2.5);
            let unit = spawn(&mut app, ids[i % ids.len()], 0, place);
            let world = app.world();
            FormationMember::from_unit(
                world.get::<Transform>(unit).unwrap(),
                world.get::<Unit>(unit).unwrap(),
            )
        })
        .collect::<Vec<_>>();
    let grid = app.world().resource::<NavGrid>();
    let places = formation_places(&members, Vec3::ZERO, grid, *app.world().resource());
    let march = |domain: MovementDomain| {
        let group = members.iter().filter(|member| member.domain == domain);
        let middle = group.clone().map(|m| m.position).sum::<Vec3>() / group.count() as f32;
        -middle.xz().normalize()
    };
    for (i, a) in members.iter().enumerate() {
        if a.domain == MovementDomain::Terrain {
            assert!(
                grid.fits(places[i], a.footprint.half_width() * 0.99),
                "{}",
                places[i]
            );
        }
        let ahead = march(a.domain);
        let standing = |i: usize, member: &FormationMember| Plot {
            at: places[i],
            ahead,
            body: member.footprint,
        };
        for (j, b) in members.iter().enumerate().skip(i + 1) {
            if a.domain == b.domain {
                let gap = standing(i, a).room_to(&standing(j, b));
                assert!(gap >= -0.02, "{i} and {j} overlap by {gap}");
            }
        }
    }
}

#[test]
fn two_trucks_that_meet_in_a_narrow_lane_both_get_through() {
    let mut app = plain();
    // A wall across the whole map with one gap, twelve metres long and just wider than a truck.
    for z in [7.3, 19.3, 31.3] {
        place_building(&mut app, at(0.0, z), 6.0);
        place_building(&mut app, at(0.0, -z), 6.0);
    }
    let west = spawn(&mut app, "Worker", 0, at(-9.0, 0.0));
    let east = spawn(&mut app, "Worker", 0, at(9.0, 0.0));
    order(&mut app, west, MoveOrder::to(at(14.0, 0.0)));
    order(&mut app, east, MoveOrder::to(at(-14.0, 0.0)));
    let mut worst = 0.0f32;
    for _ in 0..60 {
        run(&mut app, 1.0);
        worst = worst.max(worst_overlap(&app, &[west, east]));
    }
    let (west, east) = (place_of(&app, west), place_of(&app, east));
    assert!(west.x > 12.0, "{west}");
    assert!(east.x < -12.0, "{east}");
    assert!(worst < 0.15, "{worst} m into each other");
}
