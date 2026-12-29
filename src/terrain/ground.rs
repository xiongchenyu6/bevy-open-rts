//! Draws the battlefield: ground mesh in tiles, its layered material, loose rocks.

use bevy::{
    asset::RenderAssetUsages,
    image::{ImageAddressMode, ImageFilterMode, ImageSampler, ImageSamplerDescriptor},
    math::vec2,
    mesh::{Indices, PrimitiveTopology},
    render::{
        render_resource::{
            AsBindGroup, Extent3d, ShaderType, TextureDimension, TextureFormat,
            TextureViewDescriptor, TextureViewDimension,
        },
        storage::ShaderBuffer,
    },
    shader::ShaderRef,
};

use super::*;

/// The land goes on this far beyond the playable rectangle.
const RIM_M: f32 = 32.0;
const TILE_M: f32 = 12.0;
const LAYERS: usize = 5;

#[derive(Clone, Copy, Debug, Default, ShaderType)]
pub(crate) struct GroundUniform {
    scale: Vec4,
    rough: Vec4,
    cliff: Vec4,
    wet: Vec4,
    glow: Vec4,
}

#[derive(Asset, TypePath, AsBindGroup, Clone)]
pub(crate) struct GroundMaterial {
    #[uniform(0)]
    ground: GroundUniform,
    #[texture(1, dimension = "2d_array")]
    #[sampler(3)]
    colours: Handle<Image>,
    #[texture(2, dimension = "2d_array")]
    reliefs: Handle<Image>,
    #[storage(20, read_only)]
    world: Handle<ShaderBuffer>,
    #[texture(21)]
    #[sampler(22)]
    fog: Handle<Image>,
}

impl Material for GroundMaterial {
    fn fragment_shader() -> ShaderRef {
        "shaders/ground.wgsl".into()
    }
}

/// Metres per repeat of each layer, roughness of the four seen from above, colour of wet beds.
fn surface(biome: Biome) -> ([f32; LAYERS], [f32; LAYERS], Vec3) {
    match biome {
        Biome::Desert => (
            [5.0, 5.5, 6.0, 4.5, 5.0],
            [0.95, 0.9, 0.95, 0.95, 0.9],
            Vec3::new(0.05, 0.06, 0.04),
        ),
        Biome::Highland => (
            [4.2, 8.5, 4.5, 6.0, 5.0],
            [0.95, 0.95, 0.95, 0.9, 0.85],
            Vec3::new(0.02, 0.04, 0.035),
        ),
        Biome::Snow => (
            [5.0, 5.0, 5.0, 4.5, 5.0],
            [0.65, 0.6, 0.9, 0.9, 0.8],
            Vec3::new(0.03, 0.07, 0.10),
        ),
        Biome::Ash => (
            [5.0, 4.5, 4.5, 3.5, 5.0],
            [0.9, 0.85, 0.95, 0.85, 0.7],
            Vec3::new(0.05, 0.01, 0.0),
        ),
    }
}

/// Layer pictures of the current map while they load, and the materials that wait for them.
#[derive(Resource)]
struct GroundPictures {
    colours: Vec<Handle<Image>>,
    reliefs: Vec<Handle<Image>>,
    materials: Vec<Handle<GroundMaterial>>,
}

fn load_pictures(server: &AssetServer, biome: Biome, kind: &str) -> Vec<Handle<Image>> {
    let folder = match biome {
        Biome::Desert => "desert",
        Biome::Highland => "highland",
        Biome::Snow => "snow",
        Biome::Ash => "ash",
    };
    (0..LAYERS)
        .map(|i| server.load(format!("terrain/{folder}/{i}_{kind}.jpg")))
        .collect()
}

