//! Finding other players, and the room in which they meet.

use bevy::input::keyboard::{Key, KeyboardInput};

use super::*;

/// Signs in the code of a room.
pub(super) const CODE_LENGTH: usize = 8;
const CODE_SIGNS: &str = "0123456789ABCDEF";

/// Only a page in a browser has an address that one can pass on.
const HAS_LINK: bool = cfg!(any(target_arch = "wasm32", test));

#[cfg(target_arch = "wasm32")]
pub(super) fn is_code(text: &str) -> bool {
    text.len() == CODE_LENGTH && text.chars().all(|sign| CODE_SIGNS.contains(sign))
}

/// The page before one is in a room.
#[derive(Clone, Debug, PartialEq)]
pub(super) struct Search {
    paper: Paper,
    code: String,
    status: String,
    /// The player is at the door of a room.
    is_busy: bool,
    rooms: Rooms,
}

#[allow(clippy::too_many_arguments)]
pub(super) fn show(
    mut commands: Commands,
    screen: Res<Screen>,
    session: Res<OnlineSession>,
    memory: Res<MenuMemory>,
    bodies: Query<(Entity, Option<&Shown<Search>>, Option<&Shown<setup::Table>>), With<PageBody>>,
) {
    let Ok((body, search, table)) = bodies.single() else {
        return;
    };
    let paper = Paper::of(&screen);
    if let (OnlinePhase::Lobby, Some(lobby), Some(player)) =
        (session.phase, &session.lobby, session.player)
    {
        let model = setup::Table {
            paper,
            lobby: lobby.clone(),
            own_seat: lobby.seat_of(player).unwrap_or(usize::MAX),
            is_host: session.is_host,
            room: session.room_code().map(str::to_string),
            has_copied_link: memory.has_copied_link,
            status: session.status.clone(),
        };
        commands.entity(body).remove::<Shown<Search>>();
        redraw(&mut commands, body, table, model, draw_room);
        return;
    }
    let model = Search {
        paper,
        code: memory.code.clone(),
        status: session.status.clone(),
        is_busy: session.phase == OnlinePhase::Connecting,
        rooms: session.rooms.clone(),
    };
    commands.entity(body).remove::<Shown<setup::Table>>();
    redraw(&mut commands, body, search, model, |parent, search| {
        search.draw(parent)
    });
}

fn draw_room(parent: &mut ChildSpawnerCommands, table: &setup::Table) {
    let paper = &table.paper;
    let back = Some(MenuAct::Online(OnlineRequest::LeaveRoom).into());
    let title = format!(
        "{} {}",
        t("房间", "Room"),
        table.room.as_deref().unwrap_or_default()
    );
    let seat = table.lobby.seats.get(table.own_seat);
    let is_ready =
        seat.is_some_and(|seat| matches!(seat.occupant, Occupant::Human { ready: true, .. }));
    let start = |bar: &mut ChildSpawnerCommands| {
        let obstacle = table.lobby.obstacle().map(|obstacle| obstacle.text());
        // What is wrong with the connection matters most.
        let (text, colour) = if !table.status.is_empty() {
            (table.status.clone(), ink::BAD)
        } else if table.is_host {
            (obstacle.clone().unwrap_or_default(), ink::GOLD)
        } else if is_ready {
            let text = t("等房主开战。", "The host starts the match.");
            (text.into(), ink::TEXT)
        } else {
            (String::new(), ink::TEXT)
        };
        if !text.is_empty() {
            // The picture behind the page is too bright for such small letters.
            let node = Node {
                height: px(paper.button * 0.7),
                padding: UiRect::horizontal(px(paper.gap)),
                ..row(0.0)
            };
            bar.spawn((node, Plate::new(PlateKind::Well)))
                .with_children(|plate| {
                    plate.spawn(words(text, Letters::Plain(paper.text), colour));
                });
        }
        if HAS_LINK {
            let (glyph, text) = if table.has_copied_link {
                (Glyph::Check, t("已复制", "Copied"))
            } else {
                (Glyph::Online, t("复制链接", "Copy link"))
            };
            Bar::new(MenuAct::CopyLink, glyph, text)
                .hint(Hint::new(t("复制链接", "Copy link")).text(t(
                    "朋友打开链接就能找到这个房间。",
                    "It brings a friend right to this room.",
                )))
                .draw(bar, auto(), paper.button);
        }
        if table.is_host {
            Bar::new(
                MenuAct::Online(OnlineRequest::StartMatch),
                Glyph::Skirmish,
                t("开战", "Start"),
            )
            .call()
            .on(obstacle.is_none())
            .draw(bar, auto(), paper.button);
            return;
        }
        let text = if is_ready {
            t("取消准备", "Not ready")
        } else {
            t("准备", "Ready")
        };
        let act = MenuAct::Setup(LobbyCommand::Ready(!is_ready));
        let ready = Bar::new(act, Glyph::Check, text).lit(is_ready);
        let ready = if is_ready { ready } else { ready.call() };
        ready.draw(bar, auto(), paper.button);
    };
    frame(parent, paper, &title, back, start, |page| table.draw(page));
}

