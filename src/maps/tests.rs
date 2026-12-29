//! Every battlefield must be playable the way it is drawn.

use super::*;

struct Battlefield {
    map: &'static SkirmishMapDef,
    field: TerrainField,
    grid: NavGrid,
}

fn battlefields() -> impl Iterator<Item = Battlefield> {
    SKIRMISH_MAPS.iter().map(|map| {
        let field = TerrainField::of(map);
        let mut grid = NavGrid::default();
        grid.rebuild(MapBounds::from_map(map), &field, &[]);
        Battlefield { map, field, grid }
    })
}

impl Battlefield {
    fn at(&self, point: (f32, f32)) -> Vec3 {
        map_local_to_world(self.map, point)
    }

    fn starts(&self) -> Vec<Vec3> {
        self.map.spawn_points.iter().map(|p| self.at(*p)).collect()
    }

    fn way(&self, from: Vec3, to: Vec3, radius: f32) -> Option<Vec<Vec3>> {
        let to = Destination {
            target: Plot::point(to),
            within: 0.0,
        };
        self.grid
            .find_way(&mut NavSearch::default(), from, to, radius, &[])
            .map(|route| route.points)
    }
}

/// Of the widest vehicle.
const WIDEST_M: f32 = 1.2;

#[test]
fn everything_on_a_map_can_be_reached_by_the_widest_vehicle() {
    let mut wrong = Vec::new();
    for battle in battlefields() {
        let map = battle.map;
        let home = battle.starts()[0];
        let places = (map.spawn_points.iter().map(|p| ("start", *p)))
            .chain(map.resources.iter().map(|r| ("resource", r.position)))
            .chain(map.neutral_tech.iter().map(|t| (t.id, t.position)))
            .chain(map.supply_crates.iter().map(|c| ("crate", c.position)));
        for (what, point) in places {
            let at = battle.at(point);
            let ground = battle.field.ground_at(at);
            if !ground.is_passable() {
                wrong.push(format!("{}: {what} at {at:.1} on {ground:?}", map.id));
            } else if !battle.grid.connects(home, at, WIDEST_M) {
                wrong.push(format!("{}: {what} at {at:.1} is cut off", map.id));
            }
        }
    }
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
}

#[test]
fn nothing_blocks_a_road() {
    let mut wrong = Vec::new();
    for battle in battlefields() {
        for road in &battle.field.spec().roads {
            let Shape::Path(points, _) = road else {
                continue;
            };
            for leg in points.windows(2) {
                let steps = (leg[0].distance(leg[1]) / 0.5).ceil() as usize;
                let blocked = (0..=steps)
                    .map(|i| leg[0].lerp(leg[1], i as f32 / steps as f32))
                    .find(|place| battle.grid.room_at(*place) < WIDEST_M);
                if let Some(place) = blocked {
                    let beside = battle.grid.away_from_walls(place) * -WIDEST_M;
                    let wall = battle.field.ground_at((place + beside).extend(0.0).xzy());
                    wrong.push(format!("{}: {wall:?} at {place:.1}", battle.map.id));
                }
            }
        }
    }
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
}

#[test]
fn relics_stand_free_on_dry_ground() {
    let mut wrong = Vec::new();
    for battle in battlefields() {
        let map = battle.map;
        let taken = (map.spawn_points.iter().map(|p| (battle.at(*p), 7.0)))
            .chain(map.resources.iter().map(|r| (battle.at(r.position), 1.6)))
            .chain(
                map.supply_crates
                    .iter()
                    .map(|c| (battle.at(c.position), 1.5)),
            )
            .chain(map.neutral_tech.iter().map(|tech| {
                (
                    battle.at(tech.position),
                    registry::entity(tech.id).unwrap().radius + 0.3,
                )
            }))
            .collect::<Vec<_>>();
        let relics = &battle.field.spec().relics;
        for (i, relic) in relics.iter().enumerate() {
            let place = Vec3::new(relic.at.x, 0.0, relic.at.y);
            let ground = battle.field.ground_at(place);
            if ground != Ground::Relic {
                wrong.push(format!(
                    "{}: {} at {} on {ground:?}",
                    map.id, relic.model, relic.at
                ));
            }
            if let Some((at, _)) = taken
                .iter()
                .find(|(at, room)| relic.distance(at.xz()) < *room)
            {
                wrong.push(format!(
                    "{}: {} at {} too near to {at}",
                    map.id, relic.model, relic.at
                ));
            }
            if let Some(other) = relics[..i]
                .iter()
                .find(|other| other.at.distance(relic.at) < 2.4)
            {
                wrong.push(format!("{}: {} in {}", map.id, relic.model, other.model));
            }
        }
    }
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
}

