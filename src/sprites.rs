//! Flat pictures in the scene: smoke, fire, sparks, scorch marks, rings and bars.
//!
//! Whoever wants to show some puts them into [`Sprites`] anew in every frame. Each layer is one
//! draw call; `assets/shaders/sprites.wgsl` paints them.

use bevy::{
    camera::visibility::NoFrustumCulling,
    image::ImageLoaderSettings,
    light::{NotShadowCaster, NotShadowReceiver},
    pbr::{MaterialPipeline, MaterialPipelineKey},
    render::{
        render_resource::{
            AsBindGroup, CompareFunction, RenderPipelineDescriptor, ShaderType,
            SpecializedMeshPipelineError,
        },
        storage::ShaderBuffer,
    },
    shader::ShaderRef,
};

use crate::*;

/// What a sprite looks like.
#[derive(Clone, Copy, Debug)]
pub(crate) enum Paint {
    /// A frame of the sheet of films.
    Film(f32),
    /// A soft light; the measure adds a hot middle.
    Glow,
    /// The flash of a gun; the measure is its own number.
    Star,
    /// One flame of a fire; the measure is its own number, red is its heat.
    Tongue,
    /// A streak whose upper end is its head.
    Spark,
    /// A ring that runs outwards; the measure is its width as a share.
    Wave,
    /// A ray from the lower to the upper edge; the measure is how white it is.
    Beam,
    /// A splinter; the measure is its own number.
    Chip,
    /// A shell or rocket that flies upwards.
    Dart,
    /// Burnt ground; the measure is its own number.
    Scorch,
    /// Prints of a belt; the measure is the way along it.
    Tread,
    /// A line around a box with round corners; the measure is its width in metres.
    Ring,
    /// A bar; the measure is the share that is full.
    Bar,
    /// A shell of energy.
    Dome,
    /// An area on the ground; the measure is how much its inside shows.
    Disc,
    Arrow,
    /// A parachute.
    Canopy,
    /// A short piece of a line.
    Dash,
}

impl Paint {
    fn number(self) -> f32 {
        match self {
            Self::Film(frame) => frame,
            Self::Glow => -1.0,
            Self::Spark => -2.0,
            Self::Wave => -3.0,
            Self::Beam => -4.0,
            Self::Chip => -5.0,
            Self::Dart => -6.0,
            Self::Scorch => -7.0,
            Self::Tread => -8.0,
            Self::Ring => -9.0,
            Self::Bar => -10.0,
            Self::Dome => -11.0,
            Self::Disc => -12.0,
            Self::Arrow => -13.0,
            Self::Star => -14.0,
            Self::Canopy => -15.0,
            Self::Dash => -16.0,
            Self::Tongue => -17.0,
        }
    }
}

/// The films on the sheet: first frame and number of frames.
pub(crate) mod films {
    pub(crate) const BLAST: (f32, f32) = (0.0, 32.0);
    pub(crate) const DIRT: (f32, f32) = (32.0, 16.0);
    pub(crate) const PUFF: (f32, f32) = (48.0, 16.0);
    /// Goes round.
    pub(crate) const FLAME: (f32, f32) = (64.0, 16.0);
}

/// `Quad` in the shader.
#[derive(Clone, Copy, Debug, Default, ShaderType)]
pub(crate) struct Quad {
    centre: Vec4,
    right: Vec4,
    up: Vec4,
    colour: Vec4,
}

impl Quad {
    /// `right` and `up` are half of its width and height.
    pub(crate) fn new(paint: Paint, at: Vec3, right: Vec3, up: Vec3, colour: Vec4) -> Self {
        Self {
            centre: at.extend(-100.0),
            right: right.extend(paint.number()),
            up: up.extend(0.0),
            colour,
        }
    }

    pub(crate) fn with_measure(mut self, measure: f32) -> Self {
        self.up.w = measure;
        self
    }

    /// Radius of the corners of a ring.
    pub(crate) fn with_corners(mut self, radius: f32) -> Self {
        self.centre.w = radius;
        self
    }

    /// Fades out where it would cut into the ground.
    pub(crate) fn above(mut self, ground: f32) -> Self {
        self.centre.w = ground;
        self
    }
}

const GROUND_SPRITES: usize = 4096;
const AIR_SPRITES: usize = 4096;
const TOP_SPRITES: usize = 1024;

