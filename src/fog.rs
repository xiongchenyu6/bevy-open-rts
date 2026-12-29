//! Fog of war: what the viewing player sees now, has seen before, and has never seen.

use std::f32::consts::TAU;

use crate::*;

/// Things have a size, so they are noticed this much further away.
const NOTICE_M: f32 = 2.0;
/// Eyes of units and of buildings above the ground.
const EYE_M: f32 = 1.2;
const TOWER_EYE_M: f32 = 3.0;
/// Looks are followed over the land in steps of this length, side by side as far apart.
const LOOK_STEP_M: f32 = 0.4;

#[derive(Component, Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct VisibilityState {
    pub(crate) visible: bool,
}

#[derive(Component, Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct FogMemoryVisible;

#[derive(Component)]
pub(crate) struct VisionRadius(pub(crate) f32);

/// Somebody who looks around. Cliffs and boulders are in the way, except from the air.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Eye {
    pub(crate) team: Team,
    at: Vec3,
    reach: f32,
    is_high: bool,
}

pub(crate) type EyeItem<'a> = (
    &'a Team,
    &'a Transform,
    &'a VisionRadius,
    Option<&'a MovementDomain>,
    Has<Structure>,
);

impl Eye {
    pub(crate) fn of(
        (team, transform, sight, domain, is_building): (
            &Team,
            &Transform,
            &VisionRadius,
            Option<&MovementDomain>,
            bool,
        ),
    ) -> Self {
        let height = if is_building { TOWER_EYE_M } else { EYE_M };
        Self {
            team: *team,
            at: transform.translation + Vec3::Y * height,
            reach: sight.0 + NOTICE_M,
            is_high: domain != Some(&MovementDomain::Terrain),
        }
    }

    /// Whether it sees a point, which may be up in the air itself.
    pub(crate) fn sees(&self, point: Vec3, is_in_air: bool, field: &TerrainField) -> bool {
        xz_distance(self.at, point) <= self.reach
            && (self.is_high || is_in_air || field.is_clear(self.at, point))
    }

    /// The cells of the fog that it looks into. `marks` is all false before and after.
    fn view(&self, bounds: MapBounds, field: &TerrainField, marks: &mut [bool]) -> Vec<u32> {
        let mut cells = Vec::new();
        if self.is_high || field.is_empty() {
            mark_disc(marks, bounds, self.at, self.reach);
            cells.extend((0..marks.len() as u32).filter(|cell| marks[*cell as usize]));
        } else {
            let steps = (self.reach / LOOK_STEP_M).ceil() as usize;
            let looks = (TAU * self.reach / LOOK_STEP_M).ceil() as usize;
            for look in 0..looks {
                let towards = Vec2::from_angle(TAU * look as f32 / looks as f32);
                // How steeply the land so far makes it look upwards.
                let mut horizon = f32::NEG_INFINITY;
                for step in 0..=steps {
                    let far = (step as f32 * LOOK_STEP_M).min(self.reach);
                    let place = self.at.xz() + towards * far;
                    if !bounds.contains_ground_point(place.extend(0.0).xzy()) {
                        break;
                    }
                    let rise = (field.cover_at(place) - self.at.y) / far.max(LOOK_STEP_M);
                    if rise + SEEN_ABOVE_M / far.max(LOOK_STEP_M) < horizon {
                        continue;
                    }
                    horizon = horizon.max(rise);
                    // Next to each other, looks leave gaps of less than a cell.
                    let cell = FogOfWar::cell(place.extend(0.0).xzy(), bounds);
                    for near in [cell, cell + 1, cell + FOG_TEXELS, cell + FOG_TEXELS + 1] {
                        if near < marks.len() && !std::mem::replace(&mut marks[near], true) {
                            cells.push(near as u32);
                        }
                    }
                }
            }
        }
        for cell in &cells {
            marks[*cell as usize] = false;
        }
        cells
    }
}

/// The ground is seen if something of this height on it would be.
const SEEN_ABOVE_M: f32 = 0.25;

/// What somebody saw when it was last worked out.
pub(crate) struct View {
    eye: Eye,
    cells: Vec<u32>,
    is_used: bool,
}

