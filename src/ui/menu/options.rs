//! The options, as a page and over a battle.

use super::*;

/// Something that the player can set.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Setting {
    Loudness,
    Music,
    Effects,
    Voices,
    ViewSpeed,
    ViewTilt,
    EdgeMoves,
    Shake,
    InterfaceSize,
    Fullscreen,
    Chinese,
    FirstSteps,
}

/// Steps of a slider.
const STEPS: usize = 10;

impl Setting {
    /// The value as a share of its range. Switches are 0 or 1.
    fn share(self, preferences: &Preferences) -> f32 {
        let switch = |is_on: bool| if is_on { 1.0 } else { 0.0 };
        match self {
            Self::Loudness => preferences.master_volume,
            Self::Music => preferences.music_volume,
            Self::Effects => preferences.sfx_volume,
            Self::Voices => preferences.voice_volume,
            Self::ViewSpeed => preferences.camera_pan_speed.remap(
                CAMERA_PAN_SPEED_MIN,
                CAMERA_PAN_SPEED_MAX,
                0.0,
                1.0,
            ),
            Self::ViewTilt => {
                preferences
                    .camera_tilt
                    .remap(CAMERA_TILT_MIN, CAMERA_TILT_MAX, 0.0, 1.0)
            }
            Self::InterfaceSize => preferences.interface_scale.remap(
                INTERFACE_SCALE_MIN,
                INTERFACE_SCALE_MAX,
                0.0,
                1.0,
            ),
            Self::EdgeMoves => switch(preferences.camera_edge_pan),
            Self::Shake => switch(preferences.screen_shake),
            Self::Fullscreen => switch(preferences.fullscreen),
            Self::Chinese => switch(preferences.language == Language::Zh),
            Self::FirstSteps => switch(preferences.first_steps),
        }
    }

    pub(super) fn set(self, preferences: &mut Preferences, share: f32) {
        let share = share.clamp(0.0, 1.0);
        let is_on = share > 0.5;
        match self {
            Self::Loudness => preferences.master_volume = share,
            Self::Music => preferences.music_volume = share,
            Self::Effects => preferences.sfx_volume = share,
            Self::Voices => preferences.voice_volume = share,
            Self::ViewSpeed => {
                preferences.camera_pan_speed =
                    CAMERA_PAN_SPEED_MIN.lerp(CAMERA_PAN_SPEED_MAX, share);
            }
            Self::ViewTilt => {
                preferences.camera_tilt = CAMERA_TILT_MIN.lerp(CAMERA_TILT_MAX, share);
            }
            Self::InterfaceSize => {
                preferences.interface_scale = INTERFACE_SCALE_MIN.lerp(INTERFACE_SCALE_MAX, share);
            }
            Self::EdgeMoves => preferences.camera_edge_pan = is_on,
            Self::Shake => preferences.screen_shake = is_on,
            Self::Fullscreen => preferences.fullscreen = is_on,
            Self::FirstSteps => preferences.first_steps = is_on,
            Self::Chinese => {
                preferences.language = if is_on { Language::Zh } else { Language::En };
            }
        }
    }

    fn glyph(self) -> Glyph {
        match self {
            Self::Loudness => Glyph::Sound,
            Self::Music => Glyph::Music,
            Self::Effects => Glyph::Damage,
            Self::Voices => Glyph::Voice,
            Self::ViewSpeed => Glyph::Speed,
            Self::ViewTilt => Glyph::Camera,
            Self::EdgeMoves => Glyph::Frame,
            Self::Shake => Glyph::Shake,
            Self::InterfaceSize => Glyph::Size,
            Self::Fullscreen => Glyph::Display,
            Self::Chinese => Glyph::Language,
            Self::FirstSteps => Glyph::Objective,
        }
    }

    fn name(self) -> &'static str {
        match self {
            Self::Loudness => t("总音量", "Loudness"),
            Self::Music => t("音乐", "Music"),
            Self::Effects => t("音效", "Effects"),
            Self::Voices => t("语音", "Voices"),
            Self::ViewSpeed => t("镜头速度", "Speed of the view"),
            Self::ViewTilt => t("镜头角度", "Angle of the view"),
            Self::EdgeMoves => t("屏幕边缘移动镜头", "Edge of the screen moves the view"),
            Self::Shake => t("爆炸震动", "Explosions shake the view"),
            Self::InterfaceSize => t("界面大小", "Size of the interface"),
            Self::Fullscreen => t("全屏", "Full screen"),
            Self::Chinese => t("语言", "Language"),
            Self::FirstSteps => t("新手引导", "First steps in the next battle"),
        }
    }

    fn is_slider(self) -> bool {
        matches!(
            self,
            Self::Loudness | Self::Music | Self::Effects | Self::Voices
        ) || matches!(self, Self::ViewSpeed | Self::ViewTilt | Self::InterfaceSize)
    }
}

#[derive(Clone, Debug, PartialEq)]
pub(super) struct Sheet {
    paper: Paper,
    preferences: Preferences,
}

impl Sheet {
    pub(super) fn of(screen: &Screen, preferences: &Preferences) -> Self {
        Self {
            paper: Paper::of(screen),
            preferences: *preferences,
        }
    }

