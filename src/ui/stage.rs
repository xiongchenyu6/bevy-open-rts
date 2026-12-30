//! The interface for tests: the real pages over the real rules, laid out for a window of any size,
//! and a hand that points, presses, touches and types. Nothing is drawn.

use std::time::Duration;

use bevy::{
    ecs::schedule::SingleThreadedExecutor,
    input::touch::TouchPhase,
    render::{RenderPlugin, settings::WgpuSettings},
    time::TimeUpdateStrategy,
    ui::CalculatedClip,
    window::WindowResolution,
};

use super::*;

/// The windows in which everything has to look right: two on a desk, and a phone that lies.
pub(crate) const WINDOWS: [[u32; 2]; 3] = [[1280, 800], [1920, 1080], [844, 390]];
pub(crate) const LANGUAGES: [Language; 2] = [Language::En, Language::Zh];

/// Seconds of one frame.
const FRAME: f32 = 0.05;

pub(crate) struct Stage {
    pub(crate) app: App,
    pub(crate) size: Vec2,
}

/// What was pressed since the last look at it.
#[derive(Resource, Default)]
struct Pressed(Vec<Act>);

/// A box of a page.
pub(crate) struct PageBox {
    pub(crate) frame: Rect,
    /// What stands in it, one below the other.
    parts: Vec<Rect>,
    /// These, and all that can be seen in them.
    pub(crate) all: Vec<Rect>,
}

impl PageBox {
    /// Pixels of its height that nothing makes use of: what is more, between two parts or below the
    /// last, than the space above the first.
    pub(crate) fn waste(&self) -> f32 {
        let above = self
            .parts
            .iter()
            .map(|part| part.min.y - self.frame.min.y)
            .fold(f32::INFINITY, f32::min);
        let mut parts = self.parts.clone();
        parts.sort_by(|a, b| a.min.y.total_cmp(&b.min.y));
        let mut end = self.frame.min.y + above;
        let mut waste = 0.0;
        for part in parts {
            waste += (part.min.y - end - above).max(0.0);
            end = end.max(part.max.y);
        }
        waste + (self.frame.max.y - end - above).abs()
    }
}

/// Something that can be seen, and where it is in the window.
#[derive(Clone, Debug)]
pub(crate) struct Seen<T> {
    pub(crate) what: T,
    pub(crate) frame: Rect,
}

impl Stage {
    /// The main menu.
    pub(crate) fn new(window: [u32; 2], language: Language) -> Self {
        set_current_language(language);
        let mut app = App::new();
        app.add_plugins(
            DefaultPlugins
                .build()
                .disable::<bevy::winit::WinitPlugin>()
                .disable::<bevy::log::LogPlugin>()
                .disable::<bevy::audio::AudioPlugin>()
                .set(asset_plugin())
                .set(RenderPlugin {
                    render_creation: WgpuSettings {
                        backends: None,
                        ..default()
                    }
                    .into(),
                    ..default()
                })
                .set(WindowPlugin {
                    primary_window: Some(Window {
                        resolution: WindowResolution::new(window[0], window[1]),
                        ..default()
                    }),
                    exit_condition: bevy::window::ExitCondition::DontExit,
                    ..default()
                }),
        )
        .insert_resource(TimeUpdateStrategy::ManualDuration(Duration::from_secs_f32(
            FRAME,
        )))
        .init_resource::<Arrivals>()
        .init_resource::<Pressed>();
        add_match(&mut app);
        app.add_plugins(UiPlugin).add_systems(
            Last,
            |mut chosen: MessageReader<Chosen>, mut pressed: ResMut<Pressed>| {
                pressed
                    .0
                    .extend(chosen.read().map(|chosen| chosen.act.clone()));
            },
        );
        let world = app.world_mut();
        world.resource_mut::<Preferences>().language = language;
        // Nobody is asked for rooms.
        world.resource_mut::<OnlineSession>().service_url.clear();
        world.spawn((Camera3d::default(), battlefield_lens(), MainCamera));
        app.finish();
        app.cleanup();
        // The language belongs to this thread.
        let mut schedules = app.world_mut().resource_mut::<Schedules>();
        for (_, schedule) in schedules.iter_mut() {
            schedule.set_executor(SingleThreadedExecutor::new());
        }
        let mut stage = Self {
            app,
            size: Vec2::new(window[0] as f32, window[1] as f32),
        };
        stage.wait_for_fonts();
        stage.go(AppScreen::MainMenu);
        stage
    }

