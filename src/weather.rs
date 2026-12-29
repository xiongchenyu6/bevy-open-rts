//! Weather: a deterministic cycle of clear spells with one event between them. What a storm brings
//! depends on the land: sand, rain, snow or ash. It changes nothing but the picture; its clock is
//! part of saves and replays, so both show the same sky.

use bevy::{
    camera::visibility::NoFrustumCulling, light::NotShadowCaster,
    render::render_resource::AsBindGroup, shader::ShaderRef,
};
use serde::{Deserialize, Serialize};

use crate::*;

#[derive(Clone, Copy, PartialEq, Eq, Debug, Serialize, Deserialize)]
pub(crate) enum WeatherKind {
    Clear,
    Overcast,
    Storm,
}

const PHASE_MIN_SECONDS: f32 = 100.0;
const PHASE_VARIANCE_SECONDS: f32 = 70.0;
const FADE_SECONDS: f32 = 9.0;

#[derive(Resource, Clone, Debug, PartialEq, Serialize, Deserialize)]
pub(crate) struct WeatherState {
    pub(crate) previous: WeatherKind,
    pub(crate) current: WeatherKind,
    /// 0..1 cross-fade from `previous` to `current`.
    pub(crate) blend: f32,
    pub(crate) phase_remaining: f32,
    pub(crate) step: u32,
}

impl Default for WeatherState {
    fn default() -> Self {
        Self {
            previous: WeatherKind::Clear,
            current: WeatherKind::Clear,
            blend: 1.0,
            phase_remaining: PHASE_MIN_SECONDS,
            step: 0,
        }
    }
}

pub(crate) fn reset_weather(mut weather: ResMut<WeatherState>) {
    *weather = WeatherState::default();
}

impl WeatherState {
    pub(crate) fn is_valid(&self) -> bool {
        (0.0..=1.0).contains(&self.blend)
            && (0.0..=PHASE_MIN_SECONDS + PHASE_VARIANCE_SECONDS).contains(&self.phase_remaining)
    }

    /// How much of `kind` is in the sky now, 0..1.
    pub(crate) fn amount(&self, kind: WeatherKind) -> f32 {
        let share = |of: WeatherKind, weight: f32| if of == kind { weight } else { 0.0 };
        share(self.current, self.blend) + share(self.previous, 1.0 - self.blend)
    }
}

/// Advances the clock and picks what comes next.
pub(crate) fn tick_weather(time: Res<Time>, mut weather: ResMut<WeatherState>) {
    let dt = time.delta_secs();
    weather.blend = (weather.blend + dt / FADE_SECONDS).min(1.0);
    weather.phase_remaining -= dt;
    if weather.phase_remaining > 0.0 {
        return;
    }
    weather.step = weather.step.wrapping_add(1);
    let own = |salt: i32| hash01(weather.step as i32, salt, 0x3ea7);
    let next = match weather.current {
        WeatherKind::Clear if own(7) < 0.4 => WeatherKind::Overcast,
        WeatherKind::Clear => WeatherKind::Storm,
        _ => WeatherKind::Clear,
    };
    let lasts = PHASE_MIN_SECONDS + own(13) * PHASE_VARIANCE_SECONDS;
    weather.previous = weather.current;
    weather.current = next;
    weather.blend = 0.0;
    weather.phase_remaining = lasts;
}

/// Everything that falls or blows during a storm: one mesh whose vertices are moved by the shader.
#[derive(Asset, TypePath, AsBindGroup, Clone)]
pub(crate) struct SkyfallMaterial {
    /// What falls (0 sand, 1 rain, 2 snow, 3 ash) and how much of it.
    #[uniform(0)]
    fall: Vec4,
}

impl Material for SkyfallMaterial {
    fn vertex_shader() -> ShaderRef {
        "shaders/skyfall.wgsl".into()
    }

    fn fragment_shader() -> ShaderRef {
        "shaders/skyfall.wgsl".into()
    }

