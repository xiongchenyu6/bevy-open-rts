//! What the `shot` tool needs from inside the game.

use crate::*;

pub fn shot_map_ids() -> Vec<&'static str> {
    SKIRMISH_MAPS.iter().map(|map| map.id).collect()
}

/// The plan of a map with starts (white), ore (yellow), crystal (blue), neutral buildings (magenta)
/// and crates (red) marked. Width, height, RGBA.
pub fn shot_map_plan(id: &str, width: usize) -> Option<(usize, usize, Vec<u8>)> {
    let map = skirmish_map(id)?;
    let field = TerrainField::of(map);
    let mut pixels = overview_pixels(&field, width);
    let height = overview_height(&field, width);
    let per_metre = width as f32 / map.size.0;
    let mut mark = |at: (f32, f32), radius: f32, colour: [u8; 3]| {
        let (cx, cy, r) = (at.0 * per_metre, at.1 * per_metre, radius * per_metre);
        for y in 0..height {
            for x in 0..width {
                let d = Vec2::new(x as f32 + 0.5 - cx, y as f32 + 0.5 - cy).length();
                if d <= r {
                    pixels[(y * width + x) * 4..][..3].copy_from_slice(&colour);
                }
            }
        }
    };
    for start in map.spawn_points {
        mark(*start, 2.8, [245, 245, 245]);
    }
    for node in map.resources {
        let colour = match node.kind {
            ResourceKind::Ore => [250, 200, 40],
            ResourceKind::Crystal => [60, 160, 255],
        };
        mark(node.position, 0.7, colour);
    }
    for tech in map.neutral_tech {
        mark(tech.position, 1.6, [230, 60, 230]);
    }
    for supply in map.supply_crates {
        mark(supply.position, 0.8, [255, 50, 40]);
    }
    Some((width, height, pixels))
}

/// Puts the camera over a place of the running match, at once.
pub fn shot_look(app: &mut App, x: f32, z: f32, distance: f32) {
    app.world_mut()
        .resource_mut::<RtsCamera>()
        .jump_to(CameraView {
            focus: Vec3::new(x, 0.0, z),
            distance,
            ..default()
        });
}

/// Lifts the fog of war.
pub fn shot_reveal(app: &mut App) {
    app.insert_resource(VisiblePlayer::all_players(Team::Player(0)));
}

/// Leaves only the battlefield on the picture.
pub fn shot_hide_interface(app: &mut App) {
    let world = app.world_mut();
    let mut roots = world.query_filtered::<&mut Visibility, (With<Node>, Without<ChildOf>)>();
    for mut visibility in roots.iter_mut(world) {
        *visibility = Visibility::Hidden;
    }
}
