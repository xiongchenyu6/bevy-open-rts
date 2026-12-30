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
    DynamicResolution,
    ClearColors,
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
            Self::DynamicResolution => switch(preferences.dynamic_resolution),
            Self::ClearColors => switch(preferences.clear_colors),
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
            Self::DynamicResolution => preferences.dynamic_resolution = is_on,
            Self::ClearColors => preferences.clear_colors = is_on,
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
            Self::DynamicResolution => Glyph::Faster,
            Self::ClearColors => Glyph::Eye,
            Self::InterfaceSize => Glyph::Size,
            Self::Fullscreen => Glyph::Display,
            Self::Chinese => Glyph::Language,
            Self::FirstSteps => Glyph::Objective,
        }
    }

    fn name(self) -> &'static str {
        match self {
            Self::Loudness => t("总音量", "Master volume"),
            Self::Music => t("音乐", "Music"),
            Self::Effects => t("音效", "Effects"),
            Self::Voices => t("语音", "Voices"),
            Self::ViewSpeed => t("镜头速度", "Camera speed"),
            Self::ViewTilt => t("镜头角度", "Camera angle"),
            Self::EdgeMoves => t("屏幕边缘移动镜头", "Scroll at screen edges"),
            Self::Shake => t("爆炸震动", "Camera shake"),
            Self::DynamicResolution => t("动态分辨率", "Dynamic resolution"),
            Self::ClearColors => t("色盲模式", "Color-blind mode"),
            Self::InterfaceSize => t("界面大小", "Interface size"),
            Self::Fullscreen => t("全屏", "Full screen"),
            Self::Chinese => t("语言", "Language"),
            Self::FirstSteps => t("新手引导", "Tutorial in the next battle"),
        }
    }

    /// What it does, where the name does not say it.
    fn hint(self) -> Option<Hint> {
        (self == Self::DynamicResolution).then(|| {
            Hint::new(self.name()).text(t(
                "电脑较慢时，战场用较少的像素绘制，界面保持清晰。",
                "When the computer is slow, the battlefield is drawn with fewer pixels. The interface \
                 stays sharp.",
            ))
        })
    }

    fn is_slider(self) -> bool {
        matches!(
            self,
            Self::Loudness | Self::Music | Self::Effects | Self::Voices
        ) || matches!(self, Self::ViewSpeed | Self::ViewTilt | Self::InterfaceSize)
    }
}

