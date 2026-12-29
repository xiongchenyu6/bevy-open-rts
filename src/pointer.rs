//! What the player points at. Mouse and finger do the same things here: click, order, draw a
//! frame, move and zoom the view. Pieces of the interface keep the battlefield from noticing.

use crate::*;

/// Interface pieces that carry this cover the battlefield.
#[derive(Component)]
pub(crate) struct CoversBattlefield;

/// A mouse that moves further than this while pressed draws a frame.
const MOUSE_SLACK_PX: f32 = 6.0;
const FINGER_SLACK_PX: f32 = 12.0;
/// A finger that rests this long before it moves draws a frame instead of moving the view.
const HOLD_SECONDS: f32 = 0.32;
/// Room beside a thing in which it can still be hit, per metre from the camera.
const MOUSE_REACH: f32 = 0.010;
const FINGER_REACH: f32 = 0.028;

/// What the player did in this frame. Places are logical pixels of the window. Systems take what
/// they use up.
#[derive(Resource, Default, Debug)]
pub(crate) struct PointerInput {
    pub(crate) at: Option<Vec2>,
    pub(crate) is_finger: bool,
    /// Where the mouse was seen last. It stays there while fingers are used.
    mouse_at: Option<Vec2>,
    /// The pointer is over the interface.
    pub(crate) covered: bool,
    /// Left click or short touch on the battlefield.
    pub(crate) click: Option<Vec2>,
    /// Right click on the battlefield.
    pub(crate) order: Option<Vec2>,
    /// An order for a place on the minimap.
    pub(crate) order_on_map: Option<Vec3>,
    /// The frame that is being drawn.
    pub(crate) frame: Option<Rect>,
    /// A frame that has just been finished.
    pub(crate) framed: Option<Rect>,
    /// Way of the finger that moves the view, in pixels.
    pub(crate) pan: Vec2,
    /// How much further apart two fingers are than in the last frame.
    pub(crate) spread: f32,
    press: Option<Press>,
}

#[derive(Debug)]
struct Press {
    start: Vec2,
    covered: bool,
    seconds: f32,
    gesture: Gesture,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Gesture {
    Click,
    Frame,
    Pan,
    Zoom,
}

/// Where the fingers are: place and movement of each.
type Fingers = Vec<(Vec2, Vec2)>;

impl PointerInput {
    fn next_frame(&mut self) {
        *self = Self {
            at: self.at,
            is_finger: self.is_finger,
            mouse_at: self.mouse_at,
            covered: self.covered,
            press: self.press.take(),
            ..default()
        };
    }

    /// Goes to the finger as long as there is one, and back to the mouse when that moves.
    fn follow(&mut self, finger: Option<Vec2>, mouse: Option<Vec2>) {
        if finger.is_some() {
            self.is_finger = true;
        } else if mouse != self.mouse_at {
            self.is_finger = false;
        }
        self.mouse_at = mouse;
        self.at = if self.is_finger { finger } else { mouse };
    }

    fn mouse(&mut self, at: Vec2, button: &ButtonInput<MouseButton>) {
        let covered = self.covered;
        if button.just_pressed(MouseButton::Left) {
            self.press = Some(Press::new(at, covered));
        }
        if button.just_pressed(MouseButton::Right) && !covered {
            self.order = Some(at);
        }
        let Some(press) = &mut self.press else {
            return;
        };
        if at.distance(press.start) >= MOUSE_SLACK_PX {
            press.gesture = Gesture::Frame;
        }
        if button.pressed(MouseButton::Left) {
            self.frame = press.frame(at);
        } else {
            self.release(at);
        }
    }

    fn fingers(&mut self, fingers: &Fingers, lifted: Option<Vec2>, dt: f32) {
        match fingers.as_slice() {
            [] => {
                if let Some(at) = lifted {
                    self.release(at);
                }
                self.press = None;
            }
            [(at, moved)] => {
                let covered = self.covered;
                let press = self.press.get_or_insert_with(|| Press::new(*at, covered));
                press.seconds += dt;
                if press.gesture == Gesture::Click && at.distance(press.start) >= FINGER_SLACK_PX {
                    press.gesture = if press.seconds >= HOLD_SECONDS {
                        Gesture::Frame
                    } else {
                        Gesture::Pan
                    };
                }
                self.frame = press.frame(*at);
                if press.gesture == Gesture::Pan && !press.covered {
                    self.pan = *moved;
                }
            }
            [(a, a_moved), (b, b_moved), ..] => {
                let press = self.press.get_or_insert_with(|| Press::new(*a, false));
                press.gesture = Gesture::Zoom;
                if !press.covered {
                    self.pan = (*a_moved + *b_moved) * 0.5;
                    let before = (*a - *a_moved).distance(*b - *b_moved).max(1.0);
                    self.spread = a.distance(*b) / before - 1.0;
                }
            }
        }
    }

