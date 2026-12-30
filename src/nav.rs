//! Where ground bodies can go. Every cell knows how much room there is around it, so one grid
//! serves bodies of every size. Ways are searched with A* and then pulled tight.

use std::collections::{BinaryHeap, VecDeque};

use bevy::math::vec2;

use crate::*;

/// Spacing of the grid; the terrain uses the same cells.
pub(crate) const NAV_CELL_M: f32 = TERRAIN_CELL_M;
/// More room than this makes no difference.
const FAR_M: f32 = 3.0;
/// A body is routed as the smallest of these radii that covers it.
const BODY_SIZES: [f32; 3] = [0.4, 1.0, 1.25];
/// Ways keep this much more distance from walls where there is space.
const COMFORT_M: f32 = 0.7;
const DISCOMFORT_COST: f32 = 0.4;
/// Fewer connected cells than this are a hole between things and no place to be.
const HOLE_CELLS: usize = 40;
/// Who is in such a hole squeezes out where its middle has this much room, but rather where there
/// is more.
pub(crate) const SQUEEZE_M: f32 = 0.35;
const SQUEEZE_COST: f32 = 8.0;

type Cell = (i32, i32);

#[derive(Resource, Default)]
pub(crate) struct NavGrid {
    /// Counts the changes.
    pub(crate) version: u64,
    ground: Option<&'static TerrainSpec>,
    half: Vec2,
    width: i32,
    depth: i32,
    /// Distance from the middle of each cell to ground nobody can enter.
    terrain: Vec<f32>,
    /// The same with buildings and deposits. Bodies go by this.
    room: Vec<f32>,
    /// For each body size: cells with the same number are connected, 0 is too narrow or a hole.
    regions: [Vec<u16>; 3],
}

/// Memory of a search, kept so that it does not have to be cleared.
#[derive(Default)]
pub(crate) struct NavSearch {
    round: u32,
    seen: Vec<u32>,
    cost: Vec<f32>,
    before: Vec<u32>,
    open: BinaryHeap<(i64, Cell)>,
    /// Cells looked at since the caller reset it.
    pub(crate) effort: usize,
}

/// Where a way has to lead.
#[derive(Clone, Copy)]
pub(crate) struct Destination {
    pub(crate) target: Plot,
    /// It is enough to come this close to the outline. 0: exactly to its middle.
    pub(crate) within: f32,
}

#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Route {
    pub(crate) points: Vec<Vec3>,
    /// So many of the first points lead out of a hole. The body has to squeeze through.
    pub(crate) tight: usize,
}

impl Route {
    pub(crate) fn straight(to: Vec3) -> Self {
        Self {
            points: vec![to],
            tight: 0,
        }
    }
}

/// A rectangle of cells, some of which are open.
struct Patch {
    width: usize,
    is_open: Vec<bool>,
    /// So many were open in the beginning.
    count: usize,
}

impl Patch {
    fn new(low: Cell, high: Cell, is_open: impl Fn(Cell) -> bool) -> Self {
        let cells = (low.1..=high.1).flat_map(|z| (low.0..=high.0).map(move |x| (x, z)));
        let is_open = cells.map(is_open).collect::<Vec<_>>();
        Self {
            width: (high.0 - low.0 + 1) as usize,
            count: is_open.iter().filter(|is_open| **is_open).count(),
            is_open,
        }
    }

    /// Closes all open cells that are connected with this one. Says how many there were.
    fn flood_from(&mut self, start: usize) -> usize {
        let mut reached = 0;
        let mut next = vec![start];
        while let Some(cell) = next.pop() {
            if !std::mem::take(&mut self.is_open[cell]) {
                continue;
            }
            reached += 1;
            let column = cell % self.width;
            next.extend((column > 0).then(|| cell - 1));
            next.extend((column + 1 < self.width).then_some(cell + 1));
            next.extend(cell.checked_sub(self.width));
            next.extend(Some(cell + self.width).filter(|next| *next < self.is_open.len()));
        }
        reached
    }
}

fn size_class(radius: f32) -> usize {
    BODY_SIZES
        .iter()
        .position(|size| radius <= size + 1e-3)
        .unwrap_or(BODY_SIZES.len() - 1)
}

