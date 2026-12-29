//! The battlefield camera: a long lens looking down from the south. Input moves the goal in
//! [`RtsCamera`]; the picture glides after it.

use crate::*;

/// Vertical field of view. A long lens keeps sizes comparable across the screen.
pub(crate) const CAMERA_FOV: f32 = 0.49;

/// Metres from the camera to the ground it looks at.
pub(crate) const CAMERA_MIN_DISTANCE: f32 = 18.0;
pub(crate) const CAMERA_DEFAULT_DISTANCE: f32 = 34.0;
pub(crate) const CAMERA_MAX_DISTANCE: f32 = 48.0;

/// Radians away from looking straight down; the player's choice in the options.
pub(crate) const CAMERA_DEFAULT_TILT: f32 = 0.60;
pub(crate) const CAMERA_TILT_MIN: f32 = 0.35;
pub(crate) const CAMERA_TILT_MAX: f32 = 0.85;
pub(crate) const CAMERA_TILT_STEP: f32 = 0.05;

/// Metres per second at the default distance.
pub(crate) const CAMERA_DEFAULT_PAN_SPEED: f32 = 28.0;
pub(crate) const CAMERA_PAN_SPEED_MIN: f32 = 12.0;
pub(crate) const CAMERA_PAN_SPEED_MAX: f32 = 60.0;
pub(crate) const CAMERA_PAN_SPEED_STEP: f32 = 4.0;

/// The view centre stays this far inside the map.
const CAMERA_BOUNDS_MARGIN: f32 = 6.0;
/// Share of the window's width and height along the border that pans.
pub(crate) const CAMERA_EDGE_PAN_WIDTH: f32 = 0.012;
const ROTATE_KEYS_PER_SECOND: f32 = 1.4;
const ROTATE_PER_PIXEL: f32 = 0.006;
const ZOOM_PER_LINE: f32 = 0.12;
/// How fast the picture catches up with the goal.
const GLIDE_PER_SECOND: f32 = 14.0;

pub(crate) const CAMERA_BOOKMARK_KEYS: [KeyCode; 4] = [
    KeyCode::Digit1,
    KeyCode::Digit2,
    KeyCode::Digit3,
    KeyCode::Digit4,
];

#[derive(Component)]
pub(crate) struct MainCamera;

/// A place the camera looks at.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct CameraView {
    pub(crate) focus: Vec3,
    pub(crate) distance: f32,
    pub(crate) yaw: f32,
}

impl Default for CameraView {
    fn default() -> Self {
        Self {
            focus: Vec3::ZERO,
            distance: CAMERA_DEFAULT_DISTANCE,
            yaw: 0.0,
        }
    }
}

impl CameraView {
    fn clamped(self, bounds: MapBounds) -> Self {
        Self {
            focus: safe_camera_focus(self.focus, bounds),
            distance: safe_camera_distance(self.distance),
            yaw: self.yaw,
        }
    }

    fn transform(self, tilt: f32) -> Transform {
        let turn = Quat::from_rotation_y(self.yaw);
        let back = turn * Vec3::new(0.0, tilt.cos(), tilt.sin());
        Transform::from_translation(self.focus + back * self.distance)
            .looking_at(self.focus, turn * Vec3::NEG_Z)
    }
}

/// Where the camera is heading, and where it is.
#[derive(Resource, Clone, Copy, Default)]
pub(crate) struct RtsCamera {
    pub(crate) goal: CameraView,
    shown: CameraView,
    /// Skip the glide on the next frame.
    jump: bool,
}

impl RtsCamera {
    pub(crate) fn focused_on(focus: Vec3) -> Self {
        let mut camera = Self::default();
        camera.jump_to(CameraView { focus, ..default() });
        camera
    }

    pub(crate) fn jump_to(&mut self, view: CameraView) {
        self.goal = view;
        self.jump = true;
    }

    pub(crate) fn look_at(&mut self, focus: Vec3, bounds: MapBounds) {
        self.jump_to(CameraView { focus, ..self.goal }.clamped(bounds));
    }
}

