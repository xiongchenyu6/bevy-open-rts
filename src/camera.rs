//! The battlefield camera: a long lens looking down from the south. Input moves the goal in
//! [`RtsCamera`]; the picture glides after it.

use bevy::input::mouse::{MouseMotion, MouseScrollUnit, MouseWheel};

use crate::*;

/// Vertical field of view. A long lens keeps sizes comparable across the screen.
pub(crate) const CAMERA_FOV: f32 = 0.49;

/// Metres from the camera to the ground it looks at.
pub(crate) const CAMERA_MIN_DISTANCE: f32 = 18.0;
pub(crate) const CAMERA_DEFAULT_DISTANCE: f32 = 34.0;
pub(crate) const CAMERA_MAX_DISTANCE: f32 = 62.0;

/// Radians away from looking straight down; the player's choice in the options.
pub(crate) const CAMERA_DEFAULT_TILT: f32 = 0.60;
pub(crate) const CAMERA_TILT_MIN: f32 = 0.35;
pub(crate) const CAMERA_TILT_MAX: f32 = 0.85;

/// Metres per second at the default distance.
pub(crate) const CAMERA_DEFAULT_PAN_SPEED: f32 = 28.0;
pub(crate) const CAMERA_PAN_SPEED_MIN: f32 = 12.0;
pub(crate) const CAMERA_PAN_SPEED_MAX: f32 = 60.0;

/// The view centre stays this far inside the map.
const CAMERA_BOUNDS_MARGIN: f32 = 6.0;
/// Share of the window's width and height along the border that pans.
const CAMERA_EDGE_PAN_WIDTH: f32 = 0.012;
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
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub(crate) struct CameraView {
    #[serde(with = "as_numbers")]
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
    pub(crate) fn is_finite(&self) -> bool {
        self.focus.is_finite() && self.distance.is_finite() && self.yaw.is_finite()
    }

    pub(crate) fn clamped(self, bounds: MapBounds) -> Self {
        Self {
            focus: safe_camera_focus(self.focus, bounds),
            distance: safe_camera_distance(self.distance),
            yaw: self.yaw,
        }
    }

    /// From what it looks at to the camera.
    fn back(self, tilt: f32) -> Vec3 {
        Quat::from_rotation_y(self.yaw) * Vec3::new(0.0, tilt.cos(), tilt.sin()) * self.distance
    }

    fn transform(self, tilt: f32) -> Transform {
        let turn = Quat::from_rotation_y(self.yaw);
        Transform::from_translation(self.focus + self.back(tilt))
            .looking_at(self.focus, turn * Vec3::NEG_Z)
    }

    /// Moved over the ground until the camera sees `place` in this direction.
    fn seeing(self, place: Vec3, direction: Vec3, tilt: f32) -> Self {
        let back = self.back(tilt);
        let height = self.focus.y + back.y - place.y;
        let eye = place - direction * (height / -direction.y);
        Self {
            focus: eye - back,
            ..self
        }
    }
}

/// What fingers hold: the ground under them, and how far apart they were at which distance.
#[derive(Clone, Copy, Debug)]
struct Held {
    place: Vec3,
    apart: Option<f32>,
    distance: f32,
}

/// Where the camera is heading, and where it is.
#[derive(Resource, Clone, Copy, Default)]
pub(crate) struct RtsCamera {
    pub(crate) goal: CameraView,
    shown: CameraView,
    /// Skip the glide on the next frame.
    jump: bool,
    held: Option<Held>,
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

    /// What it shows in this frame.
    pub(crate) fn view(&self) -> CameraView {
        self.shown
    }

    pub(crate) fn look_at(&mut self, focus: Vec3, bounds: MapBounds) {
        self.jump_to(CameraView { focus, ..self.goal }.clamped(bounds));
    }

