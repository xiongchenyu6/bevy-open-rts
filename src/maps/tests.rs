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
        grid.rebuild_with_terrain(MapBounds::from_map(map), &[], &field);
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

    fn walk(&self, from: Vec3, to: Vec3) -> f32 {
        let path = self.grid.find_path(from, to).unwrap_or_default();
        if path.last().is_none_or(|end| xz_distance(*end, to) > 1.2) {
            return f32::INFINITY;
        }
        let mut length = 0.0;
        let mut last = from;
        for point in path {
            length += xz_distance(last, point);
            last = point;
        }
        length
    }
}

#[test]
fn everything_on_a_map_can_be_reached_on_foot() {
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
            } else if at.distance(home) > 1.0 && !battle.walk(home, at).is_finite() {
                wrong.push(format!("{}: {what} at {at:.1} is cut off", map.id));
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
            let radius = registry::entity(tech.id).unwrap().radius;
            assert!(
                battle.field.is_buildable(at, radius),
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
                        && battle.field.is_buildable(site, 1.7)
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
                .filter(|d| *d < 16.0)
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
            let Some(path) = battle.grid.find_path(from, to) else {
                continue;
            };
            let mut last = path[0];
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