pub(crate) fn safe_camera_distance(distance: f32) -> f32 {
    distance.clamp(CAMERA_MIN_DISTANCE, CAMERA_MAX_DISTANCE)
}

pub(crate) fn safe_camera_focus(focus: Vec3, bounds: MapBounds) -> Vec3 {
    bounds.clamp_ground_point(focus, CAMERA_BOUNDS_MARGIN)
}

pub(crate) fn battlefield_lens() -> Projection {
    Projection::Perspective(PerspectiveProjection {
        fov: CAMERA_FOV,
        near: 1.0,
        far: 260.0,
        ..default()
    })
}

/// Tone, glow and grading shared by everything rendered in 3D.
pub(crate) fn picture_finish() -> impl Bundle {
    use bevy::core_pipeline::tonemapping::Tonemapping;
    use bevy::light::ShadowFilteringMethod;
    use bevy::post_process::bloom::Bloom;
    use bevy::render::view::{ColorGrading, ColorGradingGlobal, ColorGradingSection};
    (
        bevy::camera::Hdr,
        Tonemapping::AcesFitted,
        Bloom {
            intensity: 0.12,
            ..Bloom::NATURAL
        },
        ShadowFilteringMethod::Gaussian,
        ColorGrading::with_identical_sections(
            ColorGradingGlobal {
                post_saturation: 1.08,
                ..default()
            },
            ColorGradingSection {
                contrast: 1.06,
                ..default()
            },
        ),
    )
}

/// Keys, screen edges, wheel and middle mouse button move the goal.
#[allow(clippy::too_many_arguments)]
pub(crate) fn steer_camera(
    time: Res<Time<Real>>,
    keyboard: Res<ButtonInput<KeyCode>>,
    mouse: Res<ButtonInput<MouseButton>>,
    mut motion: MessageReader<MouseMotion>,
    mut wheel: MessageReader<MouseWheel>,
    windows: Query<&Window, With<PrimaryWindow>>,
    options: Res<MenuOptionsState>,
    menu: Res<MatchMenuState>,
    zones: Res<HudHitZones>,
    bounds: Res<MapBounds>,
    field: Res<TerrainField>,
    buttons: Query<
        (
            &ComputedNode,
            &UiGlobalTransform,
            Option<&InheritedVisibility>,
        ),
        With<Button>,
    >,
    views: Query<(&Camera, &GlobalTransform), With<MainCamera>>,
    mut camera: ResMut<RtsCamera>,
) {
    let Ok(window) = windows.single() else {
        return;
    };
    let dt = time.delta_secs().min(0.1);
    let mut goal = camera.goal;

    let held = |minus: KeyCode, plus: KeyCode| {
        f32::from(keyboard.pressed(plus)) - f32::from(keyboard.pressed(minus))
    };
    let mut pan = Vec2::new(
        held(KeyCode::ArrowLeft, KeyCode::ArrowRight),
        held(KeyCode::ArrowUp, KeyCode::ArrowDown),
    );
    let on_button = cursor_is_over_interactive_button(window, &buttons);
    let edge = edge_pan_width(&options, &menu, on_button);
    if edge > 0.0
        && window.focused
        && let Some(cursor) = window.cursor_position()
    {
        let share = cursor / Vec2::new(window.width(), window.height());
        pan.x += f32::from(share.x > 1.0 - edge) - f32::from(share.x < edge);
        pan.y += f32::from(share.y > 1.0 - edge) - f32::from(share.y < edge);
    }
    let turn = Quat::from_rotation_y(goal.yaw);
    let speed = options.camera_pan_speed * goal.distance / CAMERA_DEFAULT_DISTANCE;
    goal.focus += turn * Vec3::new(pan.x, 0.0, pan.y).clamp_length_max(1.0) * speed * dt;

    goal.yaw += held(KeyCode::BracketLeft, KeyCode::BracketRight) * ROTATE_KEYS_PER_SECOND * dt;
    let dragged: Vec2 = motion.read().map(|event| event.delta).sum();
    if mouse.pressed(MouseButton::Middle) {
        goal.yaw -= dragged.x * ROTATE_PER_PIXEL;
    }

    let lines: f32 = wheel
        .read()
        .map(|event| match event.unit {
            MouseScrollUnit::Line => event.y,
            MouseScrollUnit::Pixel => event.y / 60.0,
        })
        .sum();
    if lines != 0.0 && !menu.visible && !cursor_is_over_hud(window, &zones) {
        let before = goal.distance;
        goal.distance = safe_camera_distance(before * (-lines * ZOOM_PER_LINE).exp());
        // Zooming in moves towards what is under the cursor.
        if goal.distance < before
            && let Some(cursor) = window.cursor_position()
            && let Ok((lens, view)) = views.single()
            && let Ok(ray) = lens.viewport_to_world(view, cursor)
            && let Some(target) = field.raycast(ray.origin, *ray.direction)
        {
            goal.focus += (target - goal.focus).with_y(0.0) * (1.0 - goal.distance / before);
        }
    }

    let goal = goal.clamped(*bounds);
    if goal != camera.goal {
        camera.goal = goal;
    }
}

