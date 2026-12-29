//! Draws the figures on the battlefield: units, buildings, wrecks and things that stand around.
//!
//! All figures of one model go into one draw call. What differs between them (owner, pose, damage)
//! lies in one buffer that `assets/shaders/figure.wgsl` reads.

use bevy::{
    camera::{primitives::Aabb, visibility::NoAutoAabb},
    mesh::MeshTag,
    pbr::{MaterialPipeline, MaterialPipelineKey},
    platform::collections::HashMap,
    render::{
        render_resource::{
            AsBindGroup, RenderPipelineDescriptor, ShaderType, SpecializedMeshPipelineError,
        },
        storage::ShaderBuffer,
    },
    shader::ShaderRef,
};

use crate::*;

/// Figures on the battlefield at one time. The first slot stays empty.
const MAX_FIGURES: usize = 2048;

/// Which pieces of the model to draw.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) enum Pieces {
    #[default]
    All,
    /// A turret that was blown off.
    Turret,
    WithoutTurret,
}

/// How a building comes into being.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) enum Craft {
    #[default]
    Projected,
    Cast,
    Grown,
}

/// A place that is only being considered.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) enum Plan {
    #[default]
    None,
    Allowed,
    Forbidden,
}

/// A model on the battlefield. It appears as soon as its model has been loaded.
#[derive(Component, Clone, Debug)]
#[require(Transform, Visibility)]
pub(crate) struct Figure {
    pub(crate) model: Handle<Model>,
    pub(crate) team: LinearRgba,
    pub(crate) pose: Pose,
    /// Light on the outline, 0..1.
    pub(crate) outline: f32,
    pub(crate) damage: f32,
    /// Flash of a hit, 0..1.
    pub(crate) flash: f32,
    /// 1 when finished.
    pub(crate) built: f32,
    /// 1 burning, 2 cold.
    pub(crate) burnt: f32,
    pub(crate) charge: f32,
    /// Own number, 0..1.
    pub(crate) seed: f32,
    pub(crate) plan: Plan,
    pub(crate) craft: Craft,
    pub(crate) pieces: Pieces,
    /// How far a building has fallen to pieces, 0..1.
    pub(crate) crumble: f32,
}

impl Figure {
    pub(crate) fn new(model: Handle<Model>, team: LinearRgba) -> Self {
        Self {
            model,
            team,
            pose: Pose::default(),
            outline: 0.0,
            damage: 0.0,
            flash: 0.0,
            built: 1.0,
            burnt: 0.0,
            charge: 0.0,
            seed: 0.0,
            plan: Plan::None,
            craft: Craft::Projected,
            pieces: Pieces::All,
            crumble: 0.0,
        }
    }

    fn state(&self, model: &Model) -> FigureState {
        let pose = &self.pose;
        let drive = match &model.bones {
            Some(bones) => Vec4::new(
                bones.row(pose.bones.first),
                bones.row(pose.bones.second),
                pose.bones.mix,
                0.0,
            ),
            None => pose.way.extend(pose.steer).extend(pose.gait),
        };
        FigureState {
            team: Vec4::new(self.team.red, self.team.green, self.team.blue, self.outline),
            aim: Vec4::new(pose.turret, pose.gun, pose.recoil, pose.work),
            drive,
            state: Vec4::new(pose.open, self.damage, self.flash, self.built),
            fate: Vec4::new(self.burnt, self.charge, self.seed, self.plan as u8 as f32),
            shape: Vec4::new(
                model.height,
                self.craft as u8 as f32,
                self.pieces as u8 as f32,
                self.crumble,
            ),
        }
    }
}

/// `Figure` in the shader.
#[derive(Clone, Copy, Debug, Default, ShaderType)]
struct FigureState {
    team: Vec4,
    aim: Vec4,
    drive: Vec4,
    state: Vec4,
    fate: Vec4,
    shape: Vec4,
}

/// What moves the corners of a model, as rows of four numbers for the shader: three rows for each
/// part, or the bones.
fn rules_of(model: &Model) -> Vec<Vec4> {
    if let Some(bones) = &model.bones {
        return bones.rows();
    }
    let rows = |(i, part): (usize, &Part)| {
        let upper = if model.is_upper(i) { 1.0 } else { 0.0 };
        [
            part.pivot.extend(part.kind as u8 as f32),
            part.axis
                .extend(part.parent.map_or(-1.0, |parent| parent as f32)),
            Vec4::new(part.value, upper, 0.0, 0.0),
        ]
    };
    model.parts.iter().enumerate().flat_map(rows).collect()
}

#[derive(Asset, TypePath, AsBindGroup, Clone)]
struct FigureMaterial {
    #[texture(0)]
    #[sampler(1)]
    paint: Handle<Image>,
    #[texture(2)]
    surface: Handle<Image>,
    #[storage(3, read_only)]
    rules: Handle<ShaderBuffer>,
    #[storage(4, read_only)]
    figures: Handle<ShaderBuffer>,
    #[storage(20, read_only)]
    world: Handle<ShaderBuffer>,
    #[texture(21)]
    #[sampler(22)]
    fog: Handle<Image>,
    alpha_mode: AlphaMode,
}

const FIGURE_SHADER: &str = "shaders/figure.wgsl";

impl Material for FigureMaterial {
    fn vertex_shader() -> ShaderRef {
        FIGURE_SHADER.into()
    }

    fn fragment_shader() -> ShaderRef {
        FIGURE_SHADER.into()
    }

    fn prepass_vertex_shader() -> ShaderRef {
        FIGURE_SHADER.into()
    }