    fn alpha_mode(&self) -> AlphaMode {
        AlphaMode::Blend
    }

    fn enable_prepass() -> bool {
        false
    }

    fn enable_shadows() -> bool {
        false
    }

    fn specialize(
        _: &bevy::pbr::MaterialPipeline,
        descriptor: &mut bevy::render::render_resource::RenderPipelineDescriptor,
        _: &bevy::mesh::MeshVertexBufferLayoutRef,
        _: bevy::pbr::MaterialPipelineKey<Self>,
    ) -> Result<(), bevy::render::render_resource::SpecializedMeshPipelineError> {
        descriptor.primitive.cull_mode = None;
        Ok(())
    }
}

#[derive(Component)]
struct Skyfall;

const DROPS: usize = 2600;

/// Quads with a random place in a unit box, three more random numbers, and their corners.
fn drops() -> Mesh {
    let mut places = Vec::with_capacity(DROPS * 4);
    let mut numbers = Vec::with_capacity(DROPS * 4);
    let mut corners = Vec::with_capacity(DROPS * 4);
    let mut indices = Vec::with_capacity(DROPS * 6);
    for i in 0..DROPS {
        let own = |k: i32| hash01(i as i32, k, 0x71fa);
        let first = places.len() as u32;
        for corner in [[-1.0f32, -1.0], [1.0, -1.0], [1.0, 1.0], [-1.0, 1.0]] {
            places.push([own(1), own(2), own(3)]);
            numbers.push([own(4), own(5), own(6)]);
            corners.push(corner);
        }
        indices.extend([0, 1, 2, 0, 2, 3].map(|k| first + k));
    }
    Mesh::new(
        bevy::mesh::PrimitiveTopology::TriangleList,
        bevy::asset::RenderAssetUsages::RENDER_WORLD,
    )
    .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, places)
    .with_inserted_attribute(Mesh::ATTRIBUTE_NORMAL, numbers)
    .with_inserted_attribute(Mesh::ATTRIBUTE_UV_0, corners)
    .with_inserted_indices(bevy::mesh::Indices::U32(indices))
}

fn prepare_skyfall(
    mut commands: Commands,
    field: Res<TerrainField>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<SkyfallMaterial>>,
) {
    if field.is_empty() {
        return;
    }
    let kind = match field.spec().biome {
        Biome::Desert => 0.0,
        Biome::Highland => 1.0,
        Biome::Snow => 2.0,
        Biome::Ash => 3.0,
    };
    commands.spawn((
        Name::new("Skyfall"),
        Skyfall,
        Mesh3d(meshes.add(drops())),
        MeshMaterial3d(materials.add(SkyfallMaterial {
            fall: Vec4::new(kind, 0.0, 0.0, 0.0),
        })),
        Visibility::Hidden,
        NoFrustumCulling,
        NotShadowCaster,
        MatchScopedEntity,
    ));
}

fn drive_skyfall(
    weather: Res<WeatherState>,
    mut sheets: Query<(&MeshMaterial3d<SkyfallMaterial>, &mut Visibility), With<Skyfall>>,
    mut materials: ResMut<Assets<SkyfallMaterial>>,
) {
    let storm = weather.amount(WeatherKind::Storm);
    for (material, mut visibility) in &mut sheets {
        let shown = if storm > 0.01 {
            Visibility::Inherited
        } else {
            Visibility::Hidden
        };
        visibility.set_if_neq(shown);
        if materials.get(material).is_some_and(|m| m.fall.y != storm)
            && let Some(mut material) = materials.get_mut(material)
        {
            material.fall.y = storm;
        }
    }
}

pub(crate) struct WeatherPlugin;

impl Plugin for WeatherPlugin {
    fn build(&self, app: &mut App) {
        app.add_plugins(MaterialPlugin::<SkyfallMaterial>::default())
            .add_systems(
                PreUpdate,
                prepare_skyfall.run_if(resource_changed::<TerrainField>),
            )
            .add_systems(Update, drive_skyfall);
    }
}