impl NavGrid {
    /// `bodies`: everything that stands for good.
    pub(crate) fn rebuild(&mut self, bounds: MapBounds, terrain: &TerrainField, bodies: &[Plot]) {
        let half = vec2(bounds.half_width, bounds.half_depth);
        let same = self
            .ground
            .is_some_and(|ground| std::ptr::eq(ground, terrain.spec()));
        if !same || half != self.half || self.terrain.is_empty() {
            self.ground = Some(terrain.spec());
            self.half = half;
            self.width = (half.x * 2.0 / NAV_CELL_M).ceil() as i32;
            self.depth = (half.y * 2.0 / NAV_CELL_M).ceil() as i32;
            self.terrain = self.measure_terrain(terrain);
        }
        self.room.clone_from(&self.terrain);
        for body in bodies {
            let reach = Vec3::new(body.extent(Vec2::X), 0.0, body.extent(Vec2::Y)) + FAR_M;
            let (low_x, low_z) = self.cell_of(body.at - reach);
            let (high_x, high_z) = self.cell_of(body.at + reach);
            for z in low_z..=high_z {
                for x in low_x..=high_x {
                    let gap = body.gap(self.cell_centre((x, z)));
                    let room = &mut self.room[(z * self.width + x) as usize];
                    *room = room.min(gap);
                }
            }
        }
        for (class, size) in BODY_SIZES.into_iter().enumerate() {
            self.regions[class] = self.find_regions(size);
        }
        self.version += 1;
    }

    fn measure_terrain(&self, terrain: &TerrainField) -> Vec<f32> {
        const REACH: i32 = (FAR_M / NAV_CELL_M) as i32;
        let outside = |x: i32, z: i32| x < 0 || z < 0 || x >= self.width || z >= self.depth;
        let blocked = |x: i32, z: i32| {
            outside(x, z) || (!terrain.is_empty() && !terrain.ground(x, z).is_passable())
        };
        let mut room = vec![FAR_M; (self.width * self.depth) as usize];
        for z in -1..=self.depth {
            for x in -1..=self.width {
                if !blocked(x, z) {
                    continue;
                }
                if !outside(x, z) {
                    room[(z * self.width + x) as usize] = 0.0;
                }
                let edge = [(1, 0), (-1, 0), (0, 1), (0, -1)];
                if edge.iter().all(|(dx, dz)| blocked(x + dx, z + dz)) {
                    continue;
                }
                for dz in -REACH..=REACH {
                    for dx in -REACH..=REACH {
                        if blocked(x + dx, z + dz) {
                            continue;
                        }
                        // From the middle of the free cell to the square of the blocked one.
                        let gap = vec2(dx.abs() as f32 - 0.5, dz.abs() as f32 - 0.5)
                            .max(Vec2::ZERO)
                            .length()
                            * NAV_CELL_M;
                        let room = &mut room[((z + dz) * self.width + x + dx) as usize];
                        *room = room.min(gap);
                    }
                }
            }
        }
        room
    }

    fn find_regions(&self, size: f32) -> Vec<u16> {
        const HOLE: u16 = u16::MAX;
        let mut regions = vec![0u16; self.room.len()];
        let mut count = 0;
        let mut open = VecDeque::new();
        let mut cells = Vec::new();
        for start in 0..self.room.len() {
            if regions[start] != 0 || self.room[start] < size {
                continue;
            }
            count += 1;
            regions[start] = count;
            open.push_back(start as i32);
            cells.clear();
            while let Some(index) = open.pop_front() {
                cells.push(index as usize);
                let (x, z) = (index % self.width, index / self.width);
                for (nx, nz) in [(x + 1, z), (x - 1, z), (x, z + 1), (x, z - 1)] {
                    if nx < 0 || nz < 0 || nx >= self.width || nz >= self.depth {
                        continue;
                    }
                    let next = (nz * self.width + nx) as usize;
                    if regions[next] == 0 && self.room[next] >= size {
                        regions[next] = count;
                        open.push_back(next as i32);
                    }
                }
            }
            if cells.len() < HOLE_CELLS {
                count -= 1;
                for cell in &cells {
                    regions[*cell] = HOLE;
                }
            }
        }
        for region in &mut regions {
            if *region == HOLE {
                *region = 0;
            }
        }
        regions
    }