    /// Fingers hold the ground: what was under them when they took it stays there, whether they
    /// move or rest.
    fn follow(
        &mut self,
        grip: Grip,
        pointer: &BattlePointer,
        tilt: f32,
        field: &TerrainField,
        bounds: MapBounds,
    ) -> Option<()> {
        let is_same_grip = |held: &Held| held.apart.is_some() == grip.apart.is_some();
        let held = match self.held.filter(is_same_grip) {
            Some(held) => held,
            None => {
                // The picture stops where it is.
                self.goal = self.shown;
                Held {
                    place: pointer.ground_at(grip.from, field)?,
                    apart: grip.apart,
                    distance: self.goal.distance,
                }
            }
        };
        let closer = grip.apart.zip(held.apart);
        let closer = closer.map_or(1.0, |(now, before)| now.max(1.0) / before.max(1.0));
        let wanted = CameraView {
            distance: safe_camera_distance(held.distance / closer),
            ..self.goal
        };
        let wanted = wanted.seeing(held.place, *pointer.ray(grip.at)?.direction, tilt);
        let view = wanted.clamped(bounds);
        // At the edge of the map the ground slips through the fingers, and they take hold anew.
        self.held = Some(Held {
            place: held.place + view.focus - wanted.focus,
            apart: grip.apart,
            distance: view.distance,
        });
        self.jump_to(view);
        Some(())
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

/// Keys, screen edges, wheel and middle mouse button move the goal; fingers move the ground.
#[allow(clippy::too_many_arguments)]
pub(crate) fn steer_camera(
    time: Res<Time<Real>>,
    keyboard: Res<ButtonInput<KeyCode>>,
    mouse: Res<ButtonInput<MouseButton>>,
    mut motion: MessageReader<MouseMotion>,
    mut wheel: MessageReader<MouseWheel>,
    windows: Query<&Window, With<PrimaryWindow>>,
    preferences: Res<Preferences>,
    menu: Res<MatchMenuState>,
    pointer: BattlePointer,
    bounds: Res<MapBounds>,
    field: Res<TerrainField>,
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
    let input = &pointer.input;
    if preferences.camera_edge_pan
        && window.focused
        && !menu.visible
        && !input.is_finger
        && let Some(at) = input.at
    {
        let share = at / Vec2::new(window.width(), window.height());
        let edge = CAMERA_EDGE_PAN_WIDTH;
        pan.x += f32::from(share.x > 1.0 - edge) - f32::from(share.x < edge);
        pan.y += f32::from(share.y > 1.0 - edge) - f32::from(share.y < edge);
    }
    let turn = Quat::from_rotation_y(goal.yaw);
    let speed = preferences.camera_pan_speed * goal.distance / CAMERA_DEFAULT_DISTANCE;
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
    if lines != 0.0 && !menu.visible && !input.covered {
        let before = goal.distance;
        goal.distance = safe_camera_distance(before * (-lines * ZOOM_PER_LINE).exp());
        // Zooming in moves towards what is under the pointer.
        if goal.distance < before
            && let Some(target) = pointer.ground(&field)
        {
            goal.focus += (target - goal.focus).with_y(0.0) * (1.0 - goal.distance / before);
        }
    }

    let goal = goal.clamped(*bounds);
    if goal != camera.goal {
        camera.goal = goal;
    }

    let follows = input.grip.and_then(|grip| {
        let tilt = preferences.camera_tilt;
        camera.follow(grip, &pointer, tilt, &field, *bounds)
    });
    if follows.is_none() && camera.held.is_some() {
        camera.held = None;
    }
}

/// Moves the camera entity after its goal.
pub(crate) fn place_camera(
    time: Res<Time<Real>>,
    preferences: Res<Preferences>,
    field: Res<TerrainField>,
    mut camera: ResMut<RtsCamera>,
    mut cameras: Query<&mut Transform, With<MainCamera>>,
) {
    // While fingers hold the ground, hills under the middle of the picture do not lift it.
    if camera.held.is_none() {
        let ground = field.height_at(camera.goal.focus);
        camera.goal.focus.y = ground;
    }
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
        *transform = camera.shown.transform(preferences.camera_tilt);
    }
}

#[derive(Resource, Default)]
pub(crate) struct CameraBookmarks {
    pub(crate) slots: [Option<CameraView>; 4],
}

/// Ctrl+Alt+number stores the view, Alt+number returns to it.
pub(crate) fn use_camera_bookmarks(
    keyboard: Res<ButtonInput<KeyCode>>,
    bounds: Res<MapBounds>,
    mut bookmarks: ResMut<CameraBookmarks>,
    mut camera: ResMut<RtsCamera>,
) {
    let alt = keyboard.any_pressed([KeyCode::AltLeft, KeyCode::AltRight]);
    let ctrl = keyboard.any_pressed([KeyCode::ControlLeft, KeyCode::ControlRight]);
    for (slot, key) in bookmarks.slots.iter_mut().zip(CAMERA_BOOKMARK_KEYS) {
        if !alt || !keyboard.just_pressed(key) {
            continue;
        }
        if ctrl {
            *slot = Some(camera.goal);
        } else if let Some(view) = slot {
            camera.jump_to(view.clamped(*bounds));
        }
    }
}

#[cfg(test)]
mod tests {
    use bevy::{ecs::system::RunSystemOnce, input::touch::TouchPhase};