    /// Nothing can be measured without them.
    fn wait_for_fonts(&mut self) {
        let server = self.app.world().resource::<AssetServer>().clone();
        let fonts = FONTS.map(|path| server.load::<Font>(path));
        for _ in 0..2000 {
            self.app.update();
            if fonts.iter().all(|font| server.is_loaded(font)) {
                return;
            }
            std::thread::sleep(Duration::from_millis(2));
        }
        panic!("the fonts do not come");
    }

    /// A skirmish against the computer. One that is over begins anew.
    pub(crate) fn begin_battle(&mut self) {
        let is_there = *self.world().resource::<State<AppScreen>>().get() == AppScreen::InMatch;
        if is_there && self.world().resource::<MatchState>().is_running() {
            self.world().resource_mut::<MatchMenuState>().visible = false;
            self.world()
                .resource_mut::<menu::MenuMemory>()
                .close_options();
            self.frames(3);
            return;
        }
        if is_there {
            self.go(AppScreen::MainMenu);
        }
        self.world().insert_resource(MatchSetupSettings::default());
        self.go(AppScreen::InMatch);
        self.frames(6);
    }

    /// What the player has chosen since the last question.
    pub(crate) fn pressed(&mut self) -> Vec<Act> {
        std::mem::take(&mut self.world().resource_mut::<Pressed>().0)
    }

    pub(crate) fn world(&mut self) -> &mut World {
        self.app.world_mut()
    }

    pub(crate) fn frames(&mut self, count: usize) {
        for _ in 0..count {
            self.app.update();
        }
    }

    pub(crate) fn go(&mut self, screen: AppScreen) {
        self.world()
            .resource_mut::<NextState<AppScreen>>()
            .set(screen);
        self.frames(4);
    }

    /// Everything of one kind that can be seen.
    pub(crate) fn seen<T: Component + Clone>(&mut self) -> Vec<Seen<T>> {
        let world = self.app.world_mut();
        let mut things = world.query::<(
            &T,
            &ComputedNode,
            &UiGlobalTransform,
            &InheritedVisibility,
            Option<&CalculatedClip>,
        )>();
        let things = things.iter(world).filter(|item| item.3.get());
        things
            .filter_map(|(what, node, place, _, clip)| {
                let mut frame = Rect::from_center_size(place.translation, node.size);
                if let Some(clip) = clip {
                    frame = frame.intersect(clip.clip);
                }
                let what = what.clone();
                (!frame.is_empty()).then_some(Seen { what, frame })
            })
            .collect()
    }

    /// The boxes of the pages.
    pub(crate) fn boxes(&mut self) -> Vec<PageBox> {
        let world = self.app.world_mut();
        let mut plates = world.query::<(Entity, &Plate, &InheritedVisibility)>();
        let mut nodes =
            world.query::<(&ComputedNode, &UiGlobalTransform, Option<&CalculatedClip>)>();
        let mut children = world.query::<&Children>();
        let world = &*world;
        let pages = plates
            .iter(world)
            .filter(|(_, plate, visible)| plate.kind == PlateKind::Page && visible.get())
            .map(|(page, ..)| page)
            .collect::<Vec<_>>();
        let mut frames = |things: &[Entity]| {
            let frames = things.iter().filter_map(|thing| {
                let (node, place, clip) = nodes.get(world, *thing).ok()?;
                let frame = Rect::from_center_size(place.translation, node.size);
                Some(clip.map_or(frame, |clip| frame.intersect(clip.clip)))
            });
            frames.collect::<Vec<_>>()
        };
        let mut boxes = Vec::new();
        for page in pages {
            let mut all = children
                .get(world, page)
                .map_or(Vec::new(), |parts| parts.to_vec());
            let parts = frames(&all);
            let mut next = 0;
            while let Some(thing) = all.get(next) {
                if let Ok(parts) = children.get(world, *thing) {
                    all.extend(parts.to_vec());
                }
                next += 1;
            }
            boxes.push(PageBox {
                frame: frames(&[page])[0],
                parts,
                all: frames(&all),
            });
        }
        boxes
    }

