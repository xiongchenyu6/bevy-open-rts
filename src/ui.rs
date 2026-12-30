//! Everything a player reads and presses. Screens are built from plates, letters, glyphs and
//! cameos (`style.rs`); whatever can be pressed carries a [`Control`] with the [`Act`] it stands
//! for (`controls.rs`). Each part keeps what it shows as plain data and is built anew when that
//! changes ([`redraw`]).

use crate::*;

mod controls;
mod cursor;
mod glyphs;
mod hud;
mod menu;
mod pieces;
#[cfg(test)]
pub(crate) mod stage;
mod style;
mod tooltip;
pub(crate) use controls::*;
pub(crate) use glyphs::*;
pub(crate) use pieces::*;
pub(crate) use style::*;
pub(crate) use tooltip::*;

/// The screen for which the interface is laid out.
#[derive(Resource, Clone, Copy, Debug, PartialEq)]
pub(crate) struct Screen {
    pub(crate) is_phone: bool,
    /// The player has a keyboard and a mouse at hand.
    pub(crate) has_keys: bool,
    /// In the pixels in which screens are laid out.
    pub(crate) size: Vec2,
    pub(crate) language: Language,
}

impl Default for Screen {
    fn default() -> Self {
        Self::of(Vec2::new(1280.0, 720.0), 1.0).0
    }
}

impl Screen {
    /// The layout for a window of this size, and how much larger it is drawn.
    fn of(window: Vec2, wish: f32) -> (Self, f32) {
        let is_phone = window.min_element() < 520.0;
        let least = if is_phone {
            Vec2::new(780.0, 360.0)
        } else {
            Vec2::new(1280.0, 720.0)
        };
        let fit = (window / least).min_element();
        let scale = (fit * wish).clamp(0.6, 3.0);
        (
            Self {
                is_phone,
                has_keys: !is_phone,
                size: window / scale,
                language: current_language(),
            },
            scale,
        )
    }
}

fn fit_screen(
    windows: Query<&Window, With<PrimaryWindow>>,
    preferences: Res<Preferences>,
    input: Res<PointerInput>,
    mut screen: ResMut<Screen>,
    mut scale: ResMut<UiScale>,
) {
    let Ok(window) = windows.single() else {
        return;
    };
    let (mut new, wanted) = Screen::of(window.size(), preferences.interface_scale);
    new.has_keys &= !input.is_finger;
    screen.set_if_neq(new);
    if (scale.0 - wanted).abs() > 1e-3 {
        scale.0 = wanted;
    }
}

/// What a part of the interface shows at the moment.
#[derive(Component)]
pub(crate) struct Shown<M>(M);

/// Builds the content of `place` anew if `model` is not what it shows already.
pub(crate) fn redraw<M: PartialEq + Send + Sync + 'static>(
    commands: &mut Commands,
    place: Entity,
    shown: Option<&Shown<M>>,
    model: M,
    build: impl FnOnce(&mut ChildSpawnerCommands, &M),
) {
    if shown.is_some_and(|shown| shown.0 == model) {
        return;
    }
    let mut place = commands.entity(place);
    place.despawn_related::<Children>();
    place.with_children(|parent| build(parent, &model));
    place.insert(Shown(model));
}

pub(crate) struct UiPlugin;

impl Plugin for UiPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<Screen>()
            .add_plugins((StylePlugin, ControlsPlugin, TooltipPlugin, PiecesPlugin))
            .add_plugins((menu::MenuPlugin, hud::HudPlugin, cursor::CursorPlugin))
            .add_systems(PreUpdate, fit_screen);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn small_screens_get_the_layout_for_fingers() {
        assert!(Screen::of(Vec2::new(844.0, 390.0), 1.0).0.is_phone);
        assert!(Screen::of(Vec2::new(390.0, 844.0), 1.0).0.is_phone);
        assert!(!Screen::of(Vec2::new(1280.0, 720.0), 1.0).0.is_phone);
        assert!(!Screen::of(Vec2::new(1180.0, 820.0), 1.0).0.is_phone);
    }

    #[test]
    fn the_layout_keeps_its_room_on_every_screen() {
        for window in [
            [844.0, 390.0],
            [667.0, 375.0],
            [1280.0, 720.0],
            [1920.0, 1080.0],
            [3440.0, 1440.0],
        ] {
            let (screen, _) = Screen::of(window.into(), 1.0);
            let least = if screen.is_phone {
                [779.0, 359.0]
            } else {
                [1279.0, 719.0]
            };
            assert!(
                screen.size.cmpge(least.into()).all(),
                "{window:?}: {screen:?}"
            );
        }
    }
}
