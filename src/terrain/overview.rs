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
    let spec = field.spec();
    let step = spec.half.x * 2.0 / width as f32;
    let height = overview_height(field, width);
    let colours = palette(spec.biome);
    let place =
        |i: usize| vec2((i % width) as f32 + 0.5, (i / width) as f32 + 0.5) * step - spec.half;
    let samples = (0..width * height)
        .map(|i| spec.sample(place(i)))
        .collect::<Vec<_>>();
    // Edges are a pixel wide, so that they look drawn.
    let soft = step.max(0.12);
    let inside = |distance: f32| smoothstep(soft, -soft, distance);
    (0..width * height)
        .flat_map(|i| {
            let (x, y) = (i % width, i / width);
            let (p, s) = (place(i), samples[i]);
            let level =
                |x: usize, y: usize| samples[y.min(height - 1) * width + x.min(width - 1)].height;
            let slope = vec2(
                level(x + 1, y) - level(x.saturating_sub(1), y),
                level(x, y + 1) - level(x, y.saturating_sub(1)),
            ) / (2.0 * step);
            let grain = noise(p / 0.9, spec.seed ^ 61);
            let relic = spec
                .relics
                .iter()
                .map(|relic| relic.distance(p))
                .fold(9.0, f32::min);
            let colour = (colours.open.lerp(colours.road, s.road.max(s.ramp * 0.8)))
                * (0.90 + 0.10 * s.height / LEVEL_HEIGHT + 0.05 * noise(p / 7.0, spec.seed ^ 67));
            let colour = colour
                .lerp(colours.wood * (1.0 + 0.55 * grain), inside(s.wood))
                .lerp(colours.rock * (1.15 + 0.45 * grain), inside(s.rock))
                .lerp(colours.rock.lerp(colours.road, 0.35), inside(relic))
                .lerp(colours.rock, smoothstep(0.55, 1.0, slope.length()))
                .lerp(
                    colours.water,
                    smoothstep(0.12, -0.12, s.height - WADE_HEIGHT),
                );
            let light = (1.0 + 0.42 * (slope.x + slope.y)).clamp(0.55, 1.45);
            let shown = (colour * light).clamp(Vec3::ZERO, Vec3::ONE) * 255.0;
            [shown.x as u8, shown.y as u8, shown.z as u8, 255]
        })
        .collect()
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