    use super::*;
    use crate::testing::*;

    /// What the player sees at a place on the screen.
    fn ground_under(game: &mut Battle, at: Vec2) -> Vec3 {
        let find = move |pointer: BattlePointer, field: Res<TerrainField>| {
            pointer.ground_at(at, &field).expect("the ground is there")
        };
        game.app.world_mut().run_system_once(find).unwrap()
    }

    /// Fingers do this, and the next picture comes.
    fn touch(game: &mut Battle, phase: TouchPhase, fingers: &[Vec2]) {
        for (finger, at) in fingers.iter().enumerate() {
            shot_touch(&mut game.app, finger as u64, *at, phase);
        }
        game.app.update();
    }

    #[track_caller]
    fn assert_same_place(a: Vec3, b: Vec3) {
        assert!(a.distance(b) < 0.1, "{a} is not {b}");
    }

    /// Everything that fingers do with the view has to come out the same at every pace.
    fn fingers_hold_the_ground(frame: f32) {
        use TouchPhase::{Ended, Moved, Started};
        let mut game = Battle::whole_game(frame);
        game.app
            .world_mut()
            .resource_mut::<Preferences>()
            .first_steps = false;
        shot_start_match(&mut game.app, "dust_basin").unwrap();
        game.wait_for("the battle", shot_match_runs);
        shot_look(&mut game.app, 0.0, 0.0, 36.0);
        game.run(1.0);

        let start = Vec2::new(500.0, 300.0);
        let step = Vec2::new(24.0, 10.0);
        let held = ground_under(&mut game, start + step.normalize() * FINGER_SLACK_PX);
        touch(&mut game, Started, &[start]);
        for i in 1..=10 {
            let at = start + step * i as f32;
            touch(&mut game, Moved, &[at]);
            assert_same_place(ground_under(&mut game, at), held);
        }
        let end = start + step * 10.0;
        game.run(1.5);
        assert_same_place(ground_under(&mut game, end), held);
        touch(&mut game, Ended, &[end]);
        game.run(1.0);
        assert_same_place(ground_under(&mut game, end).with_y(0.0), held.with_y(0.0));

        // All of it between two pictures.
        let held = ground_under(&mut game, start + step.normalize() * FINGER_SLACK_PX);
        shot_touch(&mut game.app, 7, start, Started);
        shot_touch(&mut game.app, 7, end, Moved);
        shot_touch(&mut game.app, 7, end, Ended);
        game.app.update();
        assert_same_place(ground_under(&mut game, end), held);
        assert_eq!(game.resource::<PointerInput>().click, None);

        let pair = |middle: Vec2, apart: f32| [middle - apart * 0.5, middle + apart * 0.5];
        let distance = |game: &Battle| game.resource::<RtsCamera>().view().distance;
        game.run(1.0);
        let before = distance(&game);
        let held = ground_under(&mut game, start);
        touch(&mut game, Started, &pair(start, 100.0));
        for i in 1..=5 {
            let middle = start + step * i as f32;
            touch(&mut game, Moved, &pair(middle, 100.0 + 10.0 * i as f32));
            assert_same_place(ground_under(&mut game, middle), held);
        }
        game.run(1.5);
        assert_same_place(ground_under(&mut game, start + step * 5.0), held);
        let after = distance(&game);
        assert!((before / after - 1.5).abs() < 0.01, "{before} -> {after}");
    }

    #[test]
    fn fingers_hold_the_ground_on_a_slow_phone() {
        fingers_hold_the_ground(1.0 / 5.0);
    }

    #[test]
    fn fingers_hold_the_ground_at_thirty_pictures_a_second() {
        fingers_hold_the_ground(1.0 / 30.0);
    }

    #[test]
    fn fingers_hold_the_ground_on_a_fast_screen() {
        fingers_hold_the_ground(1.0 / 120.0);
    }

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
