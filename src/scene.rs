//! The look of a battlefield: sun, sky light and the data that all world materials share
//! (`assets/shaders/world.wgsl`).

use bevy::{
    light::CascadeShadowConfigBuilder,
    math::vec2,
    render::{
        render_resource::{Extent3d, ShaderType, TextureDimension, TextureFormat},
        storage::ShaderBuffer,
    },
};

use crate::*;

#[derive(Clone, Copy, Debug, Default, ShaderType)]
struct WorldUniform {
    half: Vec2,
    wet: f32,
    clouds: f32,
    sky: Vec4,
    bounce: Vec4,
    haze: Vec4,
    mist: Vec4,
    dust: Vec4,
}

/// Handles every world material binds. They stay the same for the whole run; only their contents change.
#[derive(Resource, Clone)]
pub(crate) struct WorldShared {
    pub(crate) world: Handle<ShaderBuffer>,
    pub(crate) fog: Handle<Image>,
}

impl FromWorld for WorldShared {
    fn from_world(world: &mut World) -> Self {
        let mut fog = Image::new_fill(
            Extent3d {
                width: FOG_TEXELS as u32,
                height: FOG_TEXELS as u32,
                depth_or_array_layers: 1,
            },
            TextureDimension::D2,
            &[255, 255],
            TextureFormat::Rg8Unorm,
            bevy::asset::RenderAssetUsages::all(),
        );
        fog.sampler = bevy::image::ImageSampler::linear();
        let uniform = WorldUniform {
            half: vec2(1.0, 1.0),
            ..default()
        };
        Self {
            fog: world.resource_mut::<Assets<Image>>().add(fog),
            world: world
                .resource_mut::<Assets<ShaderBuffer>>()
                .add(ShaderBuffer::from(uniform)),
        }
    }
}

/// Light and colour of a biome. Colours are linear, intensities in lux and candela per square metre.
pub(crate) struct Look {
    /// Direction the sunlight travels.
    pub(crate) sun_direction: Vec3,
    pub(crate) sun: (Vec3, f32),
    pub(crate) sky: Vec3,
    pub(crate) bounce: Vec3,
    pub(crate) haze: Vec3,
    pub(crate) clouds: f32,
    /// Colour of the air in a storm, and how much of the ground it hides at most.
    pub(crate) mist: Vec4,
    /// Colour of what settles on things, and how much of it lies on level surfaces.
    pub(crate) dust: Vec4,
}

pub(crate) fn look(biome: Biome) -> Look {
    match biome {
        Biome::Desert => Look {
            sun_direction: Vec3::new(0.62, -0.72, -0.34),
            sun: (Vec3::new(1.0, 0.86, 0.66), 13_800.0),
            sky: Vec3::new(900.0, 1150.0, 1650.0),
            bounce: Vec3::new(780.0, 520.0, 330.0),
            haze: Vec3::new(0.20, 0.12, 0.075),
            clouds: 0.6,
            mist: Vec4::new(0.42, 0.25, 0.13, 0.48),
            dust: Vec4::new(0.40, 0.255, 0.135, 0.34),
        },
        Biome::Highland => Look {
            sun_direction: Vec3::new(0.60, -0.74, -0.32),
            sun: (Vec3::new(1.0, 0.92, 0.78), 12_600.0),
            sky: Vec3::new(1000.0, 1300.0, 1750.0),
            bounce: Vec3::new(420.0, 460.0, 280.0),
            haze: Vec3::new(0.085, 0.115, 0.13),
            clouds: 1.0,
            mist: Vec4::new(0.16, 0.20, 0.23, 0.20),
            dust: Vec4::new(0.115, 0.088, 0.055, 0.16),
        },
        Biome::Snow => Look {
            sun_direction: Vec3::new(0.70, -0.60, -0.36),
            sun: (Vec3::new(1.0, 0.88, 0.74), 8_200.0),
            sky: Vec3::new(850.0, 1150.0, 1800.0),
            bounce: Vec3::new(650.0, 720.0, 850.0),
            haze: Vec3::new(0.20, 0.25, 0.33),
            clouds: 0.8,
            mist: Vec4::new(0.52, 0.58, 0.66, 0.42),
            dust: Vec4::new(0.72, 0.77, 0.84, 0.52),
        },
        Biome::Ash => Look {
            sun_direction: Vec3::new(0.64, -0.66, -0.38),
            sun: (Vec3::new(1.0, 0.80, 0.62), 15_000.0),
            sky: Vec3::new(1150.0, 1050.0, 1200.0),
            bounce: Vec3::new(900.0, 460.0, 260.0),
            haze: Vec3::new(0.075, 0.045, 0.04),
            clouds: 0.8,
            mist: Vec4::new(0.13, 0.085, 0.075, 0.40),
            dust: Vec4::new(0.085, 0.072, 0.068, 0.38),
        },
    }
}

