//! Skirmish map catalogue, map bounds and map choice.

use crate::*;

mod catalog;
#[cfg(test)]
mod tests;
pub(crate) use catalog::SKIRMISH_MAPS;

/// A neutral building that can be captured.
#[derive(Clone, Copy)]
pub(crate) struct NeutralTechSpec {
    pub(crate) id: &'static str,
    pub(crate) position: (f32, f32),
}

/// Positions are metres from the north-west corner of the map.
#[derive(Clone, Copy)]
pub(crate) struct SkirmishMapDef {
    pub(crate) id: &'static str,
    pub(crate) name: &'static str,
    pub(crate) players: usize,
    pub(crate) size: (f32, f32),
    pub(crate) spawn_points: &'static [(f32, f32)],
    pub(crate) resources: &'static [ResourceSpec],
    pub(crate) neutral_tech: &'static [NeutralTechSpec],
    pub(crate) supply_crates: &'static [SupplyCrateSpec],
    pub(crate) terrain: &'static TerrainSpec,
}

#[derive(Resource, Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct SelectedSkirmishMap {
    pub(crate) id: &'static str,
}

impl Default for SelectedSkirmishMap {
    fn default() -> Self {
        Self {
            id: SKIRMISH_MAPS[0].id,
        }
    }
}

impl SelectedSkirmishMap {
    pub(crate) fn definition(self) -> &'static SkirmishMapDef {
        skirmish_map(self.id).unwrap_or(&SKIRMISH_MAPS[0])
    }
}

pub(crate) fn random_map_label() -> &'static str {
    t("随机地图", "Random Map")
}

pub(crate) fn localized_skirmish_map_name(map: &SkirmishMapDef) -> &'static str {
    match map.id {
        "dust_basin" => t("沙尘盆地", "Dust Basin"),
        "four_corners" => t("四角战场", "Four Corners"),
        "tech_divide" => t("科技分界线", "Tech Divide"),
        "caldera" => t("火山口", "Caldera"),
        "canyon_pass" => t("峡谷通道", "Canyon Pass"),
        "highland_bastion" => t("高地要塞", "Highland Bastion"),
        "crossfire" => t("交叉火线", "Crossfire"),
        "ring_valley" => t("环形谷地", "Ring Valley"),
        _ => map.name,
    }
}

pub(crate) fn is_random_map_index(index: usize) -> bool {
    index == random_map_index()
}

/// A map with room for everybody, chosen by `seed`.
pub(crate) fn random_map_for_required_slots(
    required_player_slots: usize,
    seed: u32,
) -> &'static SkirmishMapDef {
    let fitting = SKIRMISH_MAPS
        .iter()
        .filter(|map| map.players >= required_player_slots.max(2))
        .collect::<Vec<_>>();
    if fitting.is_empty() {
        return largest_skirmish_map();
    }
    fitting[seed as usize % fitting.len()]
}

pub(crate) fn largest_skirmish_map() -> &'static SkirmishMapDef {
    SKIRMISH_MAPS
        .iter()
        .max_by_key(|map| map.players)
        .unwrap_or(&SKIRMISH_MAPS[0])
}

#[derive(Resource, Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct RandomMapCursor(pub(crate) u32);

impl Default for RandomMapCursor {
    fn default() -> Self {
        Self(0x4f1b_2c3d)
    }
}

impl RandomMapCursor {
    pub(crate) fn next_seed(&mut self) -> u32 {
        self.0 = self.0.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
        self.0
    }
}

#[derive(Resource, Clone, Copy, Debug, PartialEq)]
pub(crate) struct MapBounds {
    pub(crate) half_width: f32,
    pub(crate) half_depth: f32,
}

impl Default for MapBounds {
    fn default() -> Self {
        Self {
            half_width: MAP_HALF_EXTENT,
            half_depth: MAP_HALF_EXTENT,
        }
    }
}

impl MapBounds {
    pub(crate) fn from_size(size: (f32, f32)) -> Self {
        Self {
            half_width: size.0 * 0.5,
            half_depth: size.1 * 0.5,
        }
    }