    fn cell_of(&self, position: Vec3) -> Cell {
        let cell = ((position.xz() + self.half) / NAV_CELL_M).floor();
        (
            (cell.x as i32).clamp(0, self.width - 1),
            (cell.y as i32).clamp(0, self.depth - 1),
        )
    }

    fn cell_centre(&self, (x, z): Cell) -> Vec3 {
        let p = vec2(x as f32 + 0.5, z as f32 + 0.5) * NAV_CELL_M - self.half;
        Vec3::new(p.x, 0.0, p.y)
    }

    fn room_of(&self, (x, z): Cell) -> f32 {
        if x < 0 || z < 0 || x >= self.width || z >= self.depth {
            return 0.0;
        }
        self.room[(z * self.width + x) as usize]
    }

    fn region_of(&self, class: usize, (x, z): Cell) -> u16 {
        if x < 0 || z < 0 || x >= self.width || z >= self.depth {
            return 0;
        }
        self.regions[class][(z * self.width + x) as usize]
    }

    /// Distance from a place to the nearest thing in the way; not above 0 inside of it.
    pub(crate) fn room_at(&self, place: Vec2) -> f32 {
        if self.room.is_empty() {
            return FAR_M;
        }
        let p = (place + self.half) / NAV_CELL_M - 0.5;
        let cell = p.floor();
        let t = p - cell;
        let at = |dx: i32, dz: i32| self.room_of((cell.x as i32 + dx, cell.y as i32 + dz));
        let near = at(0, 0).lerp(at(1, 0), t.x);
        let far = at(0, 1).lerp(at(1, 1), t.x);
        near.lerp(far, t.y)
    }

    /// The direction in which there is more room.
    pub(crate) fn away_from_walls(&self, place: Vec2) -> Vec2 {
        const STEP: f32 = 0.2;
        let slope = |offset: Vec2| self.room_at(place + offset) - self.room_at(place - offset);
        vec2(slope(Vec2::X * STEP), slope(Vec2::Y * STEP)).normalize_or_zero()
    }

    /// Whether a body of this radius fits at a place.
    pub(crate) fn fits(&self, place: Vec3, radius: f32) -> bool {
        self.room.is_empty() || self.room_at(place.xz()) >= radius
    }

    /// Whether a body can go straight from one place to another. It may start in a tight spot.
    fn is_straight(&self, from: Vec3, to: Vec3, size: f32) -> bool {
        let length = xz_distance(from, to);
        let samples = (length / (NAV_CELL_M * 0.5)).ceil().max(1.0) as i32;
        let start = self.room_at(from.xz());
        (1..=samples).all(|i| {
            let t = i as f32 / samples as f32;
            let room = self.room_at(from.lerp(to, t).xz());
            room >= size || (t * length < 1.0 && room >= start)
        })
    }

    /// The nearest cell for which `accept` holds, searched in growing squares.
    fn nearest_cell(&self, cell: Cell, reach: i32, accept: impl Fn(Cell) -> bool) -> Option<Cell> {
        if accept(cell) {
            return Some(cell);
        }
        let mut best: Option<(i32, Cell)> = None;
        for ring in 1..=reach {
            if best.is_some_and(|(distance, _)| distance <= ring * ring) {
                break;
            }
            for i in -ring..=ring {
                for (dx, dz) in [(i, -ring), (i, ring), (-ring, i), (ring, i)] {
                    let candidate = (cell.0 + dx, cell.1 + dz);
                    let distance = dx * dx + dz * dz;
                    if best.is_none_or(|(least, _)| distance < least) && accept(candidate) {
                        best = Some((distance, candidate));
                    }
                }
            }
        }
        best.map(|(_, cell)| cell)
    }