/// The sprites of this frame.
#[derive(Resource, Default)]
pub(crate) struct Sprites {
    /// Lie on the ground, in the order they are given.
    pub(crate) ground: Vec<Quad>,
    /// Stand in the air, sorted by their distance.
    pub(crate) air: Vec<Quad>,
    /// Are never hidden.
    pub(crate) top: Vec<Quad>,
    /// Axes of the camera.
    pub(crate) right: Vec3,
    pub(crate) up: Vec3,
    pub(crate) back: Vec3,
}

impl Sprites {
    /// Faces the camera, turned by `turn`.
    pub(crate) fn facing(&self, size: Vec2, turn: f32) -> (Vec3, Vec3) {
        let (sin, cos) = turn.sin_cos();
        (
            (self.right * cos + self.up * sin) * size.x,
            (self.up * cos - self.right * sin) * size.y,
        )
    }

    /// Shows a line between two points with its wide side towards the camera.
    pub(crate) fn between(&self, from: Vec3, to: Vec3, half_width: f32) -> (Vec3, Vec3, Vec3) {
        let half = (to - from) * 0.5;
        let side = half.cross(self.back).normalize_or(self.right) * half_width;
        (from + half, side, half)
    }
}

/// Lays something of this size on the ground: half axes to the right and ahead.
pub(crate) fn on_ground(normal: Vec3, yaw: f32, size: Vec2) -> (Vec3, Vec3) {
    let turn = Quat::from_rotation_arc(Vec3::Y, normal) * Quat::from_rotation_y(yaw);
    (turn * Vec3::X * size.x, turn * Vec3::NEG_Z * size.y)
}

#[derive(Asset, TypePath, AsBindGroup, Clone)]
#[bind_group_data(SpriteLayer)]
struct SpriteMaterial {
    #[texture(0)]
    #[sampler(1)]
    films: Handle<Image>,
    #[storage(2, read_only)]
    sprites: Handle<ShaderBuffer>,
    #[uniform(3)]
    layer: Vec4,
    #[storage(20, read_only)]
    world: Handle<ShaderBuffer>,
    #[texture(21)]
    #[sampler(22)]
    fog: Handle<Image>,
}

#[repr(C)]
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
struct SpriteLayer {
    is_on_top: bool,
}

impl From<&SpriteMaterial> for SpriteLayer {
    fn from(material: &SpriteMaterial) -> Self {
        Self {
            is_on_top: material.layer.x > 1.5,
        }
    }
}

const SPRITE_SHADER: &str = "shaders/sprites.wgsl";

impl Material for SpriteMaterial {
    fn vertex_shader() -> ShaderRef {
        SPRITE_SHADER.into()
    }

    fn fragment_shader() -> ShaderRef {
        SPRITE_SHADER.into()
    }

    fn alpha_mode(&self) -> AlphaMode {
        AlphaMode::Premultiplied
    }

    /// Marks on the ground come before everything else you can see through, bars after it.
    fn depth_bias(&self) -> f32 {
        (self.layer.x - 0.5) * 1000.0
    }

    fn enable_prepass() -> bool {
        false
    }

    fn enable_shadows() -> bool {
        false
    }

    fn specialize(
        _: &MaterialPipeline,
        descriptor: &mut RenderPipelineDescriptor,
        layout: &bevy::mesh::MeshVertexBufferLayoutRef,
        key: MaterialPipelineKey<Self>,
    ) -> Result<(), SpecializedMeshPipelineError> {
        descriptor.vertex.buffers = vec![
            layout
                .0
                .get_layout(&[Mesh::ATTRIBUTE_POSITION.at_shader_location(0)])?,
        ];
        descriptor.primitive.cull_mode = None;
        if key.bind_group_data.is_on_top
            && let Some(depth) = &mut descriptor.depth_stencil
        {
            depth.depth_compare = Some(CompareFunction::Always);
        }
        Ok(())
    }
}

#[derive(Resource)]
struct SpriteBuffers([Handle<ShaderBuffer>; 3]);