impl Search {
    /// The code is complete.
    fn can_join(&self) -> bool {
        self.code.len() == CODE_LENGTH && !self.is_busy
    }

    fn draw(&self, parent: &mut ChildSpawnerCommands) {
        let paper = &self.paper;
        let back = if self.is_busy {
            MenuAct::Online(OnlineRequest::LeaveRoom)
        } else {
            MenuAct::Go(AppScreen::MainMenu)
        };
        frame(
            parent,
            paper,
            t("联机对战", "Online"),
            Some(back.into()),
            // The box for the name lies there.
            |_| {},
            |page| {
                let sides = Node {
                    flex_grow: 1.0,
                    align_items: AlignItems::Stretch,
                    min_height: px(0),
                    ..row(paper.gap)
                };
                page.spawn(sides).with_children(|sides| {
                    let node = Node {
                        flex_grow: 1.0,
                        flex_basis: px(0),
                        ..default()
                    };
                    section(
                        sides,
                        paper,
                        t("开放的房间", "Open rooms"),
                        node,
                        |side| {
                            self.draw_rooms(side);
                        },
                    );
                    let width = if paper.is_phone { 268.0 } else { 380.0 };
                    let node = Node {
                        width: px(width),
                        flex_shrink: 0.0,
                        align_self: AlignSelf::FlexStart,
                        ..default()
                    };
                    section(sides, paper, t("房间码", "Room code"), node, |side| {
                        self.draw_keys(side, width);
                    });
                });
            },
        );
    }

    fn draw_rooms(&self, side: &mut ChildSpawnerCommands) {
        let paper = &self.paper;
        let space = Node {
            flex_grow: 1.0,
            min_height: px(0),
            ..column(paper.gap * 0.6)
        };
        side.spawn(space).with_children(|space| match &self.rooms {
            _ if self.is_busy => {
                self.draw_state(space, Glyph::Online, &self.status, "");
            }
            Rooms::Unknown => {
                let text = t("正在查找房间…", "Looking for open rooms…");
                self.draw_state(space, Glyph::Refresh, text, "");
            }
            Rooms::Unreachable => {
                let head = t("连不上联机服务", "The online service can't be reached");
                let text = t(
                    "请检查网络。游戏每隔几秒会再试一次。",
                    "Check your connection. The game tries again every few seconds.",
                );
                self.draw_state(space, Glyph::RadarOff, head, text);
            }
            Rooms::Listed(rooms) if rooms.is_empty() => {
                let head = t(
                    "现在没有开放的房间",
                    "Nobody is waiting for a match right now",
                );
                let text = t(
                    "创建一个房间等人加入，或者把房间码发给朋友。\n新房间会自动出现在这里。",
                    "Create a room and wait for somebody, or send its code to a friend.\nNew rooms \
                     appear here by themselves.",
                );
                self.draw_state(space, Glyph::Online, head, text);
            }
            Rooms::Listed(rooms) => self.draw_list(space, rooms),
        });
        side.spawn(row(paper.gap)).with_children(|line| {
            if self.is_busy {
                let cancel = MenuAct::Online(OnlineRequest::LeaveRoom);
                Bar::new(cancel, Glyph::Cancel, t("取消", "Cancel")).draw(
                    line,
                    auto(),
                    paper.button,
                );
                return;
            }
            let create = Bar::new(
                MenuAct::Online(OnlineRequest::CreateRoom),
                Glyph::Plus,
                t("创建房间", "Create room"),
            );
            // Whoever has a code wants to go in there.
            let create = if self.can_join() {
                create
            } else {
                create.call()
            };
            create.draw(line, auto(), paper.button);
            line.spawn(words(&self.status, Letters::Plain(paper.text), ink::GOLD));
        });
    }