/// Puts equally large pictures into one texture array with a full chain of smaller copies.
pub(crate) fn picture_array(pictures: &[&Image], colour: bool) -> Image {
    let size = pictures[0].width() as usize;
    let mips = size.ilog2() + 1;
    let mut data = Vec::with_capacity(pictures.len() * size * size * 4 * 4 / 3);
    for picture in pictures {
        let mut level = picture.data.clone().expect("ground pictures stay readable");
        assert_eq!(
            level.len(),
            size * size * 4,
            "ground pictures must have one size"
        );
        let mut side = size;
        data.extend_from_slice(&level);
        while side > 1 {
            level = halved(&level, side, colour);
            side /= 2;
            data.extend_from_slice(&level);
        }
    }
    let mut image = Image::new_uninit(
        Extent3d {
            width: size as u32,
            height: size as u32,
            depth_or_array_layers: pictures.len() as u32,
        },
        TextureDimension::D2,
        if colour {
            TextureFormat::Rgba8UnormSrgb
        } else {
            TextureFormat::Rgba8Unorm
        },
        RenderAssetUsages::RENDER_WORLD,
    );
    image.texture_descriptor.mip_level_count = mips;
    image.data = Some(data);
    image.texture_view_descriptor = Some(TextureViewDescriptor {
        dimension: Some(TextureViewDimension::D2Array),
        ..default()
    });
    image.sampler = ImageSampler::Descriptor(ImageSamplerDescriptor {
        address_mode_u: ImageAddressMode::Repeat,
        address_mode_v: ImageAddressMode::Repeat,
        mag_filter: ImageFilterMode::Linear,
        min_filter: ImageFilterMode::Linear,
        mipmap_filter: ImageFilterMode::Linear,
        anisotropy_clamp: 4,
        ..default()
    });
    image
}

/// An RGBA picture at half the size. Colours are averaged as light, not as stored values.
pub(crate) fn halved(pixels: &[u8], width: usize, colour: bool) -> Vec<u8> {
    let rows = pixels.len() / 4 / width / 2;
    let columns = width / 2;
    let mut out = Vec::with_capacity(rows * columns * 4);
    for y in 0..rows {
        for x in 0..columns {
            let at = |dx: usize, dy: usize| ((y * 2 + dy) * width + x * 2 + dx) * 4;
            let corners = [at(0, 0), at(1, 0), at(0, 1), at(1, 1)];
            for channel in 0..4 {
                let values = corners.map(|i| pixels[i + channel] as u32);
                out.push(if colour && channel < 3 {
                    ((values.iter().map(|v| v * v).sum::<u32>() / 4) as f32)
                        .sqrt()
                        .round() as u8
                } else {
                    ((values.iter().sum::<u32>() + 2) / 4) as u8
                });
            }
        }
    }
    out
}

fn finish_pictures(
    mut commands: Commands,
    pictures: Res<GroundPictures>,
    server: Res<AssetServer>,
    mut images: ResMut<Assets<Image>>,
    mut materials: ResMut<Assets<GroundMaterial>>,
) {
    let all = |handles: &[Handle<Image>]| handles.iter().all(|h| server.is_loaded(h));
    if !all(&pictures.colours) || !all(&pictures.reliefs) {
        return;
    }
    let array = |handles: &[Handle<Image>], colour: bool, images: &mut Assets<Image>| {
        let layers = handles
            .iter()
            .filter_map(|h| images.get(h))
            .collect::<Vec<_>>();
        let array = picture_array(&layers, colour);
        images.add(array)
    };
    let colours = array(&pictures.colours, true, &mut images);
    let reliefs = array(&pictures.reliefs, false, &mut images);
    for handle in &pictures.materials {
        if let Some(mut material) = materials.get_mut(handle) {
            material.colours = colours.clone();
            material.reliefs = reliefs.clone();
        }
    }
    commands.remove_resource::<GroundPictures>();
}