    fn release(&mut self, at: Vec2) {
        let Some(press) = self.press.take().filter(|press| !press.covered) else {
            return;
        };
        match press.gesture {
            Gesture::Click => self.click = Some(at),
            Gesture::Frame => self.framed = press.frame(at),
            Gesture::Pan | Gesture::Zoom => {}
        }
    }
}

impl Press {
    fn new(start: Vec2, covered: bool) -> Self {
        Self {
            start,
            covered,
            seconds: 0.0,
            gesture: Gesture::Click,
        }
    }

    fn frame(&self, at: Vec2) -> Option<Rect> {
        (self.gesture == Gesture::Frame && !self.covered)
            .then(|| Rect::from_corners(self.start, at))
    }
}

/// Reads mouse and fingers at the start of the frame.
pub(crate) fn read_pointer(
    time: Res<Time<Real>>,
    buttons: Res<ButtonInput<MouseButton>>,
    touches: Res<Touches>,
    windows: Query<&Window, With<PrimaryWindow>>,
    covers: Query<
        (&ComputedNode, &UiGlobalTransform, &InheritedVisibility),
        With<CoversBattlefield>,
    >,
    mut input: ResMut<PointerInput>,
) {
    let Ok(window) = windows.single() else {
        return;
    };
    input.next_frame();
    let fingers = touches
        .iter()
        .map(|touch| (touch.position(), touch.delta()))
        .collect::<Fingers>();
    let lifted = touches
        .iter_just_released()
        .next()
        .map(|touch| touch.position());
    let finger = fingers.first().map(|finger| finger.0).or(lifted);
    input.follow(finger, window.cursor_position());
    input.covered = input.at.is_some_and(|at| {
        let at = at * window.scale_factor();
        covers
            .iter()
            .any(|(node, place, visible)| visible.get() && node.contains_point(*place, at))
    });
    match input.at {
        _ if input.is_finger => input.fingers(&fingers, lifted, time.delta_secs()),
        Some(at) => input.mouse(at, &buttons),
        None => input.press = None,
    }
}

/// Finds what is under a place on the screen.
#[derive(SystemParam)]
pub(crate) struct BattlePointer<'w, 's> {
    pub(crate) input: ResMut<'w, PointerInput>,
    cameras: Query<'w, 's, (&'static Camera, &'static GlobalTransform), With<MainCamera>>,
}

impl BattlePointer<'_, '_> {
    /// The place on the ground under the pointer, if the interface does not cover it.
    pub(crate) fn ground(&self, field: &TerrainField) -> Option<Vec3> {
        let at = self.input.at.filter(|_| !self.input.covered)?;
        self.ground_at(at, field)
    }

    pub(crate) fn ground_at(&self, at: Vec2, field: &TerrainField) -> Option<Vec3> {
        let ray = self.ray(at)?;
        field.raycast(ray.origin, *ray.direction)
    }

    /// Where a place on the battlefield is on the screen, if it is visible there.
    pub(crate) fn on_screen(&self, place: Vec3) -> Option<Vec2> {
        let (camera, view) = self.cameras.single().ok()?;
        let at = camera.world_to_viewport(view, place).ok()?;
        let size = camera.logical_viewport_size()?;
        (at.min_element() >= 0.0 && at.x <= size.x && at.y <= size.y).then_some(at)
    }

    /// The thing that a place on the screen hits, or else the one it misses least. Things are
    /// given with their place and radius.
    pub(crate) fn pick<T>(
        &self,
        at: Vec2,
        things: impl IntoIterator<Item = (T, Vec3, f32)>,
    ) -> Option<T> {
        let ray = self.ray(at)?;
        let reach = if self.input.is_finger {
            FINGER_REACH
        } else {
            MOUSE_REACH
        };
        things
            .into_iter()
            .filter_map(|(thing, foot, radius)| {
                let (gap, along) = pass(ray, foot, radius);
                (gap <= reach * along).then_some(((gap.max(0.0), along), thing))
            })
            .min_by(|(a, _), (b, _)| a.0.total_cmp(&b.0).then(a.1.total_cmp(&b.1)))
            .map(|(_, thing)| thing)
    }

