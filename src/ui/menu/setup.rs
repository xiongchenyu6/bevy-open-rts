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
    /// The player has copied the link to it.
    pub(super) has_copied_link: bool,
    /// What is wrong with the connection.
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
        has_copied_link: false,
        status: String::new(),
    };
    redraw(&mut commands, body, shown, table, |parent, table| {
        let back = MenuAct::Go(AppScreen::MainMenu);
        let start = |bar: &mut ChildSpawnerCommands| {
            let can_start = table.lobby.has_two_sides();
            let mut start = Bar::new(MenuAct::StartSkirmish, Glyph::Skirmish, t("开战", "Start"));
            if !can_start {
                start = start.hint(Hint::new(t("开战", "Start")).problem(Some(
                    t("至少需要两个阵营的玩家", "You need at least two teams").to_string(),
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

/// How the page is divided.
struct Division {
    /// Side of the picture of the map.
    plan: f32,
    /// Width inside the box of the seats.
    seats: f32,
    /// Heights there: of the list of seats, of what is left for the factions, and of the rules.
    list: f32,
    factions: f32,
    rules: f32,
}

impl Table {
    /// Height of the line of a seat, and the gap to the next one.
    fn line(&self) -> (f32, f32) {
        match (self.paper.is_phone, self.lobby.seats.len()) {
            (true, ..=4) => (32.0, 7.0),
            (true, _) => (31.0, 3.0),
            (_, 5..) => (36.0, 4.0),
            _ => (46.0, 6.0),
        }
    }

    fn division(&self) -> Division {
        let paper = &self.paper;
        let (room, pad) = (paper.body(), paper.pad());
        // The map keeps its square, so its side follows from the height of the page.
        let below = if paper.is_phone { 66.0 } else { 160.0 };
        let plan = (room.y - below).min(room.x * 0.36);
        let seats = room.x - plan - paper.gap - pad.x * 4.0;
        let (height, gap) = self.line();
        let columns = if self.is_narrow() { 2 } else { 1 };
        let lines = self.lobby.seats.len().div_ceil(columns) as f32;
        let list = lines * (height + gap) - gap;
        // The rules take a second line where one is too short for them.
        let rule = paper.button * 0.76;
        let rules = if seats < 470.0 {
            rule * 2.0 + 6.0
        } else {
            rule
        };
        Division {
            plan,
            seats,
            list,
            factions: room.y - pad.y * 3.4 - gap - list - rules,
            rules,
        }
    }

    /// Whether the player here chooses a faction from cards below the seats.
    fn has_cards(&self) -> bool {
        !self.paper.is_phone && self.division().factions >= 230.0
    }

    pub(super) fn draw(&self, page: &mut ChildSpawnerCommands) {
        let paper = &self.paper;
        let Division {
            plan,
            seats,
            list,
            factions,
            rules,
        } = self.division();
        let pads = paper.pad().x * 2.0;
        page.spawn(Node {
            align_items: AlignItems::Stretch,
            min_height: px(0),
            ..row(paper.gap)
        })
        .with_children(|sides| {
            let node = Node {
                width: px(plan + pads),
                ..default()
            };
            section(sides, paper, "", node, |side| self.draw_map(side, plan));
            let node = Node {
                width: px(seats + pads),
                ..default()
            };
            section(sides, paper, "", node, |side| {
                self.draw_seats(side, list);
                if self.has_cards() {
                    self.draw_cards(side, seats, factions);
                } else if factions >= paper.text * 4.4 {
                    self.draw_faction(side, factions.min(paper.text * 5.0));
                }
                self.draw_rules(side, rules);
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
            height: px(paper.text * 2.4),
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
                let about = format!("{} {}", map.players, t("名玩家", "players"));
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
        let count = SKIRMISH_MAPS.len() as f32;
        let small = ((plan - (count - 1.0) * 6.0) / count).floor().min(52.0);
        side.spawn(row(6.0)).with_children(|line| {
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

    fn draw_seats(&self, side: &mut ChildSpawnerCommands, whole: f32) {
        let (height, gap) = self.line();
        let list = Node {
            width: percent(100),
            height: px(whole),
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

    fn own_faction(&self) -> Option<SkirmishFaction> {
        self.lobby.seats.get(self.own_seat).map(|seat| seat.faction)
    }

    /// The factions for the player here: what sets each of them apart, and three of its units.
    fn draw_cards(&self, side: &mut ChildSpawnerCommands, width: f32, height: f32) {
        let text = self.paper.text;
        let (gap, pad) = (12.0, 14.0);
        let (head, fact) = (text * 1.5, text * 1.3);
        // The pictures take what the words leave: a large one, and two at its side.
        let inside = (width - gap * 2.0) / 3.0 - pad * 2.0;
        let tall = height - pad * 2.0 - head - fact * 3.0 - 20.0;
        let tall = tall.min(inside / 1.5 - 2.0);
        let line = Node {
            width: percent(100),
            height: px(pad * 2.0 + head + fact * 3.0 + 20.0 + tall),
            align_items: AlignItems::Stretch,
            ..row(gap)
        };
        side.spawn(line).with_children(|line| {
            for faction in SkirmishFaction::ALL {
                let act = MenuAct::Setup(LobbyCommand::Faction {
                    seat: self.own_seat,
                    faction,
                });
                let node = Node {
                    flex_grow: 1.0,
                    flex_basis: px(0),
                    min_width: px(0),
                    padding: UiRect::all(px(pad)),
                    ..column(10.0)
                };
                let plate = Plate::new(PlateKind::Button)
                    .lit(self.own_faction() == Some(faction))
                    .light(accent(Some(faction)));
                line.spawn((node, plate, Control::new(act)))
                    .with_children(|card| {
                        card.spawn(row(8.0)).with_children(|line| {
                            line.spawn(glyph_of(emblem(faction), head, accent(Some(faction))));
                            let letters = Letters::Title(text * 1.15);
                            line.spawn(words(faction.label(), letters, ink::TEXT));
                        });
                        card.spawn(column(0.0)).with_children(|facts| {
                            for (glyph, what) in traits(faction) {
                                let line = Node {
                                    height: px(fact),
                                    ..row(6.0)
                                };
                                facts.spawn(line).with_children(|line| {
                                    line.spawn(glyph_of(glyph, text, ink::MUTED));
                                    let letters = Letters::Plain(text * 0.88);
                                    line.spawn(words(what, letters, ink::TEXT));
                                });
                            }
                        });
                        card.spawn(row(4.0)).with_children(|units| {
                            let [first, others @ ..] = faces(faction);
                            draw_unit(units, faction, first, tall);
                            units.spawn(column(4.0)).with_children(|units| {
                                for id in others {
                                    draw_unit(units, faction, id, (tall - 4.0) * 0.5);
                                }
                            });
                        });
                    });
            }
        });
    }

    /// What the faction of the player here is like, where there is no room for the cards.
    fn draw_faction(&self, side: &mut ChildSpawnerCommands, height: f32) {
        let Some(faction) = self.own_faction() else {
            return;
        };
        let text = self.paper.text;
        let pad = 6.0;
        let strip = Node {
            width: percent(100),
            height: px(height),
            padding: UiRect::axes(px(pad * 2.0), px(pad)),
            ..row(pad)
        };
        side.spawn((strip, Plate::new(PlateKind::Well)))
            .with_children(|strip| {
                let colour = accent(Some(faction));
                strip.spawn(glyph_of(emblem(faction), height * 0.44, colour));
                let middle = Node {
                    flex_grow: 1.0,
                    flex_basis: px(0),
                    min_width: px(0),
                    padding: UiRect::horizontal(px(pad)),
                    ..column(1.0)
                };
                strip.spawn(middle).with_children(|middle| {
                    let letters = Letters::Title(text * 1.1);
                    middle.spawn(words(faction.label(), letters, ink::TEXT));
                    let letters = Letters::Plain(text * 0.88);
                    middle.spawn(words(character(faction), letters, ink::MUTED));
                });
                for id in faces(faction) {
                    draw_unit(strip, faction, id, height - pad * 2.0);
                }
            });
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
                let hint = Hint::new(t("颜色", "Color")).text(t("点按更换。", "Press to change."));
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
                if is_own && self.has_cards() {
                    // The cards below choose it.
                    let size = (small * 0.52).round();
                    let letters = Letters::Strong(size);
                    line.spawn(glyph_of(
                        emblem(seat.faction),
                        small * 0.7,
                        accent(Some(seat.faction)),
                    ));
                    line.spawn(words(seat.faction.label(), letters, ink::TEXT));
                }
                let offered = SkirmishFaction::ALL
                    .into_iter()
                    .filter(|_| !(is_own && self.has_cards()))
                    .filter(|faction| may_change || *faction == seat.faction);
                for faction in offered {
                    let act = MenuAct::Setup(LobbyCommand::Faction {
                        seat: index,
                        faction,
                    });
                    let hint = Hint::new(faction.label()).text(character(faction));
                    let mut cell = Cell::new(act, Face::Sign(emblem(faction)), hint);
                    cell.is_on = may_change;
                    cell.is_lit = seat.faction == faction;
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
            Occupant::Human { name, ready, .. } => {
                let glyph = if self.room.is_some() && *ready {
                    Glyph::Good
                } else {
                    Glyph::Person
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
        // A long name takes what is free, and is cut off where that ends.
        let node = Node {
            min_width: px(height * if self.is_narrow() { 3.2 } else { 4.6 }),
            flex_shrink: 1.0,
            height: px(height),
            padding: UiRect::axes(px(height * 0.24), px(0)),
            overflow: Overflow::clip_x(),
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
        if !self.is_narrow() {
            self.draw_opponents(line, index, (height * 0.86).round());
            return;
        }
        let act = MenuAct::Setup(self.lobby.next_occupant(index, self.room.is_some()));
        let hint = Hint::new(t("对手", "Opponent")).text(t(
            "点按切换电脑难度或关闭此位置。",
            "Press for a stronger computer, or to close the seat.",
        ));
        line.spawn((
            node,
            Plate::new(PlateKind::Button),
            Control::new(act).hint(hint),
        ))
        .with_children(content);
    }

    /// Everybody who can sit on a seat: the computer players from weak to strong, a person from
    /// somewhere else, or nobody.
    fn draw_opponents(&self, line: &mut ChildSpawnerCommands, seat: usize, height: f32) {
        let now = &self.lobby.seats[seat].occupant;
        let computers = AiDifficulty::ALL.into_iter().map(|difficulty| Value {
            text: difficulty.label().to_string(),
            act: MenuAct::Setup(LobbyCommand::Computer {
                seat,
                difficulty: Some(difficulty),
            }),
            is_chosen: *now == Occupant::Ai(difficulty),
            hint: None,
        });
        let person = self.room.is_some().then(|| Value {
            text: t("等待玩家", "Open").to_string(),
            act: MenuAct::Setup(LobbyCommand::Open { seat }),
            is_chosen: *now == Occupant::Open,
            hint: None,
        });
        // A match needs two, so the only other seat stays taken.
        let nobody = (self.lobby.seats.len() > 2 || self.room.is_some()).then(|| Value {
            text: t("关闭", "Closed").to_string(),
            act: MenuAct::Setup(LobbyCommand::Computer {
                seat,
                difficulty: None,
            }),
            is_chosen: *now == Occupant::Closed,
            hint: None,
        });
        if !self.paper.is_phone {
            line.spawn(glyph_of(Glyph::Computer, height * 0.62, ink::MUTED));
        }
        choice(line, height, computers.chain(person).chain(nobody), true);
    }

    fn draw_rules(&self, side: &mut ChildSpawnerCommands, whole: f32) {
        let paper = &self.paper;
        let height = paper.button * 0.76;
        side.spawn(Node {
            height: px(whole),
            flex_wrap: FlexWrap::Wrap,
            row_gap: px(6),
            margin: UiRect::top(auto()),
            ..row(if paper.is_phone { 10.0 } else { 26.0 })
        })
        .with_children(|rules| {
            rules.spawn(row(8.0)).with_children(|line| {
                line.spawn(glyph_of(Glyph::Ore, height * 0.66, ink::GOLD));
                let values = STARTING_RESOURCES.iter().enumerate().map(|(i, resources)| {
                    let hint = Hint::new(t("初始资源", "Starting resources"))
                        .fact(Glyph::Ore, resources.ore.to_string(), ink::GOLD)
                        .fact(Glyph::Crystal, resources.crystal.to_string(), ink::CRYSTAL);
                    Value {
                        text: resources.label().to_string(),
                        act: MenuAct::Setup(LobbyCommand::StartingResources(i)),
                        is_chosen: i == self.lobby.starting_resources,
                        hint: Some(hint),
                    }
                });
                choice(line, height, values, self.is_host);
            });
            rules.spawn(row(8.0)).with_children(|line| {
                line.spawn(glyph_of(Glyph::Objective, height * 0.66, ink::GOLD));
                let values = VictoryCondition::ALL.into_iter().map(|condition| {
                    let hint = Hint::new(condition.goal()).text(condition.explanation());
                    Value {
                        text: condition.label().to_string(),
                        act: MenuAct::Setup(LobbyCommand::Victory(condition)),
                        is_chosen: condition == self.lobby.victory,
                        hint: Some(hint),
                    }
                });
                choice(line, height, values, self.is_host);
            });
        });
    }
}

/// How a faction fights, in two short lines.
pub(super) fn character(faction: SkirmishFaction) -> &'static str {
    match faction {
        SkirmishFaction::Alliance => t(
            "火力更猛，射程更远。\n建筑会自行修复。",
            "Guns hit harder and reach further.\nBuildings repair themselves.",
        ),
        SkirmishFaction::Demon => t(
            "重装甲与火焰。\n部队便宜且会自愈。",
            "Heavy armor and fire.\nCheap units that heal themselves.",
        ),
        SkirmishFaction::Chaos => t(
            "速度与能量。\n所有单位都有护盾。",
            "Speed and energy weapons.\nEvery unit carries a shield.",
        ),
    }
}

/// What sets a faction apart, with the numbers that hold in a battle.
fn traits(faction: SkirmishFaction) -> [(Glyph, String); 3] {
    let whom = Some(faction);
    let share = |what: &str, share: f32| format!("{what} {:+.0}%", share * 100.0);
    match faction {
        SkirmishFaction::Alliance => {
            let damage = faction_gun(whom).0 - 1.0;
            let mends = t("建筑自行修复", "Buildings self-repair");
            [
                (Glyph::Damage, share(t("伤害", "Damage"), damage)),
                (Glyph::Reach, t("射程更远", "Longer range").into()),
                (Glyph::Repair, mends.into()),
            ]
        }
        SkirmishFaction::Demon => {
            let price = registry::Cost {
                ore: 1000,
                crystal: 0,
            };
            let cost = faction_unit_cost(whom, price).ore as f32 / price.ore as f32 - 1.0;
            let speed = faction_production_speed(whom) - 1.0;
            [
                (Glyph::Ore, share(t("单位造价", "Unit cost"), cost)),
                (Glyph::Clock, share(t("训练速度", "Training speed"), speed)),
                (Glyph::Health, t("单位自行恢复", "Units self-heal").into()),
            ]
        }
        SkirmishFaction::Chaos => {
            let shield = FactionShield::full(100.0).max / 100.0;
            let on_all = t("所有单位都有护盾", "Shields on every unit");
            [
                (Glyph::ShieldSurge, on_all.into()),
                (Glyph::Health, share(t("耐久", "Toughness"), shield)),
                (Glyph::Refresh, t("护盾自动充能", "Shields recharge").into()),
            ]
        }
    }
}

/// Three units that show what a faction is like.
fn faces(faction: SkirmishFaction) -> [registry::Id; 3] {
    match faction {
        SkirmishFaction::Alliance => ["Tank", "RailgunTank", "Helicopter"],
        SkirmishFaction::Demon => ["GrenadierTrooper", "HeavySiegeWalker", "BomberVTOL"],
        SkirmishFaction::Chaos => ["TeslaCrawlerMk2", "LanceBeamTank", "RocketGunship"],
    }
}

fn draw_unit(
    parent: &mut ChildSpawnerCommands,
    faction: SkirmishFaction,
    id: registry::Id,
    side: f32,
) {
    if let Some(look) = registry::appearance(id, Some(faction)) {
        let node = Node {
            width: px(side),
            height: px(side),
            flex_shrink: 0.0,
            ..default()
        };
        parent.spawn((node, Cameo(look.model)));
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
