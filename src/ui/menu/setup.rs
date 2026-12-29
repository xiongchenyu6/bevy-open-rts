//! Who fights whom on which map: the setup of a skirmish, and the room before an online match.

use super::*;

/// What the table of a room shows.
#[derive(Clone, Debug, PartialEq)]
pub(super) struct Table {
    pub(super) paper: Paper,
    pub(super) lobby: Lobby,
    /// The seat of the player at this machine.
    pub(super) own_seat: usize,
    /// They may change the map and the other seats.
    pub(super) is_host: bool,
    /// The code of the room, for an online match.
    pub(super) room: Option<String>,
    pub(super) status: String,
}

pub(super) fn show(
    mut commands: Commands,
    screen: Res<Screen>,
    memory: Res<MenuMemory>,
    bodies: Query<BodyItem<Table>, With<PageBody>>,
) {
    let Ok((body, shown)) = bodies.single() else {
        return;
    };
    let table = Table {
        paper: Paper::of(&screen),
        lobby: memory.lobby.clone(),
        own_seat: 0,
        is_host: true,
        room: None,
        status: String::new(),
    };
    redraw(&mut commands, body, shown, table, |parent, table| {
        let back = MenuAct::Go(AppScreen::MainMenu);
        let start = |bar: &mut ChildSpawnerCommands| {
            let can_start = table.lobby.has_two_sides();
            let mut start = Bar::new(MenuAct::StartSkirmish, Glyph::Skirmish, t("开战", "Start"));
            if !can_start {
                start = start.hint(Hint::new(t("开战", "Start")).problem(Some(
                    t("至少需要两个阵营的玩家", "At least two sides are needed").to_string(),
                )));
            }
            start
                .call()
                .on(can_start)
                .draw(bar, auto(), table.paper.button);
        };
        frame(
            parent,
            &table.paper,
            t("遭遇战", "Skirmish"),
            Some(back.into()),
            start,
            |page| {
                table.draw(page);
            },
        );
    });
}

impl Table {
    pub(super) fn draw(&self, page: &mut ChildSpawnerCommands) {
        let paper = &self.paper;
        let room = paper.body();
        page.spawn(Node {
            flex_grow: 1.0,
            align_items: AlignItems::Stretch,
            min_height: px(0),
            ..row(paper.gap)
        })
        .with_children(|sides| {
            // The map keeps its square, so its side follows from the height of the page.
            let list = if paper.is_phone { 0.0 } else { 118.0 };
            let plan =
                (room.y - list - if paper.is_phone { 66.0 } else { 96.0 }).min(room.x * 0.36);
            let node = Node {
                width: px(plan + if paper.is_phone { 16.0 } else { 32.0 }),
                ..default()
            };
            section(sides, paper, "", node, |side| self.draw_map(side, plan));
            let node = Node {
                flex_grow: 1.0,
                min_width: px(0),
                ..default()
            };
            section(sides, paper, "", node, |side| {
                self.draw_seats(side);
                side.spawn(Node {
                    flex_grow: 1.0,
                    ..default()
                });
                self.draw_rules(side);
            });
        });
    }