#[test]
fn neutral_buildings_stand_on_level_ground() {
    for battle in battlefields() {
        for tech in battle.map.neutral_tech {
            let at = battle.at(tech.position);
            let plan = plan_plot(registry::entity(tech.id).unwrap(), at, GATE_YAW);
            assert!(
                battle.field.is_buildable(&plan),
                "{}: {} at {at}",
                battle.map.id,
                tech.id
            );
        }
    }
}

#[test]
fn every_start_has_room_for_a_base() {
    for battle in battlefields() {
        for home in battle.starts() {
            let mut sites: Vec<Vec3> = Vec::new();
            for z in -14..=14 {
                for x in -14..=14 {
                    let site = home + Vec3::new(x as f32, 0.0, z as f32);
                    let far = xz_distance(site, home);
                    if (4.5..=14.0).contains(&far)
                        && battle.field.is_buildable(&Plot::disc(site, 1.7))
                        && sites.iter().all(|other| xz_distance(*other, site) > 4.0)
                    {
                        sites.push(site);
                    }
                }
            }
            assert!(
                sites.len() >= 14,
                "{}: only {} building sites around {home}",
                battle.map.id,
                sites.len()
            );
        }
    }
}

#[test]
fn all_players_start_with_the_same_supplies() {
    for battle in battlefields() {
        let near = |home: Vec3, crystal: bool| {
            let mut far = (battle.map.resources.iter())
                .filter(|r| matches!(r.kind, ResourceKind::Crystal) == crystal)
                .map(|r| xz_distance(battle.at(r.position), home))
                .filter(|d| *d < 14.0)
                .collect::<Vec<_>>();
            far.sort_by(f32::total_cmp);
            far
        };
        let starts = battle.starts();
        for crystal in [false, true] {
            let first = near(starts[0], crystal);
            assert!(!first.is_empty(), "{}: nothing to gather", battle.map.id);
            for start in &starts[1..] {
                let own = near(*start, crystal);
                assert_eq!(own.len(), first.len(), "{} {start}", battle.map.id);
                let differs = own.iter().zip(&first).any(|(a, b)| (a - b).abs() > 1.0);
                assert!(!differs, "{} {start}: {own:?} {first:?}", battle.map.id);
            }
        }
    }
}

/// The promise of the terrain: what is drawn as cliff, water, rock or wood is never crossed.
#[test]
fn no_path_crosses_ground_that_is_drawn_as_blocked() {
    for battle in battlefields() {
        let half = battle.field.spec().half;
        let mut from = battle.starts()[0];
        let mut walked = 0;
        for i in 0..160 {
            let p = (Vec2::new(hash01(i, 1, 5), hash01(i, 2, 5)) * 2.0 - 1.0) * (half - 1.0);
            let to = Vec3::new(p.x, 0.0, p.y);
            let Some(path) = battle.way(from, to, 0.4) else {
                continue;
            };
            let mut last = from;
            for point in path {
                for k in 0..=10 {
                    let step = last.lerp(point, k as f32 / 10.0);
                    let ground = battle.field.ground_at(step);
                    assert!(
                        ground.is_passable(),
                        "{}: {ground:?} at {step}",
                        battle.map.id
                    );
                }
                last = point;
                walked += 1;
            }
            from = last;
        }
        assert!(walked > 200, "{}: {walked}", battle.map.id);
    }
}