    /// Whether a body fits at a place and gets there.
    pub(crate) fn can_reach(&self, from: Vec3, to: Vec3, radius: f32) -> bool {
        if self.room.is_empty() {
            return true;
        }
        let class = size_class(radius);
        let region = self.region_of(class, self.cell_of(to));
        let is_on_it = |cell: Cell| self.region_of(class, cell) != 0;
        region != 0
            && self.room_at(to.xz()) >= radius
            && self
                .nearest_cell(self.cell_of(from), 12, is_on_it)
                .is_some_and(|here| self.region_of(class, here) == region)
    }

    /// Whether something that is built there would shut one of these bodies off from most of the
    /// ground that it can reach now. A body is a place and a radius.
    pub(crate) fn would_wall_in(
        &self,
        plan: &Plot,
        bodies: impl IntoIterator<Item = (Vec3, f32)>,
    ) -> bool {
        if self.room.is_empty() {
            return false;
        }
        let mut bodies = bodies
            .into_iter()
            .filter_map(|(place, radius)| {
                let class = size_class(radius);
                let is_open = |cell: Cell| {
                    self.region_of(class, cell) != 0
                        && plan.gap(self.cell_centre(cell)) >= BODY_SIZES[class]
                };
                let cell = self.nearest_cell(self.cell_of(place), 2, is_open)?;
                Some((class, self.region_of(class, cell), cell))
            })
            .collect::<Vec<_>>();
        bodies.sort_unstable();
        bodies
            .chunk_by(|a, b| (a.0, a.1) == (b.0, b.1))
            .any(|group| {
                let (class, region, _) = group[0];
                let starts = group.iter().map(|(.., cell)| *cell);
                self.splits(plan, class, region, starts)
            })
    }

    /// Whether one of these cells of a region keeps less than half of it.
    fn splits(
        &self,
        plan: &Plot,
        class: usize,
        region: u16,
        mut starts: impl Iterator<Item = Cell>,
    ) -> bool {
        let reach = Vec3::new(plan.extent(Vec2::X), 0.0, plan.extent(Vec2::Y)) + FAR_M;
        let (low, high) = (self.cell_of(plan.at - reach), self.cell_of(plan.at + reach));
        let stays_open = |cell: Cell| {
            let is_near = (low.0..=high.0).contains(&cell.0) && (low.1..=high.1).contains(&cell.1);
            self.region_of(class, cell) == region
                && (!is_near || plan.gap(self.cell_centre(cell)) >= BODY_SIZES[class])
        };
        // What stays connected all around the building stays connected everywhere, and that is
        // quickly seen.
        let mut around = Patch::new(low, high, stays_open);
        let first = around.is_open.iter().position(|is_open| *is_open);
        if first.is_none_or(|first| around.flood_from(first) == around.count) {
            return false;
        }
        let mut whole = Patch::new((0, 0), (self.width - 1, self.depth - 1), stays_open);
        starts.any(|(x, z)| {
            // Nothing: from there others have come here, and they could reach enough.
            let reached = whole.flood_from((z * self.width + x) as usize);
            reached > 0 && reached * 2 < whole.count
        })
    }

    /// The nearest place to the wanted one where a body fits, that it can reach from `from`, and
    /// where it has elbow room among the `taken` ones.
    pub(crate) fn free_place(&self, from: Vec3, wanted: Plot, taken: &[Plot]) -> Vec3 {
        let place = wanted.at;
        if self.room.is_empty() {
            return place;
        }
        let radius = wanted.body.half_width();
        let class = size_class(radius);
        let clear = |at: Vec3| {
            taken.iter().all(|other| {
                let room = Plot { at, ..wanted }.room_to(other);
                room >= elbow_room(&wanted.body, &other.body) - 0.01
            })
        };
        let here = self.nearest_cell(self.cell_of(from), 12, |cell| {
            self.region_of(class, cell) != 0
        });
        let region = here.map(|cell| self.region_of(class, cell));
        let accept = |cell: Cell| {
            let found = self.region_of(class, cell);
            found != 0 && region.is_none_or(|region| region == found)
        };
        let cell = self.cell_of(place);
        if accept(cell) && self.room_at(place.xz()) >= radius && clear(place) {
            return place;
        }
        self.nearest_cell(cell, self.width.max(self.depth), |cell| {
            accept(cell) && clear(self.cell_centre(cell))
        })
        .map_or(place, |cell| self.cell_centre(cell).with_y(place.y))
    }