/// One square of ground. `fine` squares follow cliffs and shores, the others are mostly level.
fn tile_mesh(field: &TerrainField, corner: Vec2, step: f32) -> Mesh {
    let spec = field.spec();
    let cells = (TILE_M / step).round() as i32;
    // One more ring on every side gives the edges the same normals as in the neighbouring tile.
    let row = cells + 3;
    let place = |i: i32| corner + vec2((i % row - 1) as f32, (i / row - 1) as f32) * step;
    let samples = (0..row * row)
        .map(|i| spec.sample(place(i)))
        .collect::<Vec<_>>();
    let mut points = samples
        .iter()
        .enumerate()
        .map(|(i, s)| {
            let p = place(i as i32);
            Vec3::new(p.x, s.height, p.y)
        })
        .collect::<Vec<_>>();
    let normal = |points: &[Vec3], x: i32, z: i32| {
        let at =
            |x: i32, z: i32| points[(z.clamp(0, row - 1) * row + x.clamp(0, row - 1)) as usize];
        (at(x, z + 1) - at(x, z - 1))
            .cross(at(x + 1, z) - at(x - 1, z))
            .normalize_or(Vec3::Y)
    };
    // Steep faces are broken up sideways, which a height map alone cannot do.
    let steep = (0..row * row)
        .map(|i| {
            let n = normal(&points, i % row, i / row);
            let p = points[i as usize];
            let amount = smoothstep(0.86, 0.6, n.y)
                * (noise(vec2(p.x + p.z, p.y * 1.6) * 0.9, spec.seed ^ 29) * 0.42
                    + noise(vec2(p.x - p.z, p.y * 3.1) * 2.1, spec.seed ^ 31) * 0.2);
            Vec3::new(n.x, 0.0, n.z).normalize_or_zero() * amount
        })
        .collect::<Vec<_>>();
    for (point, shift) in points.iter_mut().zip(steep) {
        *point += shift;
    }

    let side = cells + 1;
    let mut positions = Vec::with_capacity((side * side) as usize);
    let mut normals = Vec::with_capacity(positions.capacity());
    let mut colours = Vec::with_capacity(positions.capacity());
    let mut lanes = Vec::with_capacity(positions.capacity());
    for z in 1..=side {
        for x in 1..=side {
            let i = (z * row + x) as usize;
            let (p, s) = (points[i], samples[i]);
            let n = normal(&points, x, z);
            positions.push(p.to_array());
            normals.push(n.to_array());
            colours.push(weights(field, p, n, s).to_array());
            lanes.push([s.lane, 0.0]);
        }
    }
    let mut indices = Vec::with_capacity((cells * cells * 6) as usize);
    let at = |x: i32, z: i32| (z * side + x) as u32;
    for z in 0..cells {
        for x in 0..cells {
            let (a, b, c, d) = (at(x, z), at(x + 1, z), at(x, z + 1), at(x + 1, z + 1));
            // The diagonal follows the smaller height difference.
            let h = |i: u32| positions[i as usize][1];
            if (h(a) - h(d)).abs() < (h(b) - h(c)).abs() {
                indices.extend([a, c, d, a, d, b]);
            } else {
                indices.extend([a, c, b, b, c, d]);
            }
        }
    }
    // A short curtain along the border hides cracks between tiles of different step.
    let border = (0..cells)
        .flat_map(|i| {
            [
                (at(i + 1, 0), at(i, 0)),
                (at(i, cells), at(i + 1, cells)),
                (at(0, i), at(0, i + 1)),
                (at(cells, i + 1), at(cells, i)),
            ]
        })
        .collect::<Vec<_>>();
    for (a, b) in border {
        let first = positions.len() as u32;
        for i in [a, b] {
            let mut low = positions[i as usize];
            low[1] -= 0.5;
            positions.push(low);
            normals.push(normals[i as usize]);
            colours.push(colours[i as usize]);
            lanes.push(lanes[i as usize]);
        }
        indices.extend([a, first, b, b, first, first + 1]);
    }
    Mesh::new(
        PrimitiveTopology::TriangleList,
        RenderAssetUsages::RENDER_WORLD,
    )
    .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, positions)
    .with_inserted_attribute(Mesh::ATTRIBUTE_NORMAL, normals)
    .with_inserted_attribute(Mesh::ATTRIBUTE_COLOR, colours)
    .with_inserted_attribute(Mesh::ATTRIBUTE_UV_0, lanes)
    .with_inserted_indices(Indices::U32(indices))
}

/// Patches, track and scree over the open ground, and how much sky the point sees.
fn weights(field: &TerrainField, p: Vec3, normal: Vec3, s: Sample) -> Vec4 {
    let seed = field.spec().seed;
    let q = p.xz();
    let patch = smoothstep(
        0.05,
        0.5,
        noise(q / 8.0, seed ^ 37) + 0.35 * noise(q / 2.6, seed ^ 41),
    );
    // How far the ground lies below its surroundings.
    let mut above = 0.0;
    for (reach, share) in [(0.8, 0.5), (2.0, 0.5)] {
        for k in 0..6 {
            let d = Vec2::from_angle(k as f32 * std::f32::consts::TAU / 6.0) * reach;
            let there = field.height_at(p + Vec3::new(d.x, 0.0, d.y));
            above += ((there - p.y) / reach).clamp(0.0, 2.0) * share / 6.0;
        }
    }
    let foot = smoothstep(0.12, 0.55, above);
    let rocky = smoothstep(0.6, -0.8, s.rock);
    let slope = smoothstep(0.985, 0.93, normal.y) * (1.0 - s.ramp);
    let scree = foot.max(rocky).max(slope * 0.8).clamp(0.0, 1.0);
    let floor = smoothstep(0.8, -0.8, s.wood) * 0.9;
    let track =
        s.road.max(s.ramp * 0.75) * (0.75 + 0.35 * noise(q / 1.7, seed ^ 43)).clamp(0.0, 1.0);
    Vec4::new(
        patch.max(floor),
        track * (1.0 - scree * 0.8),
        scree,
        1.0 - 0.75 * above.clamp(0.0, 1.0),
    )
}