/// A headline, and below it what is pressed and what that does.
type KeyColumn = (&'static str, Vec<(&'static str, &'static str)>);

fn mouse_and_keys() -> Vec<KeyColumn> {
    vec![
        (
            t("镜头与选择", "Camera and selection"),
            vec![
                (t("方向键", "Arrows"), t("移动镜头", "Move the camera")),
                (t("滚轮", "Wheel"), t("缩放镜头", "Zoom")),
                (
                    "[  ]",
                    t(
                        "旋转镜头，也可按住中键拖动",
                        "Rotate the camera, or drag with the middle button",
                    ),
                ),
                (
                    t("空格", "Space"),
                    t("跳转到最近的警报", "Jump to the last alert"),
                ),
                (t("拖动", "Drag"), t("框选单位", "Select units in a box")),
                (
                    t("双击", "Double-click"),
                    t(
                        "选择屏幕上的同类单位",
                        "Select all units of a type on screen",
                    ),
                ),
                (
                    "Tab",
                    t("切换所选的单位种类", "Next unit type in the selection"),
                ),
                ("Ctrl 1-9", t("设定编队", "Create a control group")),
                (
                    "1-9",
                    t(
                        "选择编队，连按两次跳转",
                        "Select the group, twice to jump to it",
                    ),
                ),
                ("F1", t("下一辆空闲工程车", "Next idle worker")),
                ("F2", t("全部战斗单位", "Whole army")),
            ],
        ),
        (
            t("命令", "Orders"),
            vec![
                (
                    t("右键", "Right-click"),
                    t(
                        "移动、攻击、采集、维修、占领",
                        "Move, attack, gather, repair, capture",
                    ),
                ),
                (
                    "Shift",
                    t("排在已有命令之后", "Queue the order behind the others"),
                ),
                (
                    t("Alt 右键", "Alt right-click"),
                    t("跟随目标而不攻击", "Follow the target without attacking"),
                ),
                ("Q", t("攻击移动", "Attack-move")),
                ("W", t("停止", "Stop")),
                ("E", t("坚守", "Hold position")),
                ("R", t("巡逻", "Patrol")),
                ("A", t("散开", "Scatter")),
                (
                    "Q-V",
                    t(
                        "右下角的按钮与键盘上的按键位置一致",
                        "The buttons at the lower right sit where these keys are",
                    ),
                ),
                ("Esc", t("取消，或打开菜单", "Cancel, or open the menu")),
            ],
        ),
        (
            t("基地与战斗", "Base and battle"),
            vec![
                (
                    "R",
                    t("放置前旋转建筑", "Rotate a building before placing it"),
                ),
                (
                    t("Shift 点击", "Shift click"),
                    t(
                        "一次训练五个，或连续放置建筑",
                        "Train five at once, or keep placing buildings",
                    ),
                ),
                (
                    t("右键按钮", "Right-click"),
                    t("取消最后一个训练", "On a unit button: cancel the last one"),
                ),
                (
                    "F10",
                    t("暂停并下达命令", "Pause the battle and give orders"),
                ),
                ("Ctrl S", t("保存", "Save")),
                ("Ctrl L", t("读取存档", "Load")),
                ("PgUp", t("倒回半分钟", "Rewind half a minute")),
                ("PgDn", t("再次前进", "Go forward again")),
            ],
        ),
    ]
}

fn fingers() -> Vec<KeyColumn> {
    vec![
        (
            t("镜头与选择", "Camera and selection"),
            vec![
                (t("单指滑动", "Drag"), t("移动镜头", "Move the camera")),
                (t("双指", "Two fingers"), t("缩放镜头", "Zoom")),
                (t("点按", "Tap"), t("选择", "Select")),
                (
                    t("双击", "Double tap"),
                    t("选择屏幕上的同类单位", "Select all of a type on screen"),
                ),
                (
                    t("按住再滑动", "Hold, then drag"),
                    t("框选单位", "Select units in a box"),
                ),
            ],
        ),
        (
            t("命令", "Orders"),
            vec![
                (
                    t("点按地面", "Tap the ground"),
                    t("所选单位前往", "Send the selected units"),
                ),
                (t("点按敌人", "Tap an enemy"), t("攻击", "Attack it")),
                (
                    t("点按小地图", "Tap the minimap"),
                    t("查看该处，或下达命令", "Look there, or aim an order there"),
                ),
                (
                    t("按住按钮", "Hold a button"),
                    t("显示说明", "Read what it does"),
                ),
            ],
        ),
    ]
}

#[derive(Clone, Debug, PartialEq)]
pub(super) struct Sheet {
    paper: Paper,
    preferences: Preferences,
    /// The list of keys instead of the settings.
    shows_keys: bool,
}

impl Sheet {
    pub(super) fn of(screen: &Screen, preferences: &Preferences, shows_keys: bool) -> Self {
        Self {
            paper: Paper::of(screen),
            preferences: *preferences,
            shows_keys,
        }
    }

    /// The whole page with its way back.
    pub(super) fn draw(&self, parent: &mut ChildSpawnerCommands, back: MenuAct) {
        let paper = &self.paper;
        let switch = |bar: &mut ChildSpawnerCommands| {
            for (keys, glyph, text) in [
                (false, Glyph::Options, t("设置", "Settings")),
                (true, Glyph::Keys, t("操作", "Controls")),
            ] {
                Bar::new(MenuAct::Keys(keys), glyph, text)
                    .lit(keys == self.shows_keys)
                    .draw(bar, auto(), paper.button * 0.84);
            }
        };
        let title = t("选项", "Options");
        frame(parent, paper, title, Some(back.into()), switch, |page| {
            if self.shows_keys {
                self.draw_keys(page);
            } else {
                self.draw_settings(page);
            }
        });
    }

    fn draw_keys(&self, page: &mut ChildSpawnerCommands) {
        let paper = &self.paper;
        let columns = Node {
            flex_grow: 1.0,
            align_items: AlignItems::Stretch,
            min_height: px(0),
            ..row(paper.gap)
        };
        let lists = if paper.has_keys {
            mouse_and_keys()
        } else {
            fingers()
        };
        page.spawn(columns).with_children(|columns| {
            for (title, lines) in lists {
                let node = Node {
                    flex_grow: 1.0,
                    flex_basis: px(0),
                    ..default()
                };
                section(columns, paper, title, node, |list| {
                    for (keys, text) in lines {
                        let line = Node {
                            min_height: px(paper.text * 1.75),
                            ..row(paper.gap)
                        };
                        list.spawn(line).with_children(|line| {
                            let node = Node {
                                width: px(paper.text * 6.4),
                                flex_shrink: 0.0,
                                ..default()
                            };
                            let letters = Letters::Strong(paper.text);
                            line.spawn(node).with_child(words(keys, letters, ink::GOLD));
                            let letters = Letters::Plain(paper.text * 0.94);
                            line.spawn(words(text, letters, ink::TEXT));
                        });
                    }
                });
            }
        });
    }

    /// All settings in two columns.
    fn draw_settings(&self, page: &mut ChildSpawnerCommands) {
        let paper = &self.paper;
        let sound = vec![
            Setting::Loudness,
            Setting::Music,
            Setting::Effects,
            Setting::Voices,
        ];
        let mut picture = vec![Setting::DynamicResolution, Setting::ClearColors];
        let mut handling = vec![
            Setting::ViewSpeed,
            Setting::ViewTilt,
            Setting::InterfaceSize,
            Setting::Shake,
            Setting::FirstSteps,
            Setting::Chinese,
        ];
        let left = if paper.is_phone {
            let both = sound.into_iter().chain(picture).collect::<Vec<_>>();
            vec![(t("声音与画面", "Sound and graphics"), both)]
        } else {
            picture.push(Setting::Fullscreen);
            handling.push(Setting::EdgeMoves);
            vec![
                (t("声音", "Sound"), sound),
                (t("画面", "Graphics"), picture),
            ]
        };
        let right = vec![(t("镜头与操作", "Camera and controls"), handling)];
        let side_by_side = Node {
            flex_grow: 1.0,
            align_items: AlignItems::Stretch,
            min_height: px(0),
            ..row(paper.gap)
        };
        page.spawn(side_by_side).with_children(|page| {
            for sections in [left, right] {
                let column = Node {
                    flex_direction: FlexDirection::Column,
                    row_gap: px(paper.gap),
                    flex_grow: 1.0,
                    flex_basis: px(0),
                    ..default()
                };
                page.spawn(column).with_children(|column| {
                    for (title, settings) in sections {
                        let node = Node {
                            flex_grow: 1.0,
                            ..default()
                        };
                        section(column, paper, title, node, |list| {
                            for setting in settings {
                                self.draw_setting(list, setting);
                            }
                        });
                    }
                });
            }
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
            let values = [(off, 0.0), (on, 1.0)].map(|(text, value)| Value {
                text: text.to_string(),
                act: MenuAct::Set(setting, value),
                is_chosen: value == share,
                hint: setting.hint(),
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
    memory: Res<MenuMemory>,
    bodies: Query<BodyItem<Sheet>, With<PageBody>>,
) {
    let Ok((body, shown)) = bodies.single() else {
        return;
    };
    let sheet = Sheet::of(&screen, &preferences, memory.shows_keys);
    redraw(&mut commands, body, shown, sheet, |parent, sheet| {
        sheet.draw(parent, MenuAct::Go(AppScreen::MainMenu));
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
            Setting::DynamicResolution,
            Setting::ClearColors,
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