    /// The chosen map with the starts of the players, and the others to choose from.
    fn draw_map(&self, side: &mut ChildSpawnerCommands, plan: f32) {
        let paper = &self.paper;
        let map = self.lobby.map();
        let step = |by: usize| {
            let count = SKIRMISH_MAPS.len();
            let index = SKIRMISH_MAPS
                .iter()
                .position(|other| other.id == map.id)
                .unwrap_or(0);
            MenuAct::Setup(LobbyCommand::Map(SKIRMISH_MAPS[(index + by) % count].id))
        };
        let badge = if paper.is_phone { 18.0 } else { 26.0 };
        draw_plan(side, map, plan, |start| {
            let seat = self.lobby.seats.get(start)?;
            let colour = player_color(seat.color);
            seat.occupant.plays().then_some((colour, badge))
        });
        side.spawn(Node {
            width: percent(100),
            ..row(6.0)
        })
        .with_children(|line| {
            let small = if paper.is_phone { 30.0 } else { 36.0 };
            if self.is_host {
                let hint = Hint::new(t("上一张地图", "Previous map"));
                Cell::new(step(SKIRMISH_MAPS.len() - 1), Face::Sign(Glyph::Left), hint)
                    .draw(line, small, None);
            }
            let middle = Node {
                flex_grow: 1.0,
                align_items: AlignItems::Center,
                ..column(0.0)
            };
            line.spawn(middle).with_children(|names| {
                let name = localized_map_name(map);
                names.spawn(words(name, Letters::Strong(paper.text * 1.1), ink::TEXT));
                let about = format!("{} {}", map.players, t("个出生点", "starts"));
                names.spawn(words(about, Letters::Plain(paper.text * 0.82), ink::MUTED));
            });
            if self.is_host {
                let hint = Hint::new(t("下一张地图", "Next map"));
                Cell::new(step(1), Face::Sign(Glyph::Right), hint).draw(line, small, None);
            }
        });
        if paper.is_phone {
            return;
        }
        // One pixel less than there is: a row that fits exactly wraps on scaled screens.
        let small = ((plan - 3.0 * 6.0 - 1.0) / 4.0).min(52.0);
        side.spawn(Node {
            flex_wrap: FlexWrap::Wrap,
            row_gap: px(6),
            ..row(6.0)
        })
        .with_children(|line| {
            for other in SKIRMISH_MAPS.iter() {
                let node = Node {
                    width: px(small),
                    height: px(small),
                    padding: UiRect::all(px(3)),
                    ..default()
                };
                let hint = Hint::new(localized_map_name(other)).fact(
                    Glyph::Person,
                    other.players.to_string(),
                    ink::TEXT,
                );
                let act = MenuAct::Setup(LobbyCommand::Map(other.id));
                let control = Control::new(act).on(self.is_host).hint(hint);
                let plate = Plate::new(PlateKind::Cell).lit(other.id == map.id);
                line.spawn((node, plate, control)).with_children(|cell| {
                    let inside = Node {
                        width: percent(100),
                        height: percent(100),
                        ..default()
                    };
                    cell.spawn((inside, MapPlan(other.id)));
                });
            }
        });
    }

    fn draw_seats(&self, side: &mut ChildSpawnerCommands) {
        let paper = &self.paper;
        let height = if paper.is_phone { 31.0 } else { 46.0 };
        let gap = if paper.is_phone { 3.0 } else { 6.0 };
        let list = Node {
            width: percent(100),
            flex_wrap: FlexWrap::Wrap,
            row_gap: px(gap),
            justify_content: JustifyContent::SpaceBetween,
            ..default()
        };
        side.spawn(list).with_children(|list| {
            for index in 0..self.lobby.seats.len() {
                self.draw_seat(list, index, height);
            }
        });
    }

    /// Many seats stand in two columns on a phone.
    fn is_narrow(&self) -> bool {
        self.paper.is_phone && self.lobby.seats.len() > 5
    }

