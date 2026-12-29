//! The signs of the interface and the pictures of units and buildings, and where they lie on
//! their sheets. `tools/art/glyphs.py` draws a sign for each name of [`Glyph`] in this order,
//! `tools/art/cameos.py` a picture for each model.

use std::sync::LazyLock;

use super::*;

const GLYPH_PX: f32 = 96.0;
const GLYPHS_IN_A_ROW: usize = 12;
const CAMEO_PX: f32 = 160.0;
const CAMEOS_IN_A_ROW: usize = 10;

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
    Armour,
    Reach,
    Speed,
    Health,
    // Orders.
    Move,
    AttackMove,
    Stop,
    Hold,
    Patrol,
    Follow,
    Scatter,
    Repair,
    Sell,
    Rally,
    RallyAttack,
    Build,
    Defences,
    Harvest,
    Evacuate,
    Cancel,
    Turn,
    Confirm,
    Back,
    // The player's help.
    IdleWorker,
    SelectArmy,
    Frame,
    Group,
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
    Copy,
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
    // The factions.
    EmblemAlliance,
    EmblemDemon,
    EmblemChaos,
}

impl Glyph {
    pub(super) fn place(self) -> Rect {
        let index = self as usize;
        let corner = Vec2::new(
            (index % GLYPHS_IN_A_ROW) as f32,
            (index / GLYPHS_IN_A_ROW) as f32,
        ) * GLYPH_PX;
        Rect::from_corners(corner, corner + GLYPH_PX)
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
    let corner = Vec2::new(
        (index % CAMEOS_IN_A_ROW) as f32,
        (index / CAMEOS_IN_A_ROW) as f32,
    ) * CAMEO_PX;
    Rect::from_corners(corner, corner + CAMEO_PX)
}