    /// The cells from the one where a body stands to the nearest place for a body of its size. Only
    /// its own one if that is a place already.
    fn way_out(&self, search: &mut NavSearch, from: Cell, class: usize) -> Option<Vec<Cell>> {
        let is_place = |cell: Cell| self.region_of(class, cell) != 0;
        let open = |cell: Cell| self.room_of(cell) >= SQUEEZE_M;
        let toll = |room: f32| 1.0 + SQUEEZE_COST * (BODY_SIZES[class] - room).max(0.0);
        let mut cells = self.search(search, from, open, |_| 0.0, is_place, toll)?;
        if is_place(*cells.last()?) {
            return Some(cells.split_off(usize::from(cells.len() > 1)));
        }
        // It stands inside of something.
        self.nearest_cell(from, 12, is_place).map(|cell| vec![cell])
    }

    /// The way of a body to a destination, or to the closest place it can reach. `others` are
    /// bodies to go round. None if it stands where it cannot get out.
    pub(crate) fn find_way(
        &self,
        search: &mut NavSearch,
        from: Vec3,
        to: Destination,
        radius: f32,
        others: &[Plot],
    ) -> Option<Route> {
        let place = to.target.at;
        if self.room.is_empty() {
            return Some(Route::straight(place));
        }
        let class = size_class(radius);
        let size = BODY_SIZES[class];
        if others.is_empty() && to.within <= 0.0 && self.is_straight(from, place, size) {
            return Some(Route::straight(place));
        }
        let mut cells = self.way_out(search, self.cell_of(from), class)?;
        let start = cells.pop()?;
        // So many cells of the way still belong to the hole.
        let out = cells.len();
        let region = self.region_of(class, start);
        let goal = self.cell_of(place);
        let near_enough = |cell: Cell| to.target.gap(self.cell_centre(cell)) <= to.within - 0.05;
        // Nobody who is near enough is further from the middle than this many cells.
        let span = (to.within + to.target.body.reach()) / NAV_CELL_M;
        let reach = span.ceil() as i32;
        let can_touch = to.within > 0.0
            && (-reach..=reach).any(|dz| {
                (-reach..=reach).any(|dx| {
                    let cell = (goal.0 + dx, goal.1 + dz);
                    self.region_of(class, cell) == region && near_enough(cell)
                })
            });
        let end = if can_touch {
            goal
        } else {
            self.nearest_cell(goal, self.width.max(self.depth), |cell| {
                self.region_of(class, cell) == region
            })?
        };
        let done = |cell: Cell| {
            if can_touch {
                near_enough(cell)
            } else {
                cell == end
            }
        };
        let left = |cell: Cell| {
            let (dx, dz) = ((cell.0 - end.0).abs() as f32, (cell.1 - end.1).abs() as f32);
            if can_touch {
                (dx.hypot(dz) - span).max(0.0)
            } else {
                dx.max(dz) + 0.414 * dx.min(dz)
            }
        };
        let open = |cell: Cell| {
            self.region_of(class, cell) == region
                && others
                    .iter()
                    .all(|other| other.gap(self.cell_centre(cell)) >= radius)
        };
        let toll = |room: f32| 1.0 + DISCOMFORT_COST * f32::from(room < size + COMFORT_M);
        cells.extend(self.search(search, start, open, left, done, toll)?);

        let points = cells
            .iter()
            .map(|cell| self.cell_centre(*cell))
            .collect::<Vec<_>>();
        let mut way: Vec<Vec3> = Vec::new();
        let mut tight = 0;
        let mut anchor = from;
        let mut i = 0;
        while i < points.len() {
            let clear = |point: Vec3| {
                self.is_straight(anchor, point, size)
                    && others
                        .iter()
                        .all(|other| other.gap_to_way(anchor, point) >= radius - 0.3)
            };
            let mut next = i;
            while next + 1 < points.len() && clear(points[next + 1]) {
                next += 1;
            }
            let squeezes = next <= out && !self.is_straight(anchor, points[next], size);
            anchor = points[next];
            way.push(anchor);
            if squeezes {
                tight = way.len();
            }
            i = next + 1;
        }
        // The exact place instead of the middle of its cell.
        if to.within <= 0.0
            && end == goal
            && self.room_at(place.xz()) >= radius
            && let Some(last) = way.last_mut()
        {
            *last = place;
        }
        Some(Route { points: way, tight })
    }