/// Grid cells along each side of the map in which sight is remembered and drawn.
pub(crate) const FOG_TEXELS: usize = 256;
/// The picture of the fog follows sight at this pace.
const FOG_REDRAW_SECONDS: f32 = 0.05;
/// Who has moved this far looks around anew.
const LOOK_AGAIN_M: f32 = 0.5;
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
#[allow(clippy::too_many_arguments)]
pub(crate) fn update_fog_of_war(
    time: Res<Time>,
    visible_player: Res<VisiblePlayer>,
    relations: Res<TeamRelations>,
    bounds: Res<MapBounds>,
    field: Res<TerrainField>,
    mut fog: ResMut<FogOfWar>,
    mut views: Local<HashMap<Entity, View>>,
    eyes: Query<(Entity, EyeItem, &VisibilityState)>,
    shared: Option<Res<WorldShared>>,
    images: Option<ResMut<Assets<Image>>>,
) {
    if field.is_changed() || bounds.is_changed() {
        views.clear();
    }
    fog.since_redraw += time.delta_secs();
    if fog.since_redraw < FOG_REDRAW_SECONDS {
        return;
    }
    let elapsed = fog.since_redraw;
    fog.since_redraw = 0.0;
    let everything = visible_player.all_players_visible();
    let mut seen = vec![everything; FOG_TEXELS * FOG_TEXELS];
    if !everything {
        let mut marks = Vec::new();
        for (entity, eye, state) in &eyes {
            let eye = Eye::of(eye);
            if !state.visible || !relations.are_allied(visible_player.team, eye.team) {
                continue;
            }
            let is_same = |view: &View| {
                view.eye.reach == eye.reach && view.eye.at.distance(eye.at) < LOOK_AGAIN_M
            };
            if !views.get(&entity).is_some_and(is_same) {
                marks.resize(seen.len(), false);
                let view = View {
                    eye,
                    cells: eye.view(*bounds, &field, &mut marks),
                    is_used: true,
                };
                views.insert(entity, view);
            }
            let Some(view) = views.get_mut(&entity) else {
                continue;
            };
            view.is_used = true;
            for cell in &view.cells {
                seen[*cell as usize] = true;
            }
        }
        views.retain(|_, view| std::mem::take(&mut view.is_used));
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

/// Where others look when they look at a body.
pub(crate) fn middle_of(place: Vec3, is_building: bool) -> Vec3 {
    place + Vec3::Y * if is_building { 1.5 } else { BODY_HEIGHT_M }
}

pub(crate) fn update_visibility(
    mut commands: Commands,
    visible_player: Res<VisiblePlayer>,
    relations: Res<TeamRelations>,
    match_state: Res<MatchState>,
    field: Res<TerrainField>,
    mut bodies: ParamSet<(
        Query<(EyeItem, &VisibilityState)>,
        Query<(
            Entity,
            &Team,
            &Transform,
            Option<&MovementDomain>,
            Has<Structure>,
            Has<FogMemoryVisible>,
            &mut VisibilityState,
        )>,
    )>,
) {
    let visible_team = visible_player.team;
    let all_players_visible = visible_player.all_players_visible();
    // Allies share what they see.
    let eyes = bodies
        .p0()
        .iter()
        .filter(|(_, state)| state.visible)
        .map(|(eye, _)| Eye::of(eye))
        .filter(|eye| relations.are_allied(visible_team, eye.team))
        .collect::<Vec<_>>();

    for (entity, team, transform, domain, is_building, is_remembered, mut state) in &mut bodies.p1()
    {
        let is_in_air = domain == Some(&MovementDomain::Air);
        let point = middle_of(transform.translation, is_building);
        let is_seen = all_players_visible
            || relations.are_allied(visible_team, *team)
            || (is_building && match_state.is_exposed(*team))
            || eyes.iter().any(|eye| eye.sees(point, is_in_air, &field));
        let was_seen = std::mem::replace(&mut state.visible, is_seen);
        if is_seen {
            if is_remembered {
                commands.entity(entity).try_remove::<FogMemoryVisible>();
            }
            continue;
        }
        commands.entity(entity).try_remove::<Selected>();
        if is_building && was_seen {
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

    /// What somebody sees who stands in the middle of a map with high ground in the east. Places
    /// are metres from the edge of the high ground.
    fn view_from(place: f32, is_high: bool) -> impl Fn(f32) -> bool {
        let field = TerrainField::new(Box::leak(Box::new(TerrainSpec {
            half: Vec2::splat(45.0),
            high: vec![(
                1,
                poly(&[(5.0, -50.0), (50.0, -50.0), (50.0, 50.0), (5.0, 50.0)]),
            )],
            ..default()
        })));
        let ground = |x: f32| Vec3::new(x, field.height_at(Vec3::X * x), 0.0);
        let edge = (0..100)
            .map(|i| i as f32 * 0.1)
            .find(|x| ground(*x).y > LEVEL_HEIGHT * 0.8)
            .unwrap();
        let eye = Eye {
            team: Team::Player(0),
            at: ground(edge + place) + Vec3::Y * EYE_M,
            reach: 12.0,
            is_high,
        };
        let bounds = MapBounds::from_size((90.0, 90.0));
        let mut marks = vec![false; FOG_TEXELS * FOG_TEXELS];
        let cells = eye.view(bounds, &field, &mut marks);
        assert!(!marks.contains(&true));
        move |x| cells.contains(&(FogOfWar::cell(Vec3::X * (edge + x), bounds) as u32))
    }

    #[test]
    fn a_cliff_hides_what_is_above_it() {
        let sees = view_from(-5.0, false);
        assert!(sees(-16.0) && sees(-8.0) && sees(-2.0));
        assert!(!sees(-18.0), "too far");
        assert!(!sees(6.0), "on the high ground");
    }

    #[test]
    fn who_stands_above_or_flies_sees_what_is_below() {
        let sees = view_from(1.5, false);
        assert!(sees(10.0) && sees(-8.0));
        assert!(!sees(-1.0), "at the foot of the cliff");
        let sees = view_from(-5.0, true);
        assert!(sees(6.0));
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