    pub(crate) fn from_map(map: &SkirmishMapDef) -> Self {
        Self::from_size(map.size)
    }

    pub(crate) fn contains_ground_point(self, point: Vec3) -> bool {
        point.x >= -self.half_width
            && point.x <= self.half_width
            && point.z >= -self.half_depth
            && point.z <= self.half_depth
    }

    pub(crate) fn clamp_ground_point(self, point: Vec3, margin: f32) -> Vec3 {
        let half_width = (self.half_width - margin).max(0.0);
        let half_depth = (self.half_depth - margin).max(0.0);
        Vec3::new(
            point.x.clamp(-half_width, half_width),
            point.y,
            point.z.clamp(-half_depth, half_depth),
        )
    }

    pub(crate) fn minimap_local_position(self, world: Vec3) -> Vec2 {
        let rect = self.minimap_content_rect();
        let x = ((world.x + self.half_width) / (self.half_width * 2.0)).clamp(0.0, 1.0);
        let z = ((world.z + self.half_depth) / (self.half_depth * 2.0)).clamp(0.0, 1.0);
        // Minimap top = world -Z, matching the view convention (screen-up = -Z,
        // same as the edge-pan / WASD fixes). Previously top mapped to +Z, so the
        // minimap was inverted vs the world and clicks moved the camera the wrong way.
        Vec2::new(rect.left + x * rect.width, rect.top + z * rect.height)
    }

    pub(crate) fn minimap_world_position(self, local: Vec2) -> Vec3 {
        let rect = self.minimap_content_rect();
        let x = ((local.x - rect.left) / rect.width).clamp(0.0, 1.0);
        let z = ((local.y - rect.top) / rect.height).clamp(0.0, 1.0);
        Vec3::new(
            x * self.half_width * 2.0 - self.half_width,
            0.0,
            z * self.half_depth * 2.0 - self.half_depth,
        )
    }

    pub(crate) fn minimap_world_position_checked(self, local: Vec2) -> Option<Vec3> {
        let rect = self.minimap_content_rect();
        (local.x >= rect.left
            && local.x <= rect.left + rect.width
            && local.y >= rect.top
            && local.y <= rect.top + rect.height)
            .then(|| self.minimap_world_position(local))
    }

    pub(crate) fn minimap_content_rect(self) -> MinimapContentRect {
        let map_width = (self.half_width * 2.0).max(1.0);
        let map_height = (self.half_depth * 2.0).max(1.0);
        let scale = (MINIMAP_SIZE_PX / map_width).min(MINIMAP_SIZE_PX / map_height);
        let width = map_width * scale;
        let height = map_height * scale;
        MinimapContentRect {
            left: (MINIMAP_SIZE_PX - width) * 0.5,
            top: (MINIMAP_SIZE_PX - height) * 0.5,
            width,
            height,
        }
    }
}

/// Marks a free-standing obstacle that is neither a building nor a resource.
#[derive(Component)]
pub(crate) struct TerrainWall;

pub(crate) fn skirmish_map(id: &str) -> Option<&'static SkirmishMapDef> {
    SKIRMISH_MAPS.iter().find(|map| map.id == id)
}

pub(crate) fn map_local_to_world(map: &SkirmishMapDef, point: (f32, f32)) -> Vec3 {
    Vec3::new(point.0 - map.size.0 * 0.5, 0.0, point.1 - map.size.1 * 0.5)
}

pub(crate) fn team_start_position(map: &SkirmishMapDef, team: Team) -> Vec3 {
    let spawn_index = team.economy_index().unwrap_or(0);
    team_start_position_for_spawn_slot(map, spawn_index)
}

pub(crate) fn team_start_position_for_spawn_slot(map: &SkirmishMapDef, spawn_index: usize) -> Vec3 {
    map.spawn_points
        .get(spawn_index)
        .copied()
        .map(|spawn_point| map_local_to_world(map, spawn_point))
        .unwrap_or_else(|| fallback_team_start_position_for_spawn_slot(map, spawn_index))
}