    /// `toll`: the price of a cell with so much room.
    fn search(
        &self,
        memory: &mut NavSearch,
        start: Cell,
        open: impl Fn(Cell) -> bool,
        left: impl Fn(Cell) -> f32,
        done: impl Fn(Cell) -> bool,
        toll: impl Fn(f32) -> f32,
    ) -> Option<Vec<Cell>> {
        let index = |cell: Cell| (cell.1 * self.width + cell.0) as usize;
        let key = |cost: f32| -((cost * 1024.0) as i64);
        if memory.seen.len() != self.room.len() {
            memory.seen = vec![0; self.room.len()];
            memory.cost = vec![0.0; self.room.len()];
            memory.before = vec![0; self.room.len()];
            memory.round = 0;
        }
        memory.round += 1;
        memory.open.clear();
        memory.seen[index(start)] = memory.round;
        memory.cost[index(start)] = 0.0;
        memory.before[index(start)] = u32::MAX;
        memory.open.push((key(left(start)), start));
        // The cell that came closest, for when bodies close off the rest.
        let mut best = (left(start), start);
        let mut reached = None;
        while let Some((priority, cell)) = memory.open.pop() {
            memory.effort += 1;
            let cost = memory.cost[index(cell)];
            let remaining = left(cell);
            if priority < key(cost + remaining) - 1 {
                continue;
            }
            if remaining < best.0 {
                best = (remaining, cell);
            }
            if done(cell) {
                reached = Some(cell);
                break;
            }
            for dz in -1..=1 {
                for dx in -1..=1 {
                    let next = (cell.0 + dx, cell.1 + dz);
                    if (dx, dz) == (0, 0)
                        || !open(next)
                        || (dx != 0
                            && dz != 0
                            && !(open((next.0, cell.1)) && open((cell.0, next.1))))
                    {
                        continue;
                    }
                    let length = if dx != 0 && dz != 0 { 1.414 } else { 1.0 };
                    let total = cost + length * toll(self.room[index(next)]);
                    let i = index(next);
                    if memory.seen[i] == memory.round && memory.cost[i] <= total {
                        continue;
                    }
                    memory.seen[i] = memory.round;
                    memory.cost[i] = total;
                    memory.before[i] = index(cell) as u32;
                    memory.open.push((key(total + left(next)), next));
                }
            }
        }
        let mut cells = vec![reached.unwrap_or(best.1)];
        let mut cursor = memory.before[index(cells[0])];
        while cursor != u32::MAX {
            cells.push((cursor as i32 % self.width, cursor as i32 / self.width));
            cursor = memory.before[cursor as usize];
        }
        cells.reverse();
        Some(cells)
    }

    /// Whether a body of this radius can get from one place to another.
    #[cfg(test)]
    pub(crate) fn connects(&self, from: Vec3, to: Vec3, radius: f32) -> bool {
        let class = size_class(radius);
        let region = self.region_of(class, self.cell_of(from));
        region != 0 && region == self.region_of(class, self.cell_of(to))
    }
}

/// Measures the grid anew when something that stands for good appears or disappears.
pub(crate) fn rebuild_nav_grid(
    bounds: Res<MapBounds>,
    terrain: Res<TerrainField>,
    mut grid: ResMut<NavGrid>,
    bodies: Query<
        (&Transform, &Footprint, Option<&Health>),
        (Or<(With<Structure>, With<ResourceNode>)>, Without<Unit>),
    >,
    added: Query<(), Or<(Added<Structure>, Added<ResourceNode>)>>,
    mut removed_structures: RemovedComponents<Structure>,
    mut removed_deposits: RemovedComponents<ResourceNode>,
) {
    let removed = removed_structures.read().count() + removed_deposits.read().count();
    let changed = terrain.is_changed() || bounds.is_changed() || !added.is_empty() || removed > 0;
    if grid.version > 0 && !changed {
        return;
    }
    let bodies = bodies
        .iter()
        .filter(|(_, _, health)| health.is_none_or(|health| health.current > 0.0))
        .map(|(transform, footprint, _)| footprint.plot(transform))
        .collect::<Vec<_>>();
    grid.rebuild(*bounds, &terrain, &bodies);
}