    /// Why there is no list.
    fn draw_state(&self, space: &mut ChildSpawnerCommands, glyph: Glyph, head: &str, text: &str) {
        let size = self.paper.text;
        let middle = Node {
            flex_grow: 1.0,
            align_items: AlignItems::Center,
            justify_content: JustifyContent::Center,
            ..column(size * 0.5)
        };
        space.spawn(middle).with_children(|middle| {
            middle.spawn(glyph_of(glyph, (size * 2.6).round(), ink::MUTED));
            middle.spawn(words(head, Letters::Strong(size * 1.25), ink::TEXT));
            if !text.is_empty() {
                let words = words(text, Letters::Plain(size), ink::MUTED);
                let width = Node {
                    max_width: px(size * 26.0),
                    ..default()
                };
                middle.spawn((width, TextLayout::justify(Justify::Center), words));
            }
        });
    }

    fn draw_list(&self, space: &mut ChildSpawnerCommands, rooms: &[OpenRoom]) {
        let paper = &self.paper;
        let most = if paper.is_phone { 4 } else { 8 };
        for room in rooms.iter().take(most) {
            let act = MenuAct::Online(OnlineRequest::JoinRoom(room.code.clone()));
            let note = if room.is_other_version {
                t("其他版本", "other version").to_string()
            } else {
                let people = if room.people == 1 {
                    t("人", "player")
                } else {
                    t("人", "players")
                };
                format!("{} {people} · {}", room.people, room.code)
            };
            Bar::new(act, Glyph::Host, &room.host)
                .note(note, ink::MUTED)
                .on(!room.is_other_version)
                .draw(space, percent(100), paper.button);
        }
    }

    /// The code, and keys for it: on a phone there is no keyboard.
    fn draw_keys(&self, side: &mut ChildSpawnerCommands, width: f32) {
        let paper = &self.paper;
        let field = Node {
            width: percent(100),
            height: px(paper.button),
            justify_content: JustifyContent::Center,
            ..row(6.0)
        };
        side.spawn((field, Plate::new(PlateKind::Well)))
            .with_children(|field| {
                for i in 0..CODE_LENGTH {
                    let sign = self.code.chars().nth(i);
                    let text = sign.unwrap_or('·').to_string();
                    let colour = if sign.is_some() {
                        ink::GOLD
                    } else {
                        ink::FAINT
                    };
                    field.spawn(words(text, Letters::Title(paper.button * 0.72), colour));
                }
            });
        let gap = 5.0;
        let wide = (width - paper.pad().x * 2.0 - gap * 5.0 - 1.0) / 6.0;
        let tall = if paper.is_phone { 32.0 } else { 44.0 };
        let keys = Node {
            flex_wrap: FlexWrap::Wrap,
            row_gap: px(gap),
            ..row(gap)
        };
        side.spawn(keys).with_children(|keys| {
            let key = |keys: &mut ChildSpawnerCommands, act: MenuAct, sign: Option<char>| {
                let width = if sign.is_some() {
                    wide
                } else {
                    wide * 2.0 + gap
                };
                let node = Node {
                    width: px(width),
                    height: px(tall),
                    align_items: AlignItems::Center,
                    justify_content: JustifyContent::Center,
                    ..default()
                };
                let key = (node, Plate::new(PlateKind::Button), Control::new(act));
                keys.spawn(key).with_children(|key| match sign {
                    Some(sign) => {
                        key.spawn(words(sign, Letters::Strong(tall * 0.54), ink::TEXT));
                    }
                    None => {
                        key.spawn(glyph_of(Glyph::Back, tall * 0.56, ink::TEXT));
                    }
                });
            };
            for sign in CODE_SIGNS.chars() {
                key(keys, MenuAct::Code(sign), Some(sign));
            }
            key(keys, MenuAct::Uncode, None);
        });
        let join = MenuAct::Online(OnlineRequest::JoinRoom(self.code.clone()));
        Bar::new(join, Glyph::Play, t("加入", "Join"))
            .call()
            .on(self.can_join())
            .draw(side, percent(100), paper.button);
    }
}

/// The code can be typed as well.
pub(super) fn type_code(
    mut typed: MessageReader<KeyboardInput>,
    session: Res<OnlineSession>,
    typing: Typing,
    mut chosen: MessageWriter<Chosen>,
) {
    for input in typed.read().filter(|input| input.state.is_pressed()) {
        if session.phase != OnlinePhase::Home || typing.is_on() {
            continue;
        }
        let act = match &input.logical_key {
            Key::Backspace => MenuAct::Uncode,
            Key::Character(text) => {
                let sign = text
                    .to_uppercase()
                    .chars()
                    .next()
                    .filter(|sign| CODE_SIGNS.contains(*sign));
                let Some(sign) = sign else {
                    continue;
                };
                MenuAct::Code(sign)
            }
            _ => continue,
        };
        chosen.write(Chosen {
            act: act.into(),
            is_other: false,
            many: false,
        });
    }
}