/// Quads that carry nothing but their corners and their number.
fn quads(count: usize) -> Mesh {
    let mut places = Vec::with_capacity(count * 4);
    let mut indices = Vec::with_capacity(count * 6);
    for i in 0..count {
        let first = places.len() as u32;
        for [x, y] in [[-1.0f32, -1.0], [1.0, -1.0], [1.0, 1.0], [-1.0, 1.0]] {
            places.push([x, y, i as f32]);
        }
        indices.extend([0, 1, 2, 0, 2, 3].map(|k| first + k));
    }
    Mesh::new(
        bevy::mesh::PrimitiveTopology::TriangleList,
        bevy::asset::RenderAssetUsages::RENDER_WORLD,
    )
    .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, places)
    .with_inserted_indices(bevy::mesh::Indices::U32(indices))
}

fn hang_up_layers(
    mut commands: Commands,
    assets: Res<AssetServer>,
    shared: Res<WorldShared>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut buffers: ResMut<Assets<ShaderBuffer>>,
    mut materials: ResMut<Assets<SpriteMaterial>>,
) {
    let films = assets
        .load_builder()
        .with_settings(|settings: &mut ImageLoaderSettings| settings.is_srgb = false)
        .load("effects/films.jpg");
    let sizes = [GROUND_SPRITES, AIR_SPRITES, TOP_SPRITES];
    let handles = [0, 1, 2].map(|layer| {
        let buffer = buffers.add(ShaderBuffer::from(vec![Quad::default(); sizes[layer]]));
        commands.spawn((
            Name::new("Sprites"),
            Mesh3d(meshes.add(quads(sizes[layer]))),
            MeshMaterial3d(materials.add(SpriteMaterial {
                films: films.clone(),
                sprites: buffer.clone(),
                layer: Vec4::new(layer as f32, 0.0, 0.0, 0.0),
                world: shared.world.clone(),
                fog: shared.fog.clone(),
            })),
            NoFrustumCulling,
            NotShadowCaster,
            NotShadowReceiver,
        ));
        buffer
    });
    commands.insert_resource(SpriteBuffers(handles));
    commands.insert_resource(Films(films));
}

/// The films of flames, sparks and smoke.
#[derive(Resource)]
struct Films(Handle<Image>);

/// Only a battle waits for them: in a browser they come after the menu.
fn expect_films(films: Res<Films>, mut arrivals: ResMut<Arrivals>) {
    arrivals.expect(&films.0);
}

/// Clears the sheet for a new frame and notes how the camera looks at it.
fn start_sprites(mut sprites: ResMut<Sprites>, cameras: Query<&Transform, With<MainCamera>>) {
    sprites.ground.clear();
    sprites.air.clear();
    sprites.top.clear();
    if let Ok(camera) = cameras.single() {
        sprites.right = camera.rotation * Vec3::X;
        sprites.up = camera.rotation * Vec3::Y;
        sprites.back = camera.rotation * Vec3::Z;
    }
}

fn upload_sprites(
    mut sprites: ResMut<Sprites>,
    handles: Res<SpriteBuffers>,
    mut buffers: ResMut<Assets<ShaderBuffer>>,
    mut had: Local<[bool; 3]>,
) {
    let sprites = &mut *sprites;
    let back = sprites.back;
    sprites.air.sort_by(|a, b| {
        a.centre
            .truncate()
            .dot(back)
            .total_cmp(&b.centre.truncate().dot(back))
    });
    let layers = [
        (&mut sprites.ground, GROUND_SPRITES),
        (&mut sprites.air, AIR_SPRITES),
        (&mut sprites.top, TOP_SPRITES),
    ];
    for (i, (layer, size)) in layers.into_iter().enumerate() {
        if layer.is_empty() && !had[i] {
            continue;
        }
        had[i] = !layer.is_empty();
        if layer.len() > size {
            warn_once!("more than {size} sprites in layer {i}");
        }
        layer.resize(size, Quad::default());
        if let Some(mut buffer) = buffers.get_mut(&handles.0[i]) {
            buffer.set_data(layer.as_slice());
        }
    }
}

pub(crate) struct SpritePlugin;

impl Plugin for SpritePlugin {
    fn build(&self, app: &mut App) {
        app.add_plugins(MaterialPlugin::<SpriteMaterial>::default())
            .init_resource::<Sprites>()
            .add_systems(Startup, hang_up_layers)
            .add_systems(OnEnter(AppScreen::InMatch), expect_films)
            .add_systems(PreUpdate, start_sprites)
            .add_systems(PostUpdate, upload_sprites);
    }
}
