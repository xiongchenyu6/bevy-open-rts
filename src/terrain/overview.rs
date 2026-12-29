//! The map from straight above as a small shaded picture: background of the radar, map previews.

use bevy::{
    asset::RenderAssetUsages,
    math::{vec2, vec3},
    render::render_resource::{Extent3d, TextureDimension, TextureFormat},
};

use super::*;

struct Palette {
    open: Vec3,
    road: Vec3,
    rock: Vec3,
    wood: Vec3,
    water: Vec3,
}

/// Display colours 0..=1.
fn palette(biome: Biome) -> Palette {
    match biome {
        Biome::Desert => Palette {
            open: vec3(0.62, 0.45, 0.29),
            road: vec3(0.50, 0.38, 0.27),
            rock: vec3(0.33, 0.19, 0.12),
            wood: vec3(0.40, 0.39, 0.20),
            water: vec3(0.13, 0.33, 0.36),
        },
        Biome::Highland => Palette {
            open: vec3(0.39, 0.45, 0.25),
            road: vec3(0.45, 0.38, 0.27),
            rock: vec3(0.27, 0.26, 0.23),
            wood: vec3(0.15, 0.25, 0.13),
            water: vec3(0.12, 0.30, 0.39),
        },
        Biome::Snow => Palette {
            open: vec3(0.71, 0.76, 0.81),
            road: vec3(0.52, 0.54, 0.57),
            rock: vec3(0.27, 0.30, 0.35),
            wood: vec3(0.22, 0.32, 0.30),
            water: vec3(0.16, 0.36, 0.47),
        },
        Biome::Ash => Palette {
            open: vec3(0.34, 0.31, 0.31),
            road: vec3(0.42, 0.38, 0.35),
            rock: vec3(0.15, 0.13, 0.14),
            wood: vec3(0.24, 0.19, 0.16),
            water: vec3(0.86, 0.33, 0.06),
        },
    }
}

/// RGBA rows from north to south, `width` pixels each, as many as the map is deep.
pub(crate) fn overview_pixels(field: &TerrainField, width: usize) -> Vec<u8> {
    let half = field.spec().half;
    let step = half.x * 2.0 / width as f32;
    let height = overview_height(field, width);
    let colours = palette(field.spec().biome);
    let mut pixels = Vec::with_capacity(width * height * 4);
    for y in 0..height {
        for x in 0..width {
            let p = vec2(x as f32 + 0.5, y as f32 + 0.5) * step - half;
            let at = |dx: f32, dz: f32| Vec3::new(p.x + dx, 0.0, p.y + dz);
            let level = field.height_at(at(0.0, 0.0));
            let slope = field.height_at(at(step, step)) - field.height_at(at(-step, -step));
            let sample = field.spec().sample(p);
            let plain = colours
                .open
                .lerp(colours.road, sample.road.max(sample.ramp * 0.8));
            let colour = match field.ground_at(at(0.0, 0.0)) {
                Ground::Open | Ground::Ramp => plain * (0.88 + 0.12 * level / LEVEL_HEIGHT),
                Ground::Cliff | Ground::Rock => colours.rock,
                Ground::Wood => colours.wood,
                Ground::Water => colours.water,
            };
            let light = (1.0 + 0.28 * slope / step).clamp(0.55, 1.35);
            let shown = (colour * light).clamp(Vec3::ZERO, Vec3::ONE) * 255.0;
            pixels.extend([shown.x as u8, shown.y as u8, shown.z as u8, 255]);
        }
    }
    pixels
}

pub(crate) fn overview_height(field: &TerrainField, width: usize) -> usize {
    let half = field.spec().half;
    (width as f32 * half.y / half.x).round() as usize
}

pub(crate) fn overview_image(field: &TerrainField, width: usize) -> Image {
    Image::new(
        Extent3d {
            width: width as u32,
            height: overview_height(field, width) as u32,
            depth_or_array_layers: 1,
        },
        TextureDimension::D2,
        overview_pixels(field, width),
        TextureFormat::Rgba8UnormSrgb,
        RenderAssetUsages::RENDER_WORLD,
    )
}