    fn prepass_fragment_shader() -> ShaderRef {
        FIGURE_SHADER.into()
    }

    fn alpha_mode(&self) -> AlphaMode {
        self.alpha_mode
    }

    fn specialize(
        _: &MaterialPipeline,
        descriptor: &mut RenderPipelineDescriptor,
        layout: &bevy::mesh::MeshVertexBufferLayoutRef,
        _: MaterialPipelineKey<Self>,
    ) -> Result<(), SpecializedMeshPipelineError> {
        descriptor.vertex.buffers = vec![layout.0.get_layout(&[
            Mesh::ATTRIBUTE_POSITION.at_shader_location(0),
            Mesh::ATTRIBUTE_NORMAL.at_shader_location(1),
            Mesh::ATTRIBUTE_UV_0.at_shader_location(2),
            ATTRIBUTE_PART.at_shader_location(3),
        ])?];
        Ok(())
    }
}

/// The buffer of all figures and who has which place in it.
#[derive(Resource)]
struct FigureBuffer {
    buffer: Handle<ShaderBuffer>,
    states: Vec<FigureState>,
    free: Vec<u32>,
}

impl FromWorld for FigureBuffer {
    fn from_world(world: &mut World) -> Self {
        let states = vec![FigureState::default(); MAX_FIGURES];
        let mut buffers = world.resource_mut::<Assets<ShaderBuffer>>();
        Self {
            buffer: buffers.add(ShaderBuffer::from(states.clone())),
            states,
            free: (1..MAX_FIGURES as u32).rev().collect(),
        }
    }
}

/// Place of a figure in the buffer.
#[derive(Component)]
struct FigureSlot(u32);

/// Materials that have been made, for solid figures and for plans.
#[derive(Resource, Default)]
struct FigureMaterials(HashMap<(AssetId<Model>, bool), Handle<FigureMaterial>>);

/// Gives new figures, and those that changed their model, something to draw.
#[allow(clippy::too_many_arguments)]
fn dress_figures(
    mut commands: Commands,
    models: Res<Assets<Model>>,
    shared: Res<WorldShared>,
    mut slots: ResMut<FigureBuffer>,
    mut made: ResMut<FigureMaterials>,
    mut materials: ResMut<Assets<FigureMaterial>>,
    mut buffers: ResMut<Assets<ShaderBuffer>>,
    figures: Query<(Entity, &Figure), Without<FigureSlot>>,
) {
    for (entity, figure) in &figures {
        let Some(model) = models.get(&figure.model) else {
            continue;
        };
        let Some(slot) = slots.free.pop() else {
            warn_once!("more than {MAX_FIGURES} figures on the battlefield");
            return;
        };
        let plan = figure.plan != Plan::None;
        let material = made.0.entry((figure.model.id(), plan)).or_insert_with(|| {
            materials.add(FigureMaterial {
                paint: model.paint.clone(),
                surface: model.surface.clone(),
                rules: buffers.add(ShaderBuffer::from(rules_of(model))),
                figures: slots.buffer.clone(),
                world: shared.world.clone(),
                fog: shared.fog.clone(),
                alpha_mode: if plan {
                    AlphaMode::Blend
                } else {
                    AlphaMode::Opaque
                },
            })
        });
        // Guns and legs reach beyond the shape at rest.
        let reach = model.radius * 1.15 + 0.2;
        slots.states[slot as usize] = figure.state(model);
        commands.entity(entity).insert((
            Mesh3d(model.mesh.clone()),
            MeshMaterial3d(material.clone()),
            MeshTag(slot),
            FigureSlot(slot),
            NoAutoAabb,
            Aabb::from_min_max(
                Vec3::new(-reach, -0.5, -reach),
                Vec3::new(reach, model.height + 0.6, reach),
            ),
        ));
    }
}

fn release_slot(
    removed: On<Remove, FigureSlot>,
    slots: Query<&FigureSlot>,
    mut buffer: ResMut<FigureBuffer>,
) {
    if let Ok(slot) = slots.get(removed.entity) {
        buffer.free.push(slot.0);
    }
}

/// Hands the state of all figures to the graphics card.
fn upload_figures(
    models: Res<Assets<Model>>,
    mut slots: ResMut<FigureBuffer>,
    mut buffers: ResMut<Assets<ShaderBuffer>>,
    figures: Query<(&Figure, &FigureSlot, &InheritedVisibility)>,
) {
    if figures.is_empty() {
        return;
    }
    let slots = &mut *slots;
    for (figure, slot, visible) in &figures {
        if visible.get()
            && let Some(model) = models.get(&figure.model)
        {
            slots.states[slot.0 as usize] = figure.state(model);
        }
    }
    if let Some(mut buffer) = buffers.get_mut(&slots.buffer) {
        buffer.set_data(slots.states.as_slice());
    }
}

pub(crate) struct FigurePlugin;

impl Plugin for FigurePlugin {
    fn build(&self, app: &mut App) {
        app.init_asset::<Model>()
            .init_asset_loader::<ModelLoader>()
            .add_plugins(MaterialPlugin::<FigureMaterial>::default())
            .init_resource::<FigureBuffer>()
            .init_resource::<FigureMaterials>()
            .add_observer(release_slot)
            .add_systems(
                PostUpdate,
                (
                    dress_figures.before(bevy::transform::TransformSystems::Propagate),
                    upload_figures
                        .after(bevy::camera::visibility::VisibilitySystems::VisibilityPropagate),
                ),
            );
    }
}
