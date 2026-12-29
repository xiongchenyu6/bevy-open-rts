//! Fog of war: what the viewing player sees now, has seen before, and has never seen.

use crate::*;

pub(crate) const FOG_REVEAL_RADIUS: f32 = 11.5;

pub(crate) const FOG_COMPENSATION: f32 = 2.0;

#[derive(Component, Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct VisibilityState {
    pub(crate) visible: bool,
}

#[derive(Component, Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct FogMemoryVisible;

#[derive(Component)]
pub(crate) struct VisionRadius(pub(crate) f32);

/// Grid cells along each side of the map in which sight is remembered and drawn.
pub(crate) const FOG_TEXELS: usize = 256;
/// The picture of the fog follows sight at this pace.
const FOG_REDRAW_SECONDS: f32 = 0.05;
const FOG_GLIDE_PER_SECOND: f32 = 7.0;

/// What the viewing player has seen of the map.
#[derive(Resource)]
pub(crate) struct FogOfWar {
    pub(crate) explored: Vec<bool>,
    /// Seen now and seen before as drawn, 0..=1. Glides after the facts.
    shown: Vec<Vec2>,
    since_redraw: f32,
}

impl Default for FogOfWar {
    fn default() -> Self {
        Self {
            explored: vec![false; FOG_TEXELS * FOG_TEXELS],
            shown: vec![Vec2::ZERO; FOG_TEXELS * FOG_TEXELS],
            since_redraw: FOG_REDRAW_SECONDS,
        }
    }
}

impl FogOfWar {
    fn cell(place: Vec3, bounds: MapBounds) -> usize {
        let half = Vec2::new(bounds.half_width, bounds.half_depth);
        let cell = ((place.xz() + half) / (2.0 * half) * FOG_TEXELS as f32)
            .clamp(Vec2::ZERO, Vec2::splat(FOG_TEXELS as f32 - 1.0))
            .as_usizevec2();
        cell.y * FOG_TEXELS + cell.x
    }

    pub(crate) fn is_explored(&self, place: Vec3, bounds: MapBounds) -> bool {
        self.explored[Self::cell(place, bounds)] || self.is_seen(place, bounds)
    }

    /// What has been seen now and before as it is drawn, 0..=1, at a share of the way over the map.
    pub(crate) fn shown_at(&self, share: Vec2) -> Vec2 {
        let cell = (share * FOG_TEXELS as f32)
            .clamp(Vec2::ZERO, Vec2::splat(FOG_TEXELS as f32 - 1.0))
            .as_usizevec2();
        self.shown[cell.y * FOG_TEXELS + cell.x]
    }

    /// Whether the player sees the place now.
    pub(crate) fn is_seen(&self, place: Vec3, bounds: MapBounds) -> bool {
        self.shown[Self::cell(place, bounds)].x > 0.5
    }
}

pub(crate) fn initial_visibility_state(team: Team, visible_team: Team) -> VisibilityState {
    VisibilityState {
        visible: team == visible_team,
    }
}

/// Remembers what the viewing player and allies see now and draws it into the fog picture that
/// every world material reads (red: seen now, green: seen before).
pub(crate) fn update_fog_of_war(
    time: Res<Time>,
    visible_player: Res<VisiblePlayer>,
    relations: Res<TeamRelations>,
    bounds: Res<MapBounds>,
    mut fog: ResMut<FogOfWar>,
    revealers: Query<(&Team, &Transform, &VisionRadius, &VisibilityState)>,
    shared: Option<Res<WorldShared>>,
    images: Option<ResMut<Assets<Image>>>,
) {
    fog.since_redraw += time.delta_secs();
    if fog.since_redraw < FOG_REDRAW_SECONDS {
        return;
    }
    let elapsed = fog.since_redraw;
    fog.since_redraw = 0.0;
    let everything = visible_player.all_players_visible();
    let mut seen = vec![everything; FOG_TEXELS * FOG_TEXELS];
    if !everything {
        for (team, transform, vision, state) in &revealers {
            if state.visible && relations.are_allied(visible_player.team, *team) {
                let radius = vision.0 + FOG_COMPENSATION;
                mark_disc(&mut seen, *bounds, transform.translation, radius);
            }
        }
        for (explored, seen) in fog.explored.iter_mut().zip(&seen) {
            *explored |= seen;
        }
    }
    let (Some(shared), Some(mut images)) = (shared, images) else {
        return;
    };
    let now = softened(&seen);
    let before = if everything {
        now.clone()
    } else {
        softened(&fog.explored)
    };
    let t = 1.0 - (-FOG_GLIDE_PER_SECOND * elapsed).exp();
    let Some(mut image) = images.get_mut(&shared.fog) else {
        return;
    };
    let Some(pixels) = image.data.as_mut() else {
        return;
    };
    for (((shown, pixel), now), before) in fog
        .shown
        .iter_mut()
        .zip(pixels.chunks_exact_mut(2))
        .zip(now)
        .zip(before)
    {
        *shown = shown.lerp(Vec2::new(now, before), t);
        pixel[0] = (shown.x * 255.0 + 0.5) as u8;
        pixel[1] = (shown.y * 255.0 + 0.5) as u8;
    }
}

