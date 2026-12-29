//! Finding other players, and the room in which they meet.

use bevy::input::keyboard::{Key, KeyboardInput};

use super::*;

/// Signs in the code of a room.
pub(super) const CODE_LENGTH: usize = 8;
const CODE_SIGNS: &str = "0123456789ABCDEF";

/// The page before one is in a room.
#[derive(Clone, Debug, PartialEq)]
pub(super) struct Search {
    paper: Paper,
    name: String,
    code: String,
    status: String,
    is_busy: bool,
    rooms: Vec<Room>,
}

/// An open room as it is listed.
#[derive(Clone, Debug, PartialEq)]
struct Room {
    code: String,
    host: String,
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
            status: session.status.clone(),
        };
        commands.entity(body).remove::<Shown<Search>>();
        redraw(&mut commands, body, table, model, draw_room);
        return;
    }
    let model = Search {
        paper,
        name: session.player_name.clone(),
        code: memory.code.clone(),
        status: session.status.clone(),
        is_busy: session.phase == OnlinePhase::Connecting,
        rooms: session
            .rooms
            .iter()
            .map(|room| Room {
                code: room.room_code.as_str().to_string(),
                host: room.metadata.get("host").cloned().unwrap_or_default(),
            })
            .collect(),
    };
    commands.entity(body).remove::<Shown<setup::Table>>();
    redraw(&mut commands, body, search, model, |parent, search| {
        search.draw(parent)
    });
}

fn draw_room(parent: &mut ChildSpawnerCommands, table: &setup::Table) {
    let paper = &table.paper;
    let back = Some(MenuAct::Online(OnlineRequest::LeaveRoom).into());
    let room = table.room.clone().unwrap_or_default();
    let title = format!("{} {room}", t("房间", "Room"));
    let start =
        |bar: &mut ChildSpawnerCommands| {
            if table.is_host {
                let can_start = table.lobby.can_start();
                let hint = Hint::new(t("开战", "Start")).problem((!can_start).then(|| {
                    t("等待所有玩家准备", "Waiting for everyone to get ready").to_string()
                }));
                Bar::new(
                    MenuAct::Online(OnlineRequest::StartMatch),
                    Glyph::Skirmish,
                    t("开战", "Start"),
                )
                .call()
                .on(can_start)
                .hint(hint)
                .draw(bar, auto(), paper.button);
                return;
            }
            let is_ready =
                table.lobby.seats.get(table.own_seat).is_some_and(|seat| {
                    matches!(seat.occupant, Occupant::Human { ready: true, .. })
                });
            let text = if is_ready {
                t("取消准备", "Not ready")
            } else {
                t("准备", "Ready")
            };
            let act = MenuAct::Setup(LobbyCommand::Ready(!is_ready));
            let bar_ready = Bar::new(act, Glyph::Check, text).lit(is_ready);
            let bar_ready = if is_ready {
                bar_ready
            } else {
                bar_ready.call()
            };
            bar_ready.draw(bar, auto(), paper.button);
        };
    frame(parent, paper, &title, back, start, |page| table.draw(page));
}

impl Search {
    fn draw(&self, parent: &mut ChildSpawnerCommands) {
        let paper = &self.paper;
        let back = Some(MenuAct::Go(AppScreen::MainMenu).into());
        let name = |bar: &mut ChildSpawnerCommands| {
            let hint = Hint::new(t("换一个名字", "Change name"));
            Bar::new(MenuAct::Rename, Glyph::Person, &self.name)
                .hint(hint)
                .draw(bar, auto(), paper.button);
        };
        frame(
            parent,
            paper,
            t("联机对战", "Online"),
            back,
            name,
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
        let most = if paper.is_phone { 4 } else { 8 };
        for room in self.rooms.iter().take(most) {
            let act = MenuAct::Online(OnlineRequest::JoinRoom(room.code.clone()));
            let host = if room.host.is_empty() {
                t("房主", "Host")
            } else {
                &room.host
            };
            Bar::new(act, Glyph::Host, host)
                .note(room.code.clone(), ink::MUTED)
                .on(!self.is_busy)
                .draw(side, percent(100), paper.button);
        }
        if self.rooms.is_empty() {
            let text = t(
                "目前没有开放的房间。",
                "There are no open rooms at the moment.",
            );
            side.spawn(words(text, Letters::Plain(paper.text), ink::MUTED));
        }
        side.spawn(Node {
            flex_grow: 1.0,
            ..default()
        });
        if !self.status.is_empty() {
            side.spawn(words(&self.status, Letters::Plain(paper.text), ink::GOLD));
        }
        side.spawn(row(paper.gap)).with_children(|line| {
            Bar::new(
                MenuAct::Online(OnlineRequest::CreateRoom),
                Glyph::Plus,
                t("创建房间", "Create room"),
            )
            .call()
            .on(!self.is_busy)
            .draw(line, auto(), paper.button);
            Bar::new(
                MenuAct::Online(OnlineRequest::FindRooms),
                Glyph::Refresh,
                t("刷新", "Refresh"),
            )
            .on(!self.is_busy)
            .draw(line, auto(), paper.button);
        });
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
        let pad = if paper.is_phone { 16.0 } else { 32.0 };
        let gap = 5.0;
        let wide = (width - pad - gap * 5.0 - 1.0) / 6.0;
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
        side.spawn(Node {
            flex_grow: 1.0,
            ..default()
        });
        let join = MenuAct::Online(OnlineRequest::JoinRoom(self.code.clone()));
        Bar::new(join, Glyph::Play, t("加入", "Join"))
            .on(self.code.len() == CODE_LENGTH && !self.is_busy)
            .draw(side, percent(100), paper.button);
    }
}

/// The code can be typed as well.
pub(super) fn type_code(
    mut typed: MessageReader<KeyboardInput>,
    session: Res<OnlineSession>,
    mut chosen: MessageWriter<Chosen>,
) {
    for input in typed.read().filter(|input| input.state.is_pressed()) {
        if session.phase != OnlinePhase::Home {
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

/// A name for a player who has not chosen one, another one than `before`.
pub(super) fn another_name(before: &str) -> String {
    const NAMES: [&str; 12] = [
        "Falcon", "Anvil", "Comet", "Badger", "Harrier", "Granite", "Lynx", "Mirage", "Nomad",
        "Raven", "Sabre", "Tundra",
    ];
    let index = NAMES
        .iter()
        .position(|name| before.starts_with(name))
        .map_or(0, |i| i + 1);
    let number = before
        .bytes()
        .fold(17u32, |sum, byte| sum.wrapping_mul(31) + byte as u32)
        % 90;
    format!("{} {}", NAMES[index % NAMES.len()], number + 10)
}