    /// All settings in two columns.
    pub(super) fn draw(&self, page: &mut ChildSpawnerCommands) {
        let paper = &self.paper;
        let columns = Node {
            flex_grow: 1.0,
            align_items: AlignItems::Stretch,
            min_height: px(0),
            ..row(paper.gap)
        };
        page.spawn(columns).with_children(|columns| {
            let node = || Node {
                flex_grow: 1.0,
                flex_basis: px(0),
                ..default()
            };
            section(columns, paper, t("声音", "Sound"), node(), |list| {
                for setting in [
                    Setting::Loudness,
                    Setting::Music,
                    Setting::Effects,
                    Setting::Voices,
                ] {
                    self.draw_setting(list, setting);
                }
            });
            section(
                columns,
                paper,
                t("画面与操作", "View and controls"),
                node(),
                |list| {
                    let mut settings = vec![
                        Setting::ViewSpeed,
                        Setting::ViewTilt,
                        Setting::InterfaceSize,
                        Setting::Shake,
                        Setting::FirstSteps,
                        Setting::Chinese,
                    ];
                    if !paper.is_phone {
                        settings.extend([Setting::EdgeMoves, Setting::Fullscreen]);
                    }
                    for setting in settings {
                        self.draw_setting(list, setting);
                    }
                },
            );
        });
    }

    fn draw_setting(&self, list: &mut ChildSpawnerCommands, setting: Setting) {
        let paper = &self.paper;
        let height = if paper.is_phone { 34.0 } else { 42.0 };
        let share = setting.share(&self.preferences);
        let line = Node {
            width: percent(100),
            height: px(height),
            ..row(8.0)
        };
        list.spawn(line).with_children(|line| {
            line.spawn(glyph_of(setting.glyph(), height * 0.62, ink::MUTED));
            line.spawn(words(setting.name(), Letters::Plain(paper.text), ink::TEXT));
            line.spawn(Node {
                flex_grow: 1.0,
                ..default()
            });
            if setting.is_slider() {
                draw_slider(line, setting, share, height);
                return;
            }
            let (off, on) = match setting {
                Setting::Chinese => ("English", "中文"),
                _ => (t("关", "Off"), t("开", "On")),
            };
            let values = [(off, 0.0), (on, 1.0)].map(|(text, value)| {
                (
                    text.to_string(),
                    MenuAct::Set(setting, value),
                    value == share,
                )
            });
            choice(line, height * 0.84, values, true);
        });
    }
}

/// A row of small plates, each of which sets its own value.
fn draw_slider(line: &mut ChildSpawnerCommands, setting: Setting, share: f32, height: f32) {
    let step = (share * STEPS as f32).round() as usize;
    let width = if height < 40.0 { 15.0 } else { 17.0 };
    line.spawn(Node {
        column_gap: px(0),
        ..row(0.0)
    })
    .with_children(|track| {
        for i in 0..=STEPS {
            // The whole height can be pressed, only a part of it is drawn.
            let place = Node {
                width: px(width),
                height: px(height),
                align_items: AlignItems::Center,
                justify_content: JustifyContent::Center,
                ..default()
            };
            let act = MenuAct::Set(setting, i as f32 / STEPS as f32);
            track
                .spawn((place, Control::new(act)))
                .with_children(|place| {
                    let tall = height * if i == step { 0.66 } else { 0.40 };
                    let node = Node {
                        width: px(width - 4.0),
                        height: px(tall),
                        ..default()
                    };
                    let colour = match i.cmp(&step) {
                        std::cmp::Ordering::Less => ink::GOLD.with_alpha(0.75),
                        std::cmp::Ordering::Equal => ink::GOLD,
                        std::cmp::Ordering::Greater => Color::srgba(1.0, 1.0, 1.0, 0.13),
                    };
                    place.spawn((node, BackgroundColor(colour)));
                });
        }
    });
}

pub(super) fn show(
    mut commands: Commands,
    screen: Res<Screen>,
    preferences: Res<Preferences>,
    bodies: Query<BodyItem<Sheet>, With<PageBody>>,
) {
    let Ok((body, shown)) = bodies.single() else {
        return;
    };
    let sheet = Sheet::of(&screen, &preferences);
    redraw(&mut commands, body, shown, sheet, |parent, sheet| {
        let back = Some(MenuAct::Go(AppScreen::MainMenu).into());
        frame(
            parent,
            &sheet.paper,
            t("选项", "Options"),
            back,
            |_| {},
            |page| sheet.draw(page),
        );
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_setting_keeps_the_value_it_gets() {
        let settings = [
            Setting::Loudness,
            Setting::Music,
            Setting::Effects,
            Setting::Voices,
            Setting::ViewSpeed,
            Setting::ViewTilt,
            Setting::EdgeMoves,
            Setting::Shake,
            Setting::InterfaceSize,
            Setting::Fullscreen,
            Setting::Chinese,
            Setting::FirstSteps,
        ];
        for setting in settings {
            for share in [0.0, 1.0] {
                let mut preferences = Preferences::default();
                setting.set(&mut preferences, share);
                assert!(
                    (setting.share(&preferences) - share).abs() < 1e-3,
                    "{setting:?} {share}"
                );
            }
        }
    }
}