#[cfg(test)]
mod tests {
    use super::*;

    fn at(x: f32, z: f32) -> Vec3 {
        Vec3::new(x, 0.0, z)
    }

    fn plain(bodies: &[Plot]) -> NavGrid {
        let mut grid = NavGrid::default();
        grid.rebuild(
            MapBounds::from_size((40.0, 40.0)),
            &TerrainField::default(),
            bodies,
        );
        grid
    }

    fn square(x: f32, z: f32, half: f32, turn: f32) -> Plot {
        let def = registry::EntityDef {
            radius: half,
            ..*registry::entity("Barracks").unwrap()
        };
        let place =
            Transform::from_translation(at(x, z)).with_rotation(Quat::from_rotation_y(turn));
        Footprint::of(&def).plot(&place)
    }

    fn way(grid: &NavGrid, from: Vec3, to: Vec3, within: f32, radius: f32) -> Vec<Vec3> {
        way_to(grid, from, Plot::point(to), within, radius)
    }

    fn way_to(grid: &NavGrid, from: Vec3, target: Plot, within: f32, radius: f32) -> Vec<Vec3> {
        let to = Destination { target, within };
        let route = grid.find_way(&mut NavSearch::default(), from, to, radius, &[]);
        let route = route.expect("a way");
        assert_eq!(route.tight, 0, "there is room everywhere");
        route.points
    }

    fn assert_clear(grid: &NavGrid, from: Vec3, way: &[Vec3], radius: f32) {
        let mut previous = from;
        for point in way {
            for i in 0..=40 {
                let p = previous.lerp(*point, i as f32 / 40.0);
                assert!(grid.room_at(p.xz()) >= radius * 0.97, "{p} is too tight");
            }
            previous = *point;
        }
    }

    #[test]
    fn nothing_in_between_is_one_straight_leg() {
        let grid = plain(&[]);
        assert_eq!(
            way(&grid, at(-9.0, 0.0), at(9.0, 3.0), 0.0, 1.0),
            [at(9.0, 3.0)]
        );
    }

    #[test]
    fn a_way_leads_round_a_building_with_room_for_the_body() {
        for turn in [0.0, 0.35, 0.8] {
            let house = square(0.0, 0.0, 2.5, turn);
            let grid = plain(&[house]);
            for radius in [0.32, 0.98, 1.2] {
                let way = way(&grid, at(-9.0, 0.0), at(9.0, 0.0), 0.0, radius);
                assert!(way.len() > 1);
                assert_eq!(*way.last().unwrap(), at(9.0, 0.0));
                assert_clear(&grid, at(-9.0, 0.0), &way, radius);
                let mut before = at(-9.0, 0.0);
                for point in way {
                    assert!(
                        house.gap_to_way(before, point) > radius * 0.93,
                        "{turn} {radius}"
                    );
                    before = point;
                }
            }
        }
    }

    #[test]
    fn a_gap_lets_soldiers_through_but_not_tanks() {
        // A row of buildings from edge to edge with 1.6 m between two of them.
        let row = (-8..=8)
            .map(|i| Plot::disc(at(i as f32 * 2.4 + if i > 0 { 2.0 } else { 0.0 }, 0.0), 1.4))
            .collect::<Vec<_>>();
        let grid = plain(&row);
        let (south, north) = (at(2.2, 8.0), at(2.2, -8.0));
        assert!(grid.connects(south, north, 0.32));
        assert!(!grid.connects(south, north, 0.98));
        let soldier = way(&grid, south, north, 0.0, 0.32);
        assert_clear(&grid, south, &soldier, 0.32);
        let tank = way(&grid, south, north, 0.0, 0.98);
        assert_clear(&grid, south, &tank, 0.98);
        assert!(tank.last().unwrap().z > 0.0, "it stops on its own side");
    }