    /// What can be pressed or explains itself.
    pub(crate) fn controls(&mut self) -> Vec<Seen<Control>> {
        self.seen()
    }

    /// Where the control is that does this.
    pub(crate) fn find(&mut self, act: impl Into<Act>) -> Option<Rect> {
        let act = act.into();
        let mut controls = self.controls().into_iter();
        controls
            .find(|control| control.what.act == act)
            .map(|control| control.frame)
    }

    /// Where the map of a battle is.
    pub(crate) fn find_map(&mut self) -> Option<Rect> {
        self.frame_of::<hud::MapPicture>()
    }

    /// Where the explanation is that can be read at the moment.
    pub(crate) fn find_tip(&mut self) -> Option<Rect> {
        self.frame_of::<Tooltip>()
    }

    /// Where the player's name is typed.
    pub(crate) fn find_name_field(&mut self) -> Option<Rect> {
        self.frame_of::<Typed>()
    }

    fn frame_of<T: Component>(&mut self) -> Option<Rect> {
        let world = self.app.world_mut();
        let mut things = world
            .query_filtered::<(&ComputedNode, &UiGlobalTransform, &InheritedVisibility), With<T>>();
        let mut things = things.iter(world).filter(|item| item.2.get());
        things
            .next()
            .map(|(node, place, _)| Rect::from_center_size(place.translation, node.size))
    }

    pub(crate) fn point(&mut self, at: Vec2) {
        shot_move_pointer(&mut self.app, at);
    }

    pub(crate) fn mouse(&mut self, button: MouseButton, is_down: bool) {
        shot_press_button(&mut self.app, button, is_down);
        self.frames(1);
    }

    pub(crate) fn finger(&mut self, at: Vec2, phase: TouchPhase) {
        shot_touch(&mut self.app, 1, at, phase);
        self.frames(1);
    }

    pub(crate) fn click(&mut self, at: Vec2) {
        self.point(at);
        self.mouse(MouseButton::Left, true);
        self.mouse(MouseButton::Left, false);
        self.frames(2);
    }

    pub(crate) fn tap(&mut self, at: Vec2) {
        self.finger(at, TouchPhase::Started);
        self.finger(at, TouchPhase::Ended);
        self.frames(2);
    }

    /// Clicks on the control that does this.
    pub(crate) fn press(&mut self, act: impl Into<Act>) {
        let act = act.into();
        let place = self.find(act.clone());
        self.click(
            place
                .unwrap_or_else(|| panic!("{act:?} is not there"))
                .center(),
        );
    }

    pub(crate) fn hold_key(&mut self, key: KeyCode, is_down: bool) {
        shot_press_key(&mut self.app, key, is_down);
        self.frames(1);
    }

    pub(crate) fn key(&mut self, key: KeyCode) {
        self.hold_key(key, true);
        self.hold_key(key, false);
        self.frames(2);
    }

    /// A key with a letter on it.
    pub(crate) fn letter(&mut self, letter: char) {
        for is_down in [true, false] {
            shot_press_letter(&mut self.app, letter, is_down);
            self.frames(1);
        }
        self.frames(2);
    }
}