    fn draw_seat(&self, list: &mut ChildSpawnerCommands, index: usize, height: f32) {
        let seat = &self.lobby.seats[index];
        let is_own = index == self.own_seat;
        let is_human = matches!(seat.occupant, Occupant::Human { .. });
        let may_change = is_own || (self.is_host && !is_human);
        let small = height - 6.0;
        let (width, gap) = match (self.is_narrow(), self.paper.is_phone) {
            (true, _) => (49.4, 3.0),
            (_, true) => (100.0, 5.0),
            _ => (100.0, 10.0),
        };
        let line = Node {
            width: percent(width),
            height: px(height),
            padding: UiRect::axes(px(5), px(0)),
            ..row(gap)
        };
        list.spawn((line, Plate::new(PlateKind::Well)))
            .with_children(|line| {
                let colour = player_color(seat.color);
                let next = self.lobby.next_color(index).unwrap_or(seat.color);
                let act = MenuAct::Setup(LobbyCommand::Color {
                    seat: index,
                    color: next,
                });
                let node = Node {
                    width: px(small),
                    height: px(small),
                    flex_shrink: 0.0,
                    align_items: AlignItems::Center,
                    justify_content: JustifyContent::Center,
                    border_radius: BorderRadius::all(px(4)),
                    ..default()
                };
                let plays = seat.occupant.plays();
                let shown = if plays {
                    colour
                } else {
                    Color::srgba(1.0, 1.0, 1.0, 0.06)
                };
                let hint =
                    Hint::new(t("颜色", "Colour")).text(t("点击更换。", "Click for another one."));
                let control = Control::new(act).on(may_change && plays).hint(hint);
                line.spawn((node, BackgroundColor(shown), control))
                    .with_children(|badge| {
                        let text = (index + 1).to_string();
                        badge.spawn(words(text, Letters::Strong(small * 0.62), ink::TEXT));
                    });

                self.draw_occupant(line, index, small, may_change && !is_own);
                line.spawn(Node {
                    flex_grow: 1.0,
                    ..default()
                });
                if !plays {
                    return;
                }
                for faction in SkirmishFaction::ALL {
                    let act = MenuAct::Setup(LobbyCommand::Faction {
                        seat: index,
                        faction,
                    });
                    let hint = Hint::new(faction.label()).text(character(faction));
                    let mut cell = Cell::new(act, Face::Sign(emblem(faction)), hint);
                    cell.is_on = may_change;
                    cell.is_lit = seat.faction == faction;
                    cell.is_faded = seat.faction != faction && !may_change;
                    cell.light = accent(Some(faction));
                    cell.draw(line, small, None);
                }
                let next = (seat.alliance + 1) % self.lobby.seats.len();
                let act = MenuAct::Setup(LobbyCommand::Alliance {
                    seat: index,
                    alliance: next,
                });
                let hint = Hint::new(t("队伍", "Team")).text(t(
                    "同一字母的玩家是盟友。",
                    "Players with the same letter are allies.",
                ));
                let node = Node {
                    width: px(small * 1.1),
                    height: px(small),
                    align_items: AlignItems::Center,
                    justify_content: JustifyContent::Center,
                    ..default()
                };
                let control = Control::new(act).on(may_change).hint(hint);
                line.spawn((node, Plate::new(PlateKind::Button), control))
                    .with_children(|cell| {
                        let letter = (b'A' + seat.alliance as u8) as char;
                        cell.spawn(words(letter, Letters::Strong(small * 0.62), ink::TEXT));
                    });
            });
    }

    /// Who sits there. A press puts somebody else on the seat.
    fn draw_occupant(
        &self,
        line: &mut ChildSpawnerCommands,
        index: usize,
        height: f32,
        may_change: bool,
    ) {
        let (glyph, name, colour) = match &self.lobby.seats[index].occupant {
            Occupant::Human {
                name,
                ready,
                connected,
                ..
            } => {
                let glyph = match (*connected, self.room.is_some(), *ready) {
                    (false, ..) => Glyph::Refresh,
                    (true, true, true) => Glyph::Good,
                    _ => Glyph::Person,
                };
                let name = if self.room.is_some() {
                    name.clone()
                } else {
                    t("你", "You").into()
                };
                (glyph, name, ink::TEXT)
            }
            Occupant::Ai(difficulty) => {
                (Glyph::Computer, difficulty.label().to_string(), ink::TEXT)
            }
            Occupant::Open => (Glyph::Plus, t("等待玩家", "Open").to_string(), ink::GOLD),
            Occupant::Closed => (Glyph::Minus, t("关闭", "Closed").to_string(), ink::FAINT),
        };
        let node = Node {
            width: px(height * if self.is_narrow() { 3.2 } else { 4.6 }),
            height: px(height),
            padding: UiRect::axes(px(height * 0.24), px(0)),
            ..row(height * 0.22)
        };
        let content = |cell: &mut ChildSpawnerCommands| {
            cell.spawn(glyph_of(glyph, (height * 0.58).round(), colour));
            cell.spawn(words(
                name,
                Letters::Strong((height * 0.52).round()),
                colour,
            ));
        };
        if !may_change {
            line.spawn(node).with_children(content);
            return;
        }
        let act = MenuAct::Setup(self.lobby.next_occupant(index, self.room.is_some()));
        let hint = Hint::new(t("对手", "Opponent")).text(t(
            "点击切换电脑难度或关闭此位置。",
            "Click for a stronger computer, or to close the seat.",
        ));
        line.spawn((
            node,
            Plate::new(PlateKind::Button),
            Control::new(act).hint(hint),
        ))
        .with_children(content);
    }