    #[test]
    fn a_way_leads_out_of_a_hole_between_buildings() {
        // Four buildings around a place. Beside the small one there is a narrow gap.
        let walls = [
            square(-4.4, 0.0, 2.5, 0.0),
            square(0.0, -4.4, 2.5, 0.0),
            square(0.0, 4.4, 2.5, 0.0),
            square(4.5, 0.0, 1.0, 0.0),
        ];
        let grid = plain(&walls);
        let goal = at(14.0, 1.0);
        assert!(grid.fits(at(0.0, 0.0), 0.95));
        assert!(
            !grid.connects(at(0.0, 0.0), goal, 0.95),
            "a hole is no place"
        );
        let to = Destination {
            target: Plot::point(goal),
            within: 0.0,
        };
        let route = grid.find_way(&mut NavSearch::default(), at(0.0, 0.0), to, 0.95, &[]);
        let Route { points, tight } = route.expect("a way");
        assert_eq!(*points.last().unwrap(), goal);
        assert!(tight > 0 && tight < points.len());
        assert_clear(&grid, points[tight], &points[tight + 1..], 0.95);
        let mut before = at(0.0, 0.0);
        for point in &points[..tight] {
            let room = walls.iter().map(|wall| wall.gap_to_way(before, *point));
            assert!(room.fold(f32::MAX, f32::min) > 0.3, "through a wall");
            before = *point;
        }
    }

    #[test]
    fn whoever_loses_the_last_way_out_is_walled_in() {
        // A yard of 9 m that is open to the south.
        let walls = [
            square(-7.0, 0.0, 2.5, 0.0),
            square(-7.0, -5.0, 2.5, 0.0),
            square(-2.0, -7.0, 2.5, 0.0),
            square(3.0, -7.0, 2.5, 0.0),
            square(7.0, -5.0, 2.5, 0.0),
            square(7.0, 0.0, 2.5, 0.0),
        ];
        let grid = plain(&walls);
        let inside = at(0.0, -3.3);
        let (tank, soldier) = ((inside, 0.98), (inside, 0.32));
        let outside = (at(0.0, 14.0), 0.98);
        // The gaps on both sides of it are 1.5 m wide.
        let door = square(0.0, 1.0, 3.0, 0.0);
        assert!(grid.would_wall_in(&door, [outside, tank]));
        assert!(!grid.would_wall_in(&door, [outside, soldier]));
        // Here one can go round it.
        let before_the_yard = square(0.0, 8.0, 3.0, 0.0);
        assert!(!grid.would_wall_in(&before_the_yard, [outside, tank, soldier]));
        // Who is shut in already is not the fault of the next building.
        let shut = plain(&[&walls[..], &[door]].concat());
        assert!(!shut.would_wall_in(&square(14.0, 14.0, 2.5, 0.0), [tank]));
    }

    #[test]
    fn a_way_to_a_building_ends_next_to_it() {
        let house = square(0.0, 0.0, 2.0, 0.35);
        let grid = plain(&[house, square(5.0, 0.0, 1.5, 0.0)]);
        let end = *way_to(&grid, at(12.0, 0.0), house, 1.55, 0.95)
            .last()
            .unwrap();
        assert!(house.gap(end) <= 1.55, "{end}");
        assert!(grid.fits(end, 0.95));
    }

    #[test]
    fn a_place_inside_a_building_is_moved_out_and_away_from_taken_ones() {
        let grid = plain(&[square(0.0, 0.0, 2.0, 0.0)]);
        let wanted = Plot::disc(Vec3::ZERO, 0.9);
        let first = grid.free_place(at(9.0, 0.0), wanted, &[]);
        let taken = [Plot::disc(first, 0.9)];
        let second = grid.free_place(at(9.0, 0.0), wanted, &taken);
        assert!(grid.fits(first, 0.9) && grid.fits(second, 0.9));
        assert!(xz_distance(first, second) >= 1.79);
    }
}