fn mark_disc(cells: &mut [bool], bounds: MapBounds, centre: Vec3, radius: f32) {
    let half = Vec2::new(bounds.half_width, bounds.half_depth);
    let per_metre = FOG_TEXELS as f32 / (2.0 * half);
    let c = (centre.xz() + half) * per_metre;
    let r = radius * per_metre;
    let last = FOG_TEXELS as f32 - 1.0;
    let low = (c - r)
        .floor()
        .clamp(Vec2::ZERO, Vec2::splat(last))
        .as_usizevec2();
    let high = (c + r)
        .ceil()
        .clamp(Vec2::ZERO, Vec2::splat(last))
        .as_usizevec2();
    for y in low.y..=high.y {
        for x in low.x..=high.x {
            let d = (Vec2::new(x as f32 + 0.5, y as f32 + 0.5) - c) / r;
            if d.length_squared() <= 1.0 {
                cells[y * FOG_TEXELS + x] = true;
            }
        }
    }
}

/// The cells as numbers with a soft border.
fn softened(cells: &[bool]) -> Vec<f32> {
    const WEIGHTS: [f32; 5] = [0.0625, 0.25, 0.375, 0.25, 0.0625];
    let across = |source: &[f32], step: usize| -> Vec<f32> {
        let line = |i: usize| {
            if step == 1 {
                i % FOG_TEXELS
            } else {
                i / FOG_TEXELS
            }
        };
        (0..source.len())
            .map(|i| {
                (0..5)
                    .map(|tap| {
                        let at = line(i) as i32 + tap - 2;
                        let shift = at.clamp(0, FOG_TEXELS as i32 - 1) - line(i) as i32;
                        source[(i as i32 + shift * step as i32) as usize] * WEIGHTS[tap as usize]
                    })
                    .sum()
            })
            .collect()
    };
    let numbers = cells
        .iter()
        .map(|cell| f32::from(*cell))
        .collect::<Vec<_>>();
    across(&across(&numbers, 1), FOG_TEXELS)
}

pub(crate) fn update_visibility(
    mut commands: Commands,
    visible_player: Res<VisiblePlayer>,
    relations: Res<TeamRelations>,
    mut visibility_params: ParamSet<(
        Query<(&Team, &Transform, &VisionRadius, &VisibilityState)>,
        Query<(
            Entity,
            &Team,
            &Transform,
            Option<&Structure>,
            Option<&FogMemoryVisible>,
            &mut VisibilityState,
        )>,
    )>,
) {
    let visible_team = visible_player.team;
    let all_players_visible = visible_player.all_players_visible();
    // Allies share what they see.
    let revealers = visibility_params
        .p0()
        .iter()
        .filter(|(team, .., state)| relations.are_allied(visible_team, **team) && state.visible)
        .map(|(_, transform, sight, _)| (transform.translation, sight.0))
        .collect::<Vec<_>>();

    for (entity, team, transform, structure, remembered, mut state) in &mut visibility_params.p1() {
        let is_seen = all_players_visible
            || relations.are_allied(visible_team, *team)
            || revealers.iter().any(|(source, radius)| {
                xz_distance(transform.translation, *source) <= *radius + FOG_COMPENSATION
            });
        let was_seen = std::mem::replace(&mut state.visible, is_seen);
        if is_seen {
            if remembered.is_some() {
                commands.entity(entity).try_remove::<FogMemoryVisible>();
            }
            continue;
        }
        commands.entity(entity).try_remove::<Selected>();
        if structure.is_some() && was_seen {
            commands.entity(entity).try_insert(FogMemoryVisible);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_disc_covers_its_radius_and_nothing_beyond() {
        let bounds = MapBounds::from_size((100.0, 60.0));
        let mut cells = vec![false; FOG_TEXELS * FOG_TEXELS];
        let centre = Vec3::new(20.0, 0.0, -10.0);
        mark_disc(&mut cells, bounds, centre, 9.0);
        for (i, cell) in cells.iter().enumerate() {
            let at = Vec3::new(
                ((i % FOG_TEXELS) as f32 + 0.5) / FOG_TEXELS as f32 * 100.0 - 50.0,
                0.0,
                ((i / FOG_TEXELS) as f32 + 0.5) / FOG_TEXELS as f32 * 60.0 - 30.0,
            );
            assert_eq!(*cell, at.distance(centre) <= 9.0, "{at}");
        }
    }

    #[test]
    fn the_border_between_seen_and_unseen_is_a_gradient() {
        let cells = (0..FOG_TEXELS * FOG_TEXELS)
            .map(|i| i % FOG_TEXELS < 100)
            .collect::<Vec<_>>();
        let soft = softened(&cells);
        let row = &soft[50 * FOG_TEXELS..51 * FOG_TEXELS];
        assert_eq!((row[90], row[110]), (1.0, 0.0));
        assert!(row.windows(2).all(|pair| pair[0] >= pair[1]));
        assert!(row[99] > 0.5 && row[99] < 1.0 && row[100] > 0.0 && row[100] < 0.5);
    }
}
