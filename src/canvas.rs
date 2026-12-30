//! A computer that is too slow for all pixels of the window draws the battlefield on a coarser
//! canvas. The interface stays sharp, and shows the canvas behind everything else.

use bevy::{
    camera::{CameraUpdateSystems, ImageRenderTarget, RenderTarget, visibility::RenderLayers},
    image::ImageSampler,
    render::render_resource::{Extent3d, TextureFormat},
    ui::widget::NodeImageMode,
    window::WindowRef,
};

use crate::*;

/// The speed is judged by the pictures of so many seconds.
const LOOK_SECONDS: f32 = 3.0;
/// A longer break says nothing about the speed: nobody was looking at the game.
const BREAK_SECONDS: f32 = 0.5;
/// A picture that takes longer is too slow.
const SLOW_SECONDS: f32 = 1.0 / 28.0;
/// What a picture should take after that.
const GOOD_SECONDS: f32 = 1.0 / 40.0;
/// The canvas has at least so many pixels for one point of the interface, along a side.
const LEAST_DENSITY: f32 = 0.6;
/// When fewer pixels have not helped, they are tried again after so many looks, then after twice
/// as many.
const REST_LOOKS: u32 = 5;

/// How sharp the battlefield is drawn.
#[derive(Resource, Debug)]
struct Sharpness {
    /// Pixels of the canvas for one of the window, along a side.
    share: f32,
    /// How long each of the last pictures took.
    took: Vec<f32>,
    /// Share and time of a picture before the last change.
    before: Option<(f32, f32)>,
    /// Fewer pixels have not helped. So many looks pass before they are tried again, and so many
    /// the next time.
    rest: u32,
    next_rest: u32,
}

impl Default for Sharpness {
    fn default() -> Self {
        Self {
            share: 1.0,
            took: Vec::new(),
            before: None,
            rest: 0,
            next_rest: REST_LOOKS,
        }
    }
}

impl Sharpness {
    /// A battle begins a little sharper than the last one ended. The computer may have been busy
    /// with something else then.
    fn begin_battle(&mut self) {
        *self = Self {
            share: (self.share * 1.25).min(1.0),
            ..default()
        };
    }

    /// Notes how long a picture took. When that is too long, the next ones get fewer pixels, but
    /// never a smaller share than `least`.
    fn note(&mut self, seconds: f32, least: f32) {
        if seconds > BREAK_SECONDS {
            return;
        }
        self.took.push(seconds);
        if self.took.iter().sum::<f32>() < LOOK_SECONDS {
            return;
        }
        let mut took = std::mem::take(&mut self.took);
        took.sort_by(f32::total_cmp);
        let took = took[took.len() / 2];
        self.rest = self.rest.saturating_sub(1);
        if let Some((share, before)) = self.before.take()
            && took > before * 0.9
        {
            self.share = share;
            self.rest = self.next_rest;
            self.next_rest *= 2;
        }
        if took > SLOW_SECONDS && self.share > least && self.rest == 0 {
            self.before = Some((self.share, took));
            self.share = (self.share * (GOOD_SECONDS / took).sqrt()).max(least);
        }
    }
}

/// What there is besides the canvas: a camera for the interface alone, and the piece of the
/// interface that shows the canvas behind everything else.
#[derive(Component)]
struct CanvasPart;

fn hang_up(commands: &mut Commands, canvas: Handle<Image>) {
    commands.spawn((
        Name::new("Interface camera"),
        CanvasPart,
        Camera2d,
        Camera {
            order: 1,
            ..default()
        },
        Msaa::Off,
        RenderLayers::none(),
    ));
    commands.spawn((
        Name::new("Canvas"),
        CanvasPart,
        ImageNode::new(canvas).with_mode(NodeImageMode::Stretch),
        Node {
            position_type: PositionType::Absolute,
            width: percent(100),
            height: percent(100),
            ..default()
        },
        GlobalZIndex(i32::MIN),
    ));
}

fn blank_canvas() -> Image {
    let mut canvas = Image::new_target_texture(1, 1, TextureFormat::Rgba8UnormSrgb, None);
    canvas.data = None;
    canvas.copy_on_resize = false;
    canvas.sampler = ImageSampler::linear();
    canvas
}

/// Gives the battlefield the pixels that it should have: those of the window, or a canvas.
fn cut_canvas(
    mut commands: Commands,
    sharpness: Res<Sharpness>,
    windows: Query<&Window, With<PrimaryWindow>>,
    mut images: ResMut<Assets<Image>>,
    mut cameras: Query<(&mut RenderTarget, &mut Projection), With<MainCamera>>,
    parts: Query<Entity, With<CanvasPart>>,
) {
    let (Ok(window), Ok((mut target, mut lens))) = (windows.single(), cameras.single_mut()) else {
        return;
    };
    let share = sharpness.share;
    if share == 1.0 {
        if !parts.is_empty() {
            *target = RenderTarget::Window(WindowRef::Primary);
            // The camera looks at its target again.
            lens.set_changed();
            for part in &parts {
                commands.entity(part).despawn();
            }
        }
        return;
    }
    let canvas = match &*target {
        RenderTarget::Image(canvas) => canvas.clone(),
        _ => {
            let handle = images.add(blank_canvas());
            hang_up(&mut commands, handle.clone());
            handle.into()
        }
    };
    let Some(mut image) = images.get_mut(&canvas.handle) else {
        return;
    };
    let size = (window.physical_size().as_vec2() * share).ceil().as_uvec2();
    let size = size.max(UVec2::ONE);
    let density = window.scale_factor() * share;
    if image.size() != size || canvas.scale_factor != density {
        image.resize(Extent3d {
            width: size.x,
            height: size.y,
            ..default()
        });
        *target = RenderTarget::Image(ImageRenderTarget {
            scale_factor: density,
            ..canvas
        });
        lens.set_changed();
    }
}