/// Puts up the sun for the map that has just been laid out.
fn raise_sun(mut commands: Commands, field: Res<TerrainField>) {
    if field.is_empty() {
        return;
    }
    let look = look(field.spec().biome);
    commands.spawn((
        Name::new("Sun"),
        DirectionalLight {
            shadow_maps_enabled: true,
            illuminance: look.sun.1,
            color: LinearRgba::from_vec3(look.sun.0).into(),
            shadow_depth_bias: 0.03,
            shadow_normal_bias: 1.2,
            ..default()
        },
        CascadeShadowConfigBuilder {
            num_cascades: 2,
            minimum_distance: 10.0,
            maximum_distance: 100.0,
            first_cascade_far_bound: 44.0,
            overlap_proportion: 0.15,
        }
        .build(),
        Transform::default().looking_to(look.sun_direction, Vec3::Y),
        MatchScopedEntity,
    ));
}

/// Light of the biome under the weather of the moment.
fn drive_light(
    field: Res<TerrainField>,
    weather: Res<WeatherState>,
    shared: Res<WorldShared>,
    mut buffers: ResMut<Assets<ShaderBuffer>>,
    mut suns: Query<&mut DirectionalLight>,
) {
    if field.is_empty() {
        return;
    }
    let look = look(field.spec().biome);
    let storm = weather.amount(WeatherKind::Storm);
    let covered = weather.amount(WeatherKind::Overcast) + storm;
    for mut sun in &mut suns {
        sun.illuminance = look.sun.1 * (1.0 - 0.52 * covered);
    }
    let Some(mut buffer) = buffers.get_mut(&shared.world) else {
        return;
    };
    let sky = look
        .sky
        .lerp(Vec3::splat(look.sky.element_sum() / 3.0), 0.6 * covered);
    buffer.set_data(WorldUniform {
        half: field.spec().half,
        wet: if field.spec().biome == Biome::Highland {
            storm
        } else {
            0.0
        },
        clouds: look.clouds * (1.0 - covered),
        sky: (sky * (1.0 + 0.18 * covered)).extend(0.0),
        bounce: (look.bounce * (1.0 - 0.25 * covered)).extend(0.0),
        haze: look.haze.extend(0.0),
        mist: look.mist.truncate().extend(look.mist.w * storm),
        dust: look.dust,
    });
}

pub(crate) struct ScenePlugin;

impl Plugin for ScenePlugin {
    fn build(&self, app: &mut App) {
        app.insert_resource(GlobalAmbientLight {
            brightness: 0.0,
            ..default()
        })
        .init_resource::<WorldShared>()
        .add_plugins((
            GroundPlugin,
            WaterPlugin,
            ScatterPlugin,
            WeatherPlugin,
            FigurePlugin,
        ))
        .add_systems(
            PreUpdate,
            raise_sun.run_if(resource_changed::<TerrainField>),
        )
        .add_systems(
            Update,
            drive_light
                .run_if(resource_changed::<WeatherState>.or_else(resource_changed::<TerrainField>)),
        );
    }
}
