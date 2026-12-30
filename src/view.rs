//! The picture of a match, drawn from what the rules have left behind in this frame.

use bevy::post_process::effect_stack::Vignette;

use crate::*;

/// Steps of a picture.
#[derive(SystemSet, Clone, Copy, Debug, Eq, Hash, PartialEq)]
pub(crate) enum ViewPhase {
    Camera,
    Figures,
    Effects,
    Marks,
}

/// What the mouse is on.
#[derive(Resource, Default)]
pub(crate) struct Hovered(pub(crate) Option<Entity>);

fn look_under_pointer(pointer: BattlePointer, targets: OrderTargets, mut hovered: ResMut<Hovered>) {
    let input = &pointer.input;
    let is_free = !input.covered && !input.is_finger && input.frame.is_none();
    hovered.0 = input
        .at
        .filter(|_| is_free)
        .and_then(|at| targets.under(&pointer, at));
}

/// One camera for the battlefield and the interface on top of it, as long as the computer is quick
/// enough (`canvas.rs`).
fn set_up_camera(mut commands: Commands) {
    commands.spawn((
        Name::new("Camera"),
        Camera3d::default(),
        battlefield_lens(),
        picture_finish(),
        Vignette {
            intensity: 0.42,
            radius: 0.92,
            smoothness: 1.6,
            ..default()
        },
        Transform::from_xyz(0.0, 30.0, 20.0).looking_at(Vec3::ZERO, Vec3::Y),
        MainCamera,
    ));
}

/// Great explosions are felt.
fn shake_camera(
    time: Res<Time>,
    effects: Res<Effects>,
    mut cameras: Query<&mut Transform, With<MainCamera>>,
) {
    let strength = effects.shake().powi(2) * 0.45;
    if strength < 0.001 {
        return;
    }
    let t = time.elapsed_secs() * 34.0;
    let offset = Vec3::new(t.sin(), (t * 1.31).sin(), (t * 0.83).cos()) * strength;
    for mut transform in &mut cameras {
        transform.translation += offset;
    }
}

pub(crate) struct ViewPlugin;

impl Plugin for ViewPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<Hovered>()
            .add_plugins((
                CanvasPlugin,
                LoadingPlugin,
                ScenePlugin,
                SpritePlugin,
                ArmyPlugin,
                EffectsPlugin,
                MarksPlugin,
            ))
            .configure_sets(
                Update,
                (
                    ViewPhase::Camera,
                    ViewPhase::Figures,
                    ViewPhase::Effects,
                    ViewPhase::Marks,
                )
                    .chain()
                    .after(SimulationPhase::PostCombat)
                    .run_if(in_state(AppScreen::InMatch)),
            )
            .add_systems(Startup, set_up_camera)
            .add_systems(
                Update,
                (place_camera, shake_camera, look_under_pointer)
                    .chain()
                    .in_set(ViewPhase::Camera),
            );
    }
}