fn watch_speed(
    time: Res<Time<Real>>,
    flow: Res<MatchFlow>,
    preferences: Res<Preferences>,
    windows: Query<&Window, With<PrimaryWindow>>,
    mut sharpness: ResMut<Sharpness>,
) {
    if !preferences.dynamic_resolution {
        *sharpness = default();
    } else if let Ok(window) = windows.single()
        && !flow.is_behind_curtain()
    {
        let before = sharpness.share;
        let least = (LEAST_DENSITY / window.scale_factor()).min(1.0);
        sharpness.note(time.delta_secs(), least);
        if sharpness.share != before {
            info!(
                "Resolution of the battlefield: {:.0}%",
                sharpness.share * 100.0
            );
        }
    }
}

pub(crate) struct CanvasPlugin;

impl Plugin for CanvasPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<Sharpness>()
            .add_systems(
                OnEnter(AppScreen::InMatch),
                |mut sharpness: ResMut<Sharpness>| sharpness.begin_battle(),
            )
            .add_systems(Update, watch_speed.run_if(in_state(AppScreen::InMatch)))
            .add_systems(PostUpdate, cut_canvas.before(CameraUpdateSystems));
    }
}

#[cfg(test)]
mod tests {
    use bevy::{math::uvec2, window::WindowResolution};

    use super::*;

    /// Plays half a minute on a computer that needs `fixed` seconds for a picture, and `drawing`
    /// seconds more for all pixels of the window.
    fn play(sharpness: &mut Sharpness, fixed: f32, drawing: f32) -> f32 {
        let mut passed = 0.0;
        let mut took = 0.0;
        while passed < 30.0 {
            took = fixed + drawing * sharpness.share.powi(2);
            sharpness.note(took, 0.3);
            passed += took;
        }
        took
    }

    #[test]
    fn a_slow_graphics_card_gets_as_few_pixels_as_it_needs() {
        let mut sharpness = Sharpness::default();
        let took = play(&mut sharpness, 0.006, 0.09);
        assert!(took <= SLOW_SECONDS, "{took}");
        assert!((0.4..0.6).contains(&sharpness.share), "{sharpness:?}");
    }

    #[test]
    fn a_hopeless_computer_still_gets_the_least_of_pixels() {
        let mut sharpness = Sharpness::default();
        play(&mut sharpness, 0.01, 0.45);
        assert_eq!(sharpness.share, 0.3);
    }

    #[test]
    fn the_picture_is_sharp_nearly_all_the_time_when_fewer_pixels_do_not_help() {
        let mut sharpness = Sharpness::default();
        let mut coarse = 0;
        for _ in 0..6000 {
            sharpness.note(0.05, 0.3);
            coarse += i32::from(sharpness.share < 1.0);
        }
        assert!(coarse < 400, "{coarse} of 6000 pictures");
    }

    #[test]
    fn one_wrong_look_does_not_leave_a_slow_computer_with_all_pixels() {
        let mut sharpness = Sharpness::default();
        while sharpness.share == 1.0 {
            sharpness.note(0.1, 0.3);
        }
        while sharpness.share < 1.0 {
            sharpness.note(0.1, 0.3);
        }
        let took = play(&mut sharpness, 0.006, 0.094);
        assert!(took <= SLOW_SECONDS, "{took}");
    }

    #[test]
    fn a_fast_computer_draws_every_pixel_even_if_it_stumbles_now_and_then() {
        let mut sharpness = Sharpness::default();
        for i in 0..2000 {
            sharpness.note(if i % 20 == 0 { 0.3 } else { 0.016 }, 0.3);
        }
        assert_eq!(sharpness.share, 1.0);
    }

    #[test]
    fn a_break_is_not_taken_for_a_slow_picture() {
        let mut sharpness = Sharpness::default();
        for _ in 0..20 {
            sharpness.note(40.0, 0.3);
        }
        assert_eq!(sharpness.share, 1.0);
    }

    #[test]
    fn the_canvas_is_there_as_long_as_it_is_needed() {
        let mut world = World::new();
        world.init_resource::<Assets<Image>>();
        world.init_resource::<Sharpness>();
        let resolution = WindowResolution::new(1600, 900);
        world.spawn((
            Window {
                resolution,
                ..default()
            },
            PrimaryWindow,
        ));
        let camera = (MainCamera, RenderTarget::default(), Projection::default());
        let camera = world.spawn(camera).id();
        let steps = [
            (1.0, None),
            (0.5, Some(uvec2(800, 450))),
            (0.75, Some(uvec2(1200, 675))),
            (1.0, None),
        ];
        for (share, size) in steps {
            world.resource_mut::<Sharpness>().share = share;
            world.run_system_cached(cut_canvas).unwrap();
            let target = world.get::<RenderTarget>(camera).unwrap();
            let canvas = target.as_image().map(|canvas| {
                world
                    .resource::<Assets<Image>>()
                    .get(canvas)
                    .unwrap()
                    .size()
            });
            assert_eq!(canvas, size);
            let parts = world.query::<&CanvasPart>().iter(&world).count();
            assert_eq!(parts, if size.is_some() { 2 } else { 0 });
        }
    }

    #[test]
    fn the_next_battle_begins_a_little_sharper() {
        let mut sharpness = Sharpness {
            share: 0.5,
            rest: 40,
            ..default()
        };
        sharpness.begin_battle();
        assert_eq!((sharpness.share, sharpness.rest), (0.625, 0));
    }
}
