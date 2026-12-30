//! The signs of the interface and the pictures of units, buildings and maps, and where they lie on
//! their sheets. `tools/art/glyphs.py` draws a sign for each name of [`Glyph`] in this order,
//! `tools/art/cameos.py` a picture for each model, and `shot above` one for each map.

use std::sync::LazyLock;

use super::*;

const GLYPH_PX: f32 = 96.0;
const GLYPHS_IN_A_ROW: usize = 12;
const CAMEO_PX: f32 = 160.0;
const CAMEOS_IN_A_ROW: usize = 10;
const MAP_PX: f32 = 512.0;
const MAPS_IN_A_ROW: usize = 4;

/// The cell with this number on a sheet.
fn cell(index: usize, in_a_row: usize, side: f32) -> Rect {
    let corner = Vec2::new((index % in_a_row) as f32, (index / in_a_row) as f32) * side;
    Rect::from_corners(corner, corner + side)
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
#[repr(u8)]
pub(crate) enum Glyph {
    // Stores and numbers.
    Ore,
    Crystal,
    Energy,
    Army,
    Clock,
    Damage,
    Reach,
    Speed,
    Health,
    // Orders.
    AttackMove,
    Stop,
    Hold,
    Patrol,
    Scatter,
    Repair,
    Sell,
    Rally,
    Build,
    Defences,
    Cancel,
    Turn,
    Confirm,
    Back,
    // The player's help.
    IdleWorker,
    SelectArmy,
    Frame,
    // Powers.
    RepairSwarm,
    Emp,
    OrbitalStrike,
    WarDrums,
    DoomRocket,
    ShieldSurge,
    RiftStorm,
    RadarSweep,
    Paradrop,
    // The match.
    Menu,
    Pause,
    Play,
    Faster,
    Objective,
    Alarm,
    Good,
    RadarOff,
    // Menus.
    Skirmish,
    Campaign,
    Online,
    Options,
    Credits,
    Quit,
    Save,
    Load,
    Restart,
    Person,
    Computer,
    Plus,
    Minus,
    Lock,
    Refresh,
    Host,
    Check,
    Sound,
    Music,
    Voice,
    Language,
    Display,
    Camera,
    Size,
    Shake,
    Left,
    Right,
    Star,
    Eye,
    Keys,
    // The factions.
    EmblemAlliance,
    EmblemDemon,
    EmblemChaos,
}

impl Glyph {
    pub(super) fn place(self) -> Rect {
        cell(self as usize, GLYPHS_IN_A_ROW, GLYPH_PX)
    }
}

/// A sign in one colour.
#[derive(Component, Clone, Copy, Debug, PartialEq)]
pub(crate) struct GlyphIcon {
    pub(crate) glyph: Glyph,
    pub(crate) colour: Color,
}

pub(crate) fn glyph_of(glyph: Glyph, size: f32, colour: Color) -> impl Bundle {
    let node = Node {
        width: Val::Px(size),
        height: Val::Px(size),
        flex_shrink: 0.0,
        ..default()
    };
    (node, GlyphIcon { glyph, colour })
}

/// Portraits of ore and crystal.
pub(crate) const DEPOSITS: [&str; 2] = ["ne_ore_1", "ne_crystal_1"];

/// Where the picture of a model lies on the sheet: they are sorted by name.
pub(super) fn cameo_place(model: &str) -> Rect {
    static NAMES: LazyLock<Vec<&str>> = LazyLock::new(|| {
        let factions = SkirmishFaction::ALL.map(Some).into_iter().chain([None]);
        let mut names = factions
            .flat_map(registry::models_of)
            .chain(DEPOSITS)
            .collect::<Vec<_>>();
        names.sort_unstable();
        names
    });
    let index = NAMES.binary_search(&model).unwrap_or(0);
    cell(index, CAMEOS_IN_A_ROW, CAMEO_PX)
}

/// Where the picture of a map lies on the sheet: they have the order of [`SKIRMISH_MAPS`].
pub(super) fn map_place(map: Id) -> Rect {
    let index = SKIRMISH_MAPS.iter().position(|other| other.id == map);
    cell(index.unwrap_or(0), MAPS_IN_A_ROW, MAP_PX)
}

#[cfg(test)]
mod tests {
    use bevy::{
        asset::RenderAssetUsages,
        image::{CompressedImageFormats, ImageSampler, ImageType},
    };

    use super::*;

    #[test]
    fn every_map_has_its_picture_on_the_sheet() {
        let bytes = std::fs::read("assets/ui/maps.jpg").unwrap();
        let sheet = Image::from_buffer(
            &bytes,
            ImageType::Extension("jpg"),
            CompressedImageFormats::NONE,
            true,
            ImageSampler::Default,
            RenderAssetUsages::default(),
        );
        let sheet = Rect::from_corners(Vec2::ZERO, sheet.unwrap().size_f32());
        let rows = SKIRMISH_MAPS.len().div_ceil(MAPS_IN_A_ROW) as f32;
        assert_eq!(sheet.max, Vec2::new(MAPS_IN_A_ROW as f32, rows) * MAP_PX);
        for map in SKIRMISH_MAPS.iter() {
            assert!(sheet.contains(map_place(map.id).max), "{}", map.id);
        }
    }
}