/// The ground's own rock for what stands on it.
#[derive(Resource)]
pub(crate) struct RockMaterials {
    /// Like the ground itself, with earth on the ledges.
    pub(crate) wall: Handle<GroundMaterial>,
    /// Bare rock.
    pub(crate) boulder: Handle<GroundMaterial>,
}

pub(crate) fn lay_ground(
    mut commands: Commands,
    field: Res<TerrainField>,
    shared: Res<WorldShared>,
    server: Res<AssetServer>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut images: ResMut<Assets<Image>>,
    mut materials: ResMut<Assets<GroundMaterial>>,
    mut arrivals: ResMut<Arrivals>,
) {
    if field.is_empty() {
        return;
    }
    let spec = field.spec();
    let (metres, rough, wet) = surface(spec.biome);
    let blank = |colour: [u8; 4]| {
        let mut image = Image::new_fill(
            Extent3d {
                width: 1,
                height: 1,
                depth_or_array_layers: LAYERS as u32,
            },
            TextureDimension::D2,
            &colour,
            TextureFormat::Rgba8Unorm,
            RenderAssetUsages::RENDER_WORLD,
        );
        image.texture_view_descriptor = Some(TextureViewDescriptor {
            dimension: Some(TextureViewDimension::D2Array),
            ..default()
        });
        image
    };
    let material = GroundMaterial {
        ground: GroundUniform {
            scale: Vec4::from_slice(&metres).recip(),
            rough: Vec4::from_slice(&rough),
            cliff: Vec4::new(1.0 / metres[4], rough[4], 0.90, 0.76),
            wet: wet.extend(WATER_LEVEL),
            glow: match spec.biome {
                Biome::Ash => Vec4::new(2.6, 0.62, 0.08, 0.0),
                Biome::Desert => Vec4::W,
                Biome::Snow => Vec4::W * 0.8,
                Biome::Highland => Vec4::ZERO,
            },
        },
        colours: images.add(blank([90, 80, 70, 255])),
        reliefs: images.add(blank([128, 128, 128, 255])),
        world: shared.world.clone(),
        fog: shared.fog.clone(),
    };
    let boulders = materials.add(GroundMaterial {
        ground: GroundUniform {
            cliff: Vec4::new(1.4 / metres[4], rough[4], 1.0, 0.93),
            ..material.ground
        },
        ..material.clone()
    });
    let material = materials.add(material);
    commands.insert_resource(RockMaterials {
        wall: material.clone(),
        boulder: boulders.clone(),
    });
    let low = -(spec.half + RIM_M);
    let count = ((spec.half + RIM_M) * 2.0 / TILE_M).ceil().as_ivec2();
    for z in 0..count.y {
        for x in 0..count.x {
            let corner = low + vec2(x as f32, z as f32) * TILE_M;
            let rugged = (0..=8).any(|i| {
                (0..=8).any(|k| {
                    let p = corner + vec2(i as f32, k as f32) * (TILE_M / 8.0);
                    let q = Vec3::new(p.x, 0.0, p.y);
                    spec.outside(p) < 6.0
                        && (spec.outside(p) > -2.0
                            || !matches!(
                                field.ground_at(q),
                                Ground::Open | Ground::Rock | Ground::Wood
                            ))
                })
            });
            commands.spawn((
                Name::new("Ground"),
                Mesh3d(meshes.add(tile_mesh(&field, corner, if rugged { 0.25 } else { 1.0 }))),
                MeshMaterial3d(material.clone()),
                MatchScopedEntity,
            ));
        }
    }
    let pictures = GroundPictures {
        colours: load_pictures(&server, spec.biome, "colour"),
        reliefs: load_pictures(&server, spec.biome, "relief"),
        materials: vec![material, boulders],
    };
    for picture in pictures.colours.iter().chain(&pictures.reliefs) {
        arrivals.expect(picture);
    }
    commands.insert_resource(pictures);
}

pub(crate) struct GroundPlugin;

impl Plugin for GroundPlugin {
    fn build(&self, app: &mut App) {
        app.add_plugins(MaterialPlugin::<GroundMaterial>::default())
            .add_systems(
                PreUpdate,
                lay_ground.run_if(resource_changed::<TerrainField>),
            )
            .add_systems(
                Update,
                finish_pictures.run_if(resource_exists::<GroundPictures>),
            );
    }
}