    fn draw_rules(&self, side: &mut ChildSpawnerCommands) {
        let paper = &self.paper;
        let height = paper.button * 0.76;
        side.spawn(Node {
            flex_wrap: FlexWrap::Wrap,
            row_gap: px(6),
            ..row(if paper.is_phone { 10.0 } else { 26.0 })
        })
        .with_children(|rules| {
            rules.spawn(row(8.0)).with_children(|line| {
                line.spawn(glyph_of(Glyph::Ore, height * 0.66, ink::GOLD));
                let values = STARTING_RESOURCES.iter().enumerate().map(|(i, resources)| {
                    let act = MenuAct::Setup(LobbyCommand::StartingResources(i));
                    (
                        resources.label().to_string(),
                        act,
                        i == self.lobby.starting_resources,
                    )
                });
                choice(line, height, values, self.is_host);
            });
            rules.spawn(row(8.0)).with_children(|line| {
                line.spawn(glyph_of(Glyph::Objective, height * 0.66, ink::GOLD));
                let values = VictoryCondition::ALL.into_iter().map(|condition| {
                    let act = MenuAct::Setup(LobbyCommand::Victory(condition));
                    (
                        condition.label().to_string(),
                        act,
                        condition == self.lobby.victory,
                    )
                });
                choice(line, height, values, self.is_host);
            });
            if !self.status.is_empty() {
                rules.spawn(words(&self.status, Letters::Plain(paper.text), ink::MUTED));
            }
        });
    }
}

/// How a faction fights, in one line.
pub(super) fn character(faction: SkirmishFaction) -> &'static str {
    match faction {
        SkirmishFaction::Alliance => t(
            "火炮威力更大、射程更远。建筑会自行修复。",
            "Its guns hit harder and reach further. Its buildings repair themselves.",
        ),
        SkirmishFaction::Demon => t(
            "重装甲与火焰。部队便宜且会自愈。",
            "Heavy armour and fire. Its units are cheap and heal themselves.",
        ),
        SkirmishFaction::Chaos => t(
            "速度与能量。所有单位都有护盾。",
            "Speed and energy. All its units carry shields.",
        ),
    }
}

pub(super) fn emblem(faction: SkirmishFaction) -> Glyph {
    match faction {
        SkirmishFaction::Alliance => Glyph::EmblemAlliance,
        SkirmishFaction::Demon => Glyph::EmblemDemon,
        SkirmishFaction::Chaos => Glyph::EmblemChaos,
    }
}

/// A map from above with a badge at each start that has a colour.
pub(super) fn draw_plan(
    parent: &mut ChildSpawnerCommands,
    map: &'static SkirmishMapDef,
    side: f32,
    badge: impl Fn(usize) -> Option<(Color, f32)>,
) {
    let node = Node {
        width: px(side),
        height: px(side),
        flex_shrink: 0.0,
        ..default()
    };
    parent.spawn((node, MapPlan(map.id))).with_children(|plan| {
        // The longer side of the map fills the picture.
        let size = Vec2::from(map.size);
        let metre = side / size.max_element();
        let corner = (Vec2::splat(side) - size * metre) * 0.5;
        for (i, start) in map.spawn_points.iter().enumerate() {
            let Some((colour, width)) = badge(i) else {
                continue;
            };
            let at = corner + Vec2::from(*start) * metre - width * 0.5;
            let node = Node {
                position_type: PositionType::Absolute,
                left: px(at.x),
                top: px(at.y),
                width: px(width),
                height: px(width),
                align_items: AlignItems::Center,
                justify_content: JustifyContent::Center,
                border: UiRect::all(px(1.5)),
                border_radius: BorderRadius::all(percent(50)),
                ..default()
            };
            let rim = BorderColor::all(Color::WHITE);
            plan.spawn((node, BackgroundColor(colour), rim))
                .with_children(|badge| {
                    let text = (i + 1).to_string();
                    badge.spawn(words(text, Letters::Strong(width * 0.66), ink::TEXT));
                });
        }
    });
}