    fn ray(&self, at: Vec2) -> Option<Ray3d> {
        let (camera, view) = self.cameras.single().ok()?;
        camera.viewport_to_world(view, at).ok()
    }
}

/// How far a ray passes from the shape of an upright thing, and how far away that is.
fn pass(ray: Ray3d, foot: Vec3, radius: f32) -> (f32, f32) {
    let height = 0.4 + radius * 1.1;
    (0..4)
        .map(|i| {
            let point = foot + Vec3::Y * (height * i as f32 / 3.0);
            let along = (point - ray.origin).dot(*ray.direction);
            (point.distance(ray.get_point(along)) - radius * 0.85, along)
        })
        .fold(
            (f32::MAX, 0.0),
            |best, next| if next.0 < best.0 { next } else { best },
        )
}

#[cfg(test)]
mod tests {
    use super::*;

    fn finger(input: &mut PointerInput, at: Vec2, moved: Vec2, dt: f32) {
        input.next_frame();
        input.fingers(&vec![(at, moved)], None, dt);
    }

    fn lift(input: &mut PointerInput, at: Vec2) {
        input.next_frame();
        input.fingers(&Vec::new(), Some(at), 0.016);
    }

    #[test]
    fn a_short_touch_is_a_click() {
        let mut input = PointerInput::default();
        let at = Vec2::new(200.0, 100.0);
        finger(&mut input, at, Vec2::ZERO, 0.05);
        assert_eq!(input.click, None);
        lift(&mut input, at);
        assert_eq!(input.click, Some(at));
    }

    #[test]
    fn a_finger_that_moves_at_once_moves_the_view() {
        let mut input = PointerInput::default();
        finger(&mut input, Vec2::splat(100.0), Vec2::ZERO, 0.016);
        finger(
            &mut input,
            Vec2::new(140.0, 100.0),
            Vec2::new(40.0, 0.0),
            0.016,
        );
        assert_eq!(input.pan, Vec2::new(40.0, 0.0));
        lift(&mut input, Vec2::new(140.0, 100.0));
        assert_eq!((input.click, input.framed), (None, None));
    }

    #[test]
    fn a_finger_that_rests_first_draws_a_frame() {
        let mut input = PointerInput::default();
        finger(&mut input, Vec2::splat(100.0), Vec2::ZERO, 0.4);
        finger(&mut input, Vec2::splat(180.0), Vec2::splat(80.0), 0.016);
        assert_eq!(input.pan, Vec2::ZERO);
        lift(&mut input, Vec2::splat(180.0));
        assert_eq!(
            input.framed,
            Some(Rect::from_corners(Vec2::splat(100.0), Vec2::splat(180.0)))
        );
    }

    #[test]
    fn two_fingers_zoom_and_never_click() {
        let mut input = PointerInput::default();
        input.fingers(&vec![(Vec2::new(100.0, 0.0), Vec2::ZERO)], None, 0.016);
        input.next_frame();
        let pair = vec![
            (Vec2::new(100.0, 0.0), Vec2::ZERO),
            (Vec2::new(300.0, 0.0), Vec2::new(100.0, 0.0)),
        ];
        input.fingers(&pair, None, 0.016);
        assert!((input.spread - 1.0).abs() < 1e-4);
        lift(&mut input, Vec2::new(100.0, 0.0));
        assert_eq!(input.click, None);
    }

    #[test]
    fn a_lifted_finger_does_not_wake_the_resting_mouse() {
        let mut input = PointerInput::default();
        let (mouse, finger) = (Some(Vec2::splat(30.0)), Some(Vec2::splat(200.0)));
        let mut at = |finger, mouse| {
            input.follow(finger, mouse);
            input.at
        };
        assert_eq!(at(None, mouse), mouse);
        assert_eq!(at(finger, mouse), finger);
        assert_eq!(at(None, mouse), None);
        let moved = Some(Vec2::splat(31.0));
        assert_eq!(at(None, moved), moved);
    }

    #[test]
    fn the_interface_keeps_clicks_to_itself() {
        let mut buttons = ButtonInput::default();
        let mut input = PointerInput {
            covered: true,
            ..default()
        };
        buttons.press(MouseButton::Left);
        input.mouse(Vec2::splat(50.0), &buttons);
        buttons.clear();
        buttons.release(MouseButton::Left);
        input.next_frame();
        input.covered = false;
        input.mouse(Vec2::splat(50.0), &buttons);
        assert_eq!(input.click, None);
    }

    #[test]
    fn a_ray_hits_the_body_and_not_only_the_feet() {
        let direction = Dir3::new(Vec3::new(0.0, -0.8, -0.6)).unwrap();
        let chest = Vec3::new(0.0, 1.0, 0.0);
        let ray = Ray3d::new(chest - *direction * 30.0, direction);
        assert!(pass(ray, Vec3::ZERO, 1.0).0 < 0.0);
        assert!(pass(ray, Vec3::new(3.0, 0.0, 0.0), 1.0).0 > 1.5);
    }
}
