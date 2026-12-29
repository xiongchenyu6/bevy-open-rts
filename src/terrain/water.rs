//! The surface of lakes, rivers and lava.

use bevy::{
    asset::RenderAssetUsages,
    light::NotShadowCaster,
    math::vec2,
    mesh::{Indices, PrimitiveTopology},
    render::{
        render_resource::{AsBindGroup, ShaderType},
        storage::ShaderBuffer,
    },
    shader::ShaderRef,
};

use super::*;

const TILE_M: f32 = 24.0;

#[derive(Clone, Copy, Debug, Default, ShaderType)]
pub(crate) struct WaterUniform {
    shallow: Vec4,
    deep: Vec4,
}

#[derive(Asset, TypePath, AsBindGroup, Clone)]
pub(crate) struct WaterMaterial {
    #[uniform(0)]
    water: WaterUniform,
    #[storage(20, read_only)]
    world: Handle<ShaderBuffer>,
    #[texture(21)]
    #[sampler(22)]
    fog: Handle<Image>,
    lava: bool,
}

impl Material for WaterMaterial {
    fn fragment_shader() -> ShaderRef {
        "shaders/water.wgsl".into()
    }

    fn alpha_mode(&self) -> AlphaMode {
        if self.lava {
            AlphaMode::Opaque
        } else {
            AlphaMode::Blend
        }
    }
}

fn tint(biome: Biome) -> WaterUniform {
    let (shallow, deep, lava) = match biome {
        Biome::Desert => (
            Vec3::new(0.10, 0.26, 0.22),
            Vec3::new(0.012, 0.075, 0.085),
            0.0,
        ),
        Biome::Highland => (
            Vec3::new(0.06, 0.17, 0.17),
            Vec3::new(0.008, 0.045, 0.065),
            0.0,
        ),
        Biome::Snow => (
            Vec3::new(0.07, 0.17, 0.22),
            Vec3::new(0.006, 0.030, 0.055),
            0.0,
        ),
        Biome::Ash => (Vec3::ZERO, Vec3::ZERO, 1.0),
    };
    WaterUniform {
        shallow: shallow.extend(if biome == Biome::Snow { 1.0 } else { 0.0 }),
        deep: deep.extend(lava),
    }
}

/// The part of a tile that lies over beds below the water level. The colour of a corner says how
/// deep the water is and how many metres away the shore; both are negative on land, so that the
/// line between them is smooth.
fn tile_mesh(spec: &TerrainSpec, corner: Vec2) -> Option<Mesh> {
    let cells = (TILE_M / TERRAIN_CELL_M) as i32;
    let row = cells + 1;
    let place = |x: i32, z: i32| corner + vec2(x as f32, z as f32) * TERRAIN_CELL_M;
    // One more on every side, for the slopes.
    let wide = row + 2;
    let samples = (0..wide * wide)
        .map(|i| WATER_LEVEL - spec.sample(place(i % wide - 1, i / wide - 1)).height)
        .collect::<Vec<_>>();
    let depth = |x: i32, z: i32| samples[((z + 1) * wide + x + 1) as usize];
    let from_shore = |x: i32, z: i32| {
        let slope = vec2(
            depth(x + 1, z) - depth(x - 1, z),
            depth(x, z + 1) - depth(x, z - 1),
        );
        let slope = slope.length() / (2.0 * TERRAIN_CELL_M);
        (depth(x, z) / slope.max(0.04)).clamp(-2.0, 4.0)
    };
    let mut indices = Vec::new();
    for z in 0..cells {
        for x in 0..cells {
            let a = z * row + x;
            let quad = [a, a + 1, a + row, a + row + 1];
            if quad.iter().any(|i| depth(i % row, i / row) > -0.05) {
                indices.extend([a, a + row, a + row + 1, a, a + row + 1, a + 1].map(|i| i as u32));
            }
        }
    }
    if indices.is_empty() {
        return None;
    }
    let positions = (0..row * row)
        .map(|i| {
            let p = place(i % row, i / row);
            [p.x, WATER_LEVEL, p.y]
        })
        .collect::<Vec<_>>();
    let colours = (0..row * row)
        .map(|i| {
            let (x, z) = (i % row, i / row);
            [depth(x, z), from_shore(x, z), 0.0, 1.0]
        })
        .collect::<Vec<_>>();
    Some(
        Mesh::new(
            PrimitiveTopology::TriangleList,
            RenderAssetUsages::RENDER_WORLD,
        )
        .with_inserted_attribute(
            Mesh::ATTRIBUTE_NORMAL,
            vec![[0.0, 1.0, 0.0]; positions.len()],
        )
        .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, positions)
        .with_inserted_attribute(Mesh::ATTRIBUTE_COLOR, colours)
        .with_inserted_indices(Indices::U32(indices)),
    )
}

fn fill_water(
    mut commands: Commands,
    field: Res<TerrainField>,
    shared: Res<WorldShared>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<WaterMaterial>>,
) {
    let spec = field.spec();
    if field.is_empty() || spec.water.is_empty() {
        return;
    }
    let material = materials.add(WaterMaterial {
        water: tint(spec.biome),
        world: shared.world.clone(),
        fog: shared.fog.clone(),
        lava: spec.biome == Biome::Ash,
    });
    let reach = spec.half + 24.0;
    let count = (reach * 2.0 / TILE_M).ceil().as_ivec2();
    for i in 0..count.x * count.y {
        let corner = vec2((i % count.x) as f32, (i / count.x) as f32) * TILE_M - reach;
        let Some(mesh) = tile_mesh(spec, corner) else {
            continue;
        };
        commands.spawn((
            Name::new("Water"),
            Mesh3d(meshes.add(mesh)),
            MeshMaterial3d(material.clone()),
            NotShadowCaster,
            MatchScopedEntity,
        ));
    }
}

pub(crate) struct WaterPlugin;

impl Plugin for WaterPlugin {
    fn build(&self, app: &mut App) {
        app.add_plugins(MaterialPlugin::<WaterMaterial>::default())
            .add_systems(
                PreUpdate,
                fill_water.run_if(resource_changed::<TerrainField>),
            );
    }
}
