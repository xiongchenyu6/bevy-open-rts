//! Everything that can be pressed. A control is known by what it does, not by the entity that
//! draws it, so a part of the interface may be built anew while a finger rests on it.

use bevy::{
    input_focus::InputFocus,
    text::EditableText,
    ui::{CalculatedClip, ComputedStackIndex},
};

use super::*;

/// Seconds after which a resting finger asks what a control does instead of pressing it.
const FINGER_ASKS_SECONDS: f32 = 0.38;
/// Seconds before the mouse gets an explanation.
const MOUSE_ASKS_SECONDS: f32 = 0.22;

/// What a control does.
#[derive(Clone, Debug, PartialEq)]
pub(crate) enum Act {
    Hud(hud::HudAct),
    Menu(menu::MenuAct),
    /// Only explains itself.
    Nothing,
}

/// A piece of the interface that can be pressed or asked for an explanation.
#[derive(Component, Clone, Debug, PartialEq)]
pub(crate) struct Control {
    pub(crate) act: Act,
    /// Whether it can be pressed now. Its explanation is there anyway.
    pub(crate) is_on: bool,
    pub(crate) hint: Option<Hint>,
}

impl Control {
    pub(crate) fn new(act: impl Into<Act>) -> Self {
        Self {
            act: act.into(),
            is_on: true,
            hint: None,
        }
    }

    pub(crate) fn on(mut self, is_on: bool) -> Self {
        self.is_on = is_on;
        self
    }

    pub(crate) fn hint(mut self, hint: Hint) -> Self {
        self.hint = Some(hint);
        self
    }
}

/// Keeps what lies below it from being pressed.
#[derive(Component)]
pub(crate) struct Lid;

/// A control has been pressed.
#[derive(Message, Clone, Debug)]
pub(crate) struct Chosen {
    pub(crate) act: Act,
    /// With the right button: the opposite, where there is one.
    pub(crate) is_other: bool,
    /// With shift.
    pub(crate) many: bool,
}

/// What mouse or finger do with the controls.
#[derive(Resource, Default)]
pub(crate) struct Hand {
    /// The control under the pointer.
    over: Option<(Entity, Act)>,
    /// The control that was pressed and has not been let go of.
    held: Option<Act>,
    /// Seconds that the pointer has been on this control.
    rest: f32,
    /// The finger got an explanation; lifting it presses nothing.
    is_asking: bool,
}

impl Hand {
    /// Whether the pointer is on something that can be pressed.
    pub(crate) fn is_over_control(&self) -> bool {
        self.over
            .as_ref()
            .is_some_and(|(_, act)| *act != Act::Nothing)
    }

    /// The control under the pointer, if nothing lies over it.
    pub(crate) fn over(&self) -> Option<Entity> {
        self.over.as_ref().map(|(entity, _)| *entity)
    }

    /// The control that has to be explained now.
    pub(crate) fn question(&self, is_finger: bool) -> Option<Entity> {
        let asks = if is_finger {
            self.is_asking
        } else {
            self.rest > MOUSE_ASKS_SECONDS
        };
        self.over
            .as_ref()
            .filter(|_| asks)
            .map(|(entity, _)| *entity)
    }
}

/// Whether the keyboard writes a text at the moment.
#[derive(SystemParam)]
pub(crate) struct Typing<'w, 's> {
    focus: Res<'w, InputFocus>,
    lines: Query<'w, 's, (), With<EditableText>>,
}

impl Typing<'_, '_> {
    pub(crate) fn is_on(&self) -> bool {
        self.focus
            .get()
            .is_some_and(|entity| self.lines.contains(entity))
    }
}

type ControlItem<'a> = (
    Entity,
    Option<&'a Control>,
    Has<Lid>,
    &'a ComputedNode,
    &'a UiGlobalTransform,
    &'a InheritedVisibility,
    &'a ComputedStackIndex,
    Option<&'a CalculatedClip>,
);

