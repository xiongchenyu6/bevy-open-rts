//! Fog of war: what the viewing player sees now, has seen before, and has never seen.

use std::{f32::consts::TAU, ops::Range};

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
        if self.is_high || field.is_empty() {
            return disc(bounds, self.at, self.reach);
        }
        let mut cells = Vec::new();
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
        for cell in &cells {
            marks[*cell as usize] = false;
        }
        cells
    }
}

/// The ground is seen if something of this height on it would be.
const SEEN_ABOVE_M: f32 = 0.25;

/// What somebody saw when it was last worked out.
struct View {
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
/// So many look around anew at one time, those first who have moved the furthest.
const LOOKS_AT_ONCE: usize = 12;
const FOG_GLIDE_PER_SECOND: f32 = 7.0;
/// The soft border between two cells reaches this many cells far.
const SOFT_CELLS: usize = 2;

/// What the viewing player has seen of the map.
#[derive(Resource)]
pub(crate) struct FogOfWar {
    explored: Vec<bool>,
    views: HashMap<Entity, View>,
    /// How many look into each cell.
    lookers: Vec<u16>,
    /// Nothing is hidden from who only watches.
    is_open: bool,
    /// Seen now and seen before, 0..=1, with a soft border.
    facts: Vec<Vec2>,
    /// The same as it is drawn. Glides after the facts.
    shown: Vec<Vec2>,
    /// Rows of cells in which something has changed since the last picture.
    changed: Range<usize>,
    /// Rows in which the picture has not arrived at the facts.
    gliding: Range<usize>,
    since_redraw: f32,
    /// Counts the pictures that differ from the one before.
    pub(crate) pictures: u32,
}

impl Default for FogOfWar {
    fn default() -> Self {
        const CELLS: usize = FOG_TEXELS * FOG_TEXELS;
        Self {
            explored: vec![false; CELLS],
            views: HashMap::default(),
            lookers: vec![0; CELLS],
            is_open: false,
            facts: vec![Vec2::ZERO; CELLS],
            shown: vec![Vec2::ZERO; CELLS],
            changed: 0..0,
            gliding: 0..FOG_TEXELS,
            since_redraw: FOG_REDRAW_SECONDS,
            pictures: 0,
        }
    }
}

/// The smallest range that holds both.
fn joined(a: Range<usize>, b: Range<usize>) -> Range<usize> {
    if a.is_empty() {
        b
    } else if b.is_empty() {
        a
    } else {
        a.start.min(b.start)..a.end.max(b.end)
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

    pub(crate) fn explored(&self) -> &[bool] {
        &self.explored
    }

    /// What was seen in a match that goes on now.
    pub(crate) fn remember(&mut self, explored: Vec<bool>) {
        self.explored = explored;
        self.changed = 0..FOG_TEXELS;
    }

    pub(crate) fn is_explored(&self, place: Vec3, bounds: MapBounds) -> bool {
        self.explored[Self::cell(place, bounds)] || self.is_seen(place, bounds)
    }

    /// What has been seen now and before as it is drawn, 0..=1: a row of cells, at a share of the
    /// way over the map.
    pub(crate) fn shown_row(&self, share: f32) -> &[Vec2] {
        let row = ((share * FOG_TEXELS as f32) as usize).min(FOG_TEXELS - 1);
        &self.shown[row * FOG_TEXELS..(row + 1) * FOG_TEXELS]
    }

    /// The picture shows everything that is known.
    #[cfg(test)]
    pub(crate) fn is_finished(&self) -> bool {
        self.changed.is_empty() && self.gliding.is_empty()
    }

    /// Whether the player sees the place now.
    pub(crate) fn is_seen(&self, place: Vec3, bounds: MapBounds) -> bool {
        self.shown[Self::cell(place, bounds)].x > 0.5
    }

    /// Somebody looks around anew, or no more.
    fn turn_eye(&mut self, who: Entity, view: Option<View>) {
        let mut rows = std::mem::take(&mut self.changed);
        let mut flipped = |cell: usize| {
            let row = cell / FOG_TEXELS;
            rows = joined(rows.clone(), row..row + 1);
        };
        for cell in view.iter().flat_map(|view| &view.cells) {
            let cell = *cell as usize;
            if self.lookers[cell] == 0 {
                flipped(cell);
            }
            self.lookers[cell] += 1;
            self.explored[cell] = true;
        }
        let before = match view {
            Some(view) => self.views.insert(who, view),
            None => self.views.remove(&who),
        };
        for cell in before.iter().flat_map(|view| &view.cells) {
            let cell = *cell as usize;
            self.lookers[cell] -= 1;
            if self.lookers[cell] == 0 {
                flipped(cell);
            }
        }
        self.changed = rows;
    }

    fn forget_views(&mut self) {
        self.views.clear();
        self.lookers.fill(0);
        self.changed = 0..FOG_TEXELS;
    }

    /// Works these rows of the facts out anew.
    fn soften(&mut self, rows: Range<usize>) {
        let weigh = |a: Vec2, b: Vec2, c: Vec2, d: Vec2, e: Vec2| {
            (a + e) * 0.0625 + (b + d) * 0.25 + c * 0.375
        };
        let first = rows.start.saturating_sub(SOFT_CELLS);
        let last = (rows.end + SOFT_CELLS).min(FOG_TEXELS) - 1;
        // From west to east, with the outermost cells repeated beyond the edge of the map.
        let mut across = Vec::with_capacity((last + 1 - first) * FOG_TEXELS);
        let mut line = [Vec2::ZERO; FOG_TEXELS + 2 * SOFT_CELLS];
        for row in first..=last {
            let cells = row * FOG_TEXELS..(row + 1) * FOG_TEXELS;
            let lookers = &self.lookers[cells.clone()];
            for ((soft, lookers), explored) in line[SOFT_CELLS..]
                .iter_mut()
                .zip(lookers)
                .zip(&self.explored[cells])
            {
                *soft = Vec2::new(
                    f32::from(self.is_open || *lookers > 0),
                    f32::from(self.is_open || *explored),
                );
            }
            let (west, east) = (line[SOFT_CELLS], line[FOG_TEXELS + SOFT_CELLS - 1]);
            line[..SOFT_CELLS].fill(west);
            line[FOG_TEXELS + SOFT_CELLS..].fill(east);
            across.extend(
                line.windows(5)
                    .map(|near| weigh(near[0], near[1], near[2], near[3], near[4])),
            );
        }
        // From north to south.
        for row in rows {
            let near = |step: usize| {
                let row = (row + step).saturating_sub(SOFT_CELLS).clamp(first, last) - first;
                &across[row * FOG_TEXELS..(row + 1) * FOG_TEXELS]
            };
            let [a, b, c, d, e] = [near(0), near(1), near(2), near(3), near(4)];
            let facts = &mut self.facts[row * FOG_TEXELS..(row + 1) * FOG_TEXELS];
            for (x, fact) in facts.iter_mut().enumerate() {
                *fact = weigh(a[x], b[x], c[x], d[x], e[x]);
            }
        }
    }

    /// Moves the picture towards the facts. Returns the rows that have changed.
    fn redraw(&mut self, seconds: f32) -> Range<usize> {
        let changed = std::mem::take(&mut self.changed);
        if !changed.is_empty() {
            let rows = changed.start.saturating_sub(SOFT_CELLS)
                ..(changed.end + SOFT_CELLS).min(FOG_TEXELS);
            self.soften(rows.clone());
            self.gliding = joined(self.gliding.clone(), rows);
        }
        let rows = self.gliding.clone();
        let cells = rows.start * FOG_TEXELS..rows.end * FOG_TEXELS;
        let t = 1.0 - (-FOG_GLIDE_PER_SECOND * seconds).exp();
        let mut furthest = Vec2::ZERO;
        for (shown, fact) in self.shown[cells.clone()].iter_mut().zip(&self.facts[cells]) {
            let way = *fact - *shown;
            *shown += way * t;
            furthest = furthest.max(way.abs());
        }
        // Less than one step between two shades.
        if furthest.max_element() < 1.0 / 255.0 {
            self.gliding = 0..0;
        }
        if !rows.is_empty() {
            self.pictures += 1;
        }
        rows
    }
}

pub(crate) fn initial_visibility_state(team: Team, visible_team: Team) -> VisibilityState {
    VisibilityState {
        visible: team == visible_team,
    }
}

/// Remembers what the viewing player and allies see now and draws it into the fog picture that
/// every world material reads (red: seen now, green: seen before). The picture is finished also while
/// the battle stands still.
#[allow(clippy::too_many_arguments)]
pub(crate) fn update_fog_of_war(
    time: Res<Time<Real>>,
    visible_player: Res<VisiblePlayer>,
    relations: Res<TeamRelations>,
    bounds: Res<MapBounds>,
    field: Res<TerrainField>,
    mut fog: ResMut<FogOfWar>,
    mut marks: Local<Vec<bool>>,
    eyes: Query<(Entity, EyeItem, &VisibilityState)>,
    shared: Option<Res<WorldShared>>,
    images: Option<ResMut<Assets<Image>>>,
) {
    if field.is_changed() || bounds.is_changed() {
        fog.forget_views();
    }
    fog.since_redraw += time.delta_secs();
    if fog.since_redraw < FOG_REDRAW_SECONDS {
        return;
    }
    let elapsed = std::mem::take(&mut fog.since_redraw);
    let is_open = visible_player.all_players_visible();
    if fog.is_open != is_open {
        fog.is_open = is_open;
        fog.changed = 0..FOG_TEXELS;
    }
    let mut restless = Vec::new();
    for (entity, eye, state) in &eyes {
        let eye = Eye::of(eye);
        if !state.visible || !relations.are_allied(visible_player.team, eye.team) {
            continue;
        }
        let moved = fog.views.get_mut(&entity).map_or(f32::INFINITY, |view| {
            view.is_used = true;
            if view.eye.reach == eye.reach {
                view.eye.at.distance(eye.at)
            } else {
                f32::INFINITY
            }
        });
        if moved >= LOOK_AGAIN_M {
            restless.push((moved, entity, eye));
        }
    }
    restless.sort_by(|a, b| b.0.total_cmp(&a.0));
    marks.resize(FOG_TEXELS * FOG_TEXELS, false);
    for (_, entity, eye) in restless.into_iter().take(LOOKS_AT_ONCE) {
        let view = View {
            eye,
            cells: eye.view(*bounds, &field, &mut marks),
            is_used: true,
        };
        fog.turn_eye(entity, Some(view));
    }
    let gone = fog
        .views
        .iter_mut()
        .filter_map(|(entity, view)| (!std::mem::take(&mut view.is_used)).then_some(*entity))
        .collect::<Vec<_>>();
    for entity in gone {
        fog.turn_eye(entity, None);
    }

    let (Some(shared), Some(mut images)) = (shared, images) else {
        return;
    };
    let rows = fog.redraw(elapsed);
    if rows.is_empty() {
        return;
    }
    let Some(mut image) = images.get_mut(&shared.fog) else {
        return;
    };
    let Some(pixels) = image.data.as_mut() else {
        return;
    };
    let cells = rows.start * FOG_TEXELS..rows.end * FOG_TEXELS;
    for (pixel, shown) in pixels[2 * cells.start..2 * cells.end]
        .chunks_exact_mut(2)
        .zip(&fog.shown[cells])
    {
        pixel[0] = (shown.x * 255.0 + 0.5) as u8;
        pixel[1] = (shown.y * 255.0 + 0.5) as u8;
    }
}

/// The cells around a place.
fn disc(bounds: MapBounds, centre: Vec3, radius: f32) -> Vec<u32> {
    let half = Vec2::new(bounds.half_width, bounds.half_depth);
    let per_metre = FOG_TEXELS as f32 / (2.0 * half);
    let c = (centre.xz() + half) * per_metre;
    let r = radius * per_metre;
    let last = Vec2::splat(FOG_TEXELS as f32 - 1.0);
    let low = (c - r).floor().clamp(Vec2::ZERO, last).as_uvec2();
    let high = (c + r).ceil().clamp(Vec2::ZERO, last).as_uvec2();
    (low.y..=high.y)
        .flat_map(|y| (low.x..=high.x).map(move |x| (x, y)))
        .filter(|(x, y)| {
            let d = (Vec2::new(*x as f32 + 0.5, *y as f32 + 0.5) - c) / r;
            d.length_squared() <= 1.0
        })
        .map(|(x, y)| y * FOG_TEXELS as u32 + x)
        .collect()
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
        let centre = Vec3::new(20.0, 0.0, -10.0);
        let cells = disc(bounds, centre, 9.0)
            .into_iter()
            .collect::<std::collections::HashSet<_>>();
        for i in 0..FOG_TEXELS * FOG_TEXELS {
            let at = Vec3::new(
                ((i % FOG_TEXELS) as f32 + 0.5) / FOG_TEXELS as f32 * 100.0 - 50.0,
                0.0,
                ((i / FOG_TEXELS) as f32 + 0.5) / FOG_TEXELS as f32 * 60.0 - 30.0,
            );
            let is_near = at.distance(centre) <= 9.0;
            assert_eq!(cells.contains(&(i as u32)), is_near, "{at}");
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
        let mut fog = FogOfWar::default();
        fog.remember(
            (0..FOG_TEXELS * FOG_TEXELS)
                .map(|i| i % FOG_TEXELS < 100)
                .collect(),
        );
        fog.soften(0..FOG_TEXELS);
        let row = &fog.facts[50 * FOG_TEXELS..51 * FOG_TEXELS];
        assert_eq!((row[90].y, row[110].y), (1.0, 0.0));
        assert!(row.windows(2).all(|pair| pair[0].y >= pair[1].y));
        assert!(row[99].y > 0.5 && row[99].y < 1.0 && row[100].y > 0.0 && row[100].y < 0.5);
        assert!(row.iter().all(|fact| fact.x == 0.0), "nobody looks");
    }

    /// A field of cells that somebody looks into.
    fn view_of(columns: Range<usize>, rows: Range<usize>) -> Option<View> {
        let cells = rows
            .flat_map(|row| columns.clone().map(move |x| (row * FOG_TEXELS + x) as u32))
            .collect();
        Some(View {
            eye: Eye {
                team: Team::Player(0),
                at: Vec3::ZERO,
                reach: 1.0,
                is_high: true,
            },
            cells,
            is_used: true,
        })
    }

    #[test]
    fn what_changes_in_a_few_rows_gives_the_same_picture_as_everything_anew() {
        let mut world = World::new();
        let [first, second] = [world.spawn_empty().id(), world.spawn_empty().id()];
        let mut fog = FogOfWar::default();
        for (who, view) in [
            (first, view_of(20..60, 0..30)),
            (second, view_of(50..90, 10..50)),
            (first, view_of(200..256, 220..256)),
            (second, view_of(52..92, 14..54)),
            (first, None),
        ] {
            fog.turn_eye(who, view);
            fog.redraw(0.05);
        }
        let step_by_step = fog.facts.clone();
        fog.soften(0..FOG_TEXELS);
        assert_eq!(step_by_step, fog.facts);
        let at = |x: usize, row: usize| fog.facts[row * FOG_TEXELS + x];
        assert_eq!(at(70, 30), Vec2::ONE);
        assert_eq!(at(30, 10), Vec2::Y, "seen before");
        assert_eq!(at(230, 240), Vec2::Y, "nobody looks there any more");
        assert_eq!(at(150, 100), Vec2::ZERO);
    }

    #[test]
    fn the_picture_rests_when_nobody_moves() {
        let mut world = World::new();
        let mut fog = FogOfWar::default();
        fog.turn_eye(world.spawn_empty().id(), view_of(20..60, 100..130));
        assert_eq!(
            fog.redraw(0.05),
            0..FOG_TEXELS,
            "the first picture is whole"
        );
        let drawn = (0..60).filter(|_| !fog.redraw(0.05).is_empty()).count();
        assert!((10..30).contains(&drawn), "{drawn} pictures until it rests");
        assert!((fog.shown[110 * FOG_TEXELS + 40] - Vec2::ONE).length() < 0.01);
        fog.turn_eye(world.spawn_empty().id(), view_of(30..70, 100..130));
        assert_eq!(fog.redraw(0.05), 98..132, "only where something is new");
    }
}