/// Moves the camera entity after its goal.
pub(crate) fn place_camera(
    time: Res<Time<Real>>,
    options: Res<MenuOptionsState>,
    field: Res<TerrainField>,
    mut camera: ResMut<RtsCamera>,
    mut cameras: Query<&mut Transform, With<MainCamera>>,
) {
    let ground = field.height_at(camera.goal.focus);
    camera.goal.focus.y = ground;
    if camera.jump {
        camera.shown = camera.goal;
        camera.jump = false;
    } else {
        let t = 1.0 - (-GLIDE_PER_SECOND * time.delta_secs()).exp();
        let goal = camera.goal;
        let shown = &mut camera.shown;
        shown.focus = shown.focus.lerp(goal.focus, t);
        shown.distance = shown.distance.lerp(goal.distance, t);
        shown.yaw = shown.yaw.lerp(goal.yaw, t);
    }
    for mut transform in &mut cameras {
        *transform = camera.shown.transform(options.camera_tilt);
    }
}

pub(crate) fn edge_pan_width(
    options: &MenuOptionsState,
    menu: &MatchMenuState,
    on_button: bool,
) -> f32 {
    #[cfg(target_arch = "wasm32")]
    if crate::web_delivery::touch_device() {
        return 0.0;
    }
    if !options.camera_edge_pan || menu.visible || on_button {
        0.0
    } else {
        CAMERA_EDGE_PAN_WIDTH
    }
}

#[derive(Resource, Default)]
pub(crate) struct CameraBookmarks {
    pub(crate) slots: [Option<CameraView>; 4],
}

/// Ctrl+Alt+number stores the view, Alt+number returns to it.
pub(crate) fn handle_camera_bookmark_hotkeys(
    keyboard: &ButtonInput<KeyCode>,
    bookmarks: &mut CameraBookmarks,
    camera: &mut RtsCamera,
    bounds: MapBounds,
    alt: bool,
    ctrl: bool,
) {
    for (slot, key) in bookmarks.slots.iter_mut().zip(CAMERA_BOOKMARK_KEYS) {
        if !alt || !keyboard.just_pressed(key) {
            continue;
        }
        if ctrl {
            *slot = Some(camera.goal);
        } else if let Some(view) = slot {
            camera.jump_to(view.clamped(bounds));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_camera_looks_at_its_focus_from_the_south() {
        let view = CameraView {
            focus: Vec3::new(4.0, 2.0, -3.0),
            ..default()
        };
        let transform = view.transform(CAMERA_DEFAULT_TILT);
        assert!(transform.translation.z > view.focus.z);
        assert!((transform.translation.distance(view.focus) - view.distance).abs() < 1e-3);
        let to_focus = (view.focus - transform.translation).normalize();
        assert!(transform.forward().dot(to_focus) > 0.9999);
        assert!(transform.right().dot(Vec3::X) > 0.9999);
    }

    #[test]
    fn the_view_stays_on_the_map() {
        let bounds = MapBounds::from_size((60.0, 40.0));
        let mut camera = RtsCamera::default();
        camera.look_at(Vec3::new(500.0, 0.0, -500.0), bounds);
        assert!(bounds.contains_ground_point(camera.goal.focus));
    }
}