/// Finds the control under the pointer and notices when it is pressed.
#[allow(clippy::too_many_arguments)]
fn press_controls(
    time: Res<Time<Real>>,
    windows: Query<&Window, With<PrimaryWindow>>,
    buttons: Res<ButtonInput<MouseButton>>,
    keyboard: Res<ButtonInput<KeyCode>>,
    touches: Res<Touches>,
    input: Res<PointerInput>,
    mut hand: ResMut<Hand>,
    mut chosen: MessageWriter<Chosen>,
    controls: Query<ControlItem, Or<(With<Control>, With<Lid>)>>,
) {
    let scale = windows.single().map_or(1.0, |window| window.scale_factor());
    let hit = input.at.and_then(|at| {
        let at = at * scale;
        controls
            .iter()
            .filter(|(.., node, place, visible, _, clip)| {
                visible.get()
                    && node.contains_point(**place, at)
                    && clip.is_none_or(|clip| clip.clip.contains(at))
            })
            .max_by_key(|(.., index, _)| index.0)
            .and_then(|(entity, control, ..)| Some((entity, control?)))
    });
    let act = hit.map(|(_, control)| &control.act);
    if hand.over.as_ref().map(|(_, act)| act) != act {
        hand.rest = 0.0;
    }
    hand.rest += time.delta_secs();
    hand.over = hit.map(|(entity, control)| (entity, control.act.clone()));

    let is_finger = input.is_finger;
    let (went_down, went_up) = if is_finger {
        (touches.any_just_pressed(), touches.any_just_released())
    } else {
        (
            buttons.just_pressed(MouseButton::Left),
            buttons.just_released(MouseButton::Left),
        )
    };
    if went_down {
        hand.held = act.cloned();
        hand.rest = 0.0;
        hand.is_asking = false;
    }
    if is_finger && hand.held.is_some() && hand.held.as_ref() == act {
        hand.is_asking |= hand.rest > FINGER_ASKS_SECONDS;
    }
    let mut press = |control: &Control, is_other: bool| {
        if control.is_on && control.act != Act::Nothing {
            let many = keyboard.any_pressed([KeyCode::ShiftLeft, KeyCode::ShiftRight]);
            chosen.write(Chosen {
                act: control.act.clone(),
                is_other,
                many,
            });
        }
    };
    if went_up {
        let held = hand.held.take();
        let asked = std::mem::take(&mut hand.is_asking);
        if let Some((_, control)) = hit
            && held.as_ref() == Some(&control.act)
            && !asked
        {
            press(control, false);
        }
        if is_finger {
            hand.over = None;
        }
    }
    if !is_finger
        && buttons.just_pressed(MouseButton::Right)
        && let Some((_, control)) = hit
    {
        press(control, true);
    }
    if input.at.is_none() || touches.any_just_canceled() {
        hand.held = None;
        hand.is_asking = false;
    }
}

/// What is pressed clicks, what is touched ticks.
fn sound_controls(
    hand: Res<Hand>,
    input: Res<PointerInput>,
    controls: Query<&Control>,
    mut chosen: MessageReader<Chosen>,
    mut touched: Local<Option<Act>>,
    mut cues: MessageWriter<Cue>,
) {
    if chosen.read().count() > 0 {
        cues.write(Cue::Sound(Sound::Press));
    }
    let over = hand
        .over
        .as_ref()
        .filter(|_| !input.is_finger)
        .filter(|(entity, act)| {
            *act != Act::Nothing && controls.get(*entity).is_ok_and(|control| control.is_on)
        });
    let act = over.map(|(_, act)| act);
    if act.is_some() && act != touched.as_ref() {
        cues.write(Cue::Sound(Sound::Touch));
    }
    if act != touched.as_ref() {
        *touched = act.cloned();
    }
}

/// Plates light up under the pointer.
fn light_controls(
    hand: Res<Hand>,
    input: Res<PointerInput>,
    mut plates: Query<(&Control, &mut Plate)>,
) {
    for (control, mut plate) in &mut plates {
        let is_over = hand
            .over
            .as_ref()
            .is_some_and(|(_, act)| *act == control.act && *act != Act::Nothing);
        let is_held = hand.held.as_ref() == Some(&control.act);
        let touch = match (is_over && control.is_on, is_held) {
            (true, true) => Touch::Pressed,
            (true, false) if !input.is_finger => Touch::Hovered,
            _ => Touch::None,
        };
        if plate.touch != touch {
            plate.touch = touch;
        }
    }
}

pub(crate) struct ControlsPlugin;

impl Plugin for ControlsPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<Hand>()
            .add_message::<Chosen>()
            .add_systems(PreUpdate, press_controls.after(read_pointer))
            .add_systems(Update, sound_controls)
            .add_systems(
                PostUpdate,
                light_controls.before(bevy::ui::UiSystems::Prepare),
            );
    }
}
