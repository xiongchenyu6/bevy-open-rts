//! What the player has to know all the time: stores, goals, news, and the buttons of the match.

use super::*;

/// Messages on the screen at the same time.
const LINES: usize = 4;

#[derive(Clone, Debug, PartialEq)]
pub(super) struct Stores {
    ore: i32,
    crystal: i32,
    used: i32,
    capacity: i32,
    army: usize,
    clock: u32,
    is_low: bool,
    accent: Color,
    text: f32,
}

#[allow(clippy::too_many_arguments)]
pub(super) fn show_stores(
    mut commands: Commands,
    screen: Res<Screen>,
    visible: Res<VisiblePlayer>,
    factions: Res<PlayerFactions>,
    economies: Res<Economies>,
    state: Res<MatchState>,
    units: Query<(&Team, &Unit)>,
    regions: Query<RegionItem<Stores>>,
) {
    let Some((place, _, shown)) = regions.iter().find(|item| *item.1 == Region::Stores) else {
        return;
    };
    let economy = economies.get(visible.team);
    let army = units
        .iter()
        .filter(|(team, unit)| {
            **team == visible.team
                && registry::entity(unit.id).is_some_and(|def| def.weapon.is_some())
        })
        .count();
    let stores = Stores {
        ore: economy.ore,
        crystal: economy.crystal,
        used: economy.power_used,
        capacity: economy.power_capacity,
        army,
        clock: state.clock as u32,
        is_low: economy.low_power(),
        accent: accent(factions.faction(visible.team)),
        text: Measures::of(&screen).text,
    };
    redraw(&mut commands, place, shown, stores, |parent, stores| {
        let strip = Node {
            padding: UiRect::axes(px(14), px(5)),
            ..row(18.0)
        };
        let plate = Plate::new(PlateKind::Panel).light(stores.accent);
        parent.spawn((strip, plate)).with_children(|strip| {
            let mut fact = |glyph: Glyph, text: String, tint: Color, colour: Color, hint: Hint| {
                let control = Control::new(Act::Nothing).hint(hint);
                strip.spawn((row(5.0), control)).with_children(|pair| {
                    pair.spawn(glyph_of(glyph, (stores.text * 1.15).round(), tint));
                    pair.spawn(words(text, Letters::Strong(stores.text), colour));
                });
            };
            let hint = Hint::new(t("矿石", "Ore")).text(t(
                "建造和训练都要用矿石。工程车把它从矿脉运回精炼厂或指挥中心。",
                "Pays for everything. Workers haul it to a refinery or the command center.",
            ));
            fact(Glyph::Ore, stores.ore.to_string(), ink::GOLD, ink::TEXT, hint);
            let hint = Hint::new(t("水晶", "Crystal")).text(t(
                "用于高级单位与科技建筑。",
                "Needed for advanced units and technology.",
            ));
            fact(Glyph::Crystal, stores.crystal.to_string(), ink::CRYSTAL, ink::TEXT, hint);
            let mut hint = Hint::new(t("电力", "Power")).text(t(
                "已用 / 可用。电力不足时生产变慢，雷达与重型炮塔停止工作。",
                "Used / available. When it runs short, production slows, and radar and heavy guns shut down.",
            ));
            if stores.is_low {
                hint.problem = Some(t("电力不足：请建造发电站", "Low power: build a power plant").into());
            }
            let colour = if stores.is_low { ink::BAD } else { ink::TEXT };
            let tint = if stores.is_low { ink::BAD } else { ink::POWER };
            fact(Glyph::Energy, format!("{}/{}", stores.used, stores.capacity), tint, colour, hint);
            let hint = Hint::new(t("部队", "Army")).text(t("作战单位的数量。", "Your combat units."));
            fact(Glyph::Army, stores.army.to_string(), ink::MUTED, ink::TEXT, hint);
            let hint = Hint::new(t("时间", "Time")).text(t("战斗已进行的时间。", "Time elapsed in this battle."));
            fact(Glyph::Clock, clock_text(stores.clock as f32), ink::MUTED, ink::TEXT, hint);
        });
    });
}

/// What is to be done.
#[derive(Clone, Debug, PartialEq)]
pub(super) struct Goal {
    text: &'static str,
    /// Time that is left, or buildings.
    number: Option<String>,
    hint: &'static str,
}

/// The goal of a mission. In a skirmish the last buildings of an enemy whose command center has
/// fallen.
#[allow(clippy::too_many_arguments)]
pub(super) fn show_goals(
    mut commands: Commands,
    mission: Res<ActiveMission>,
    settings: Res<MatchSetupSettings>,
    state: Res<MatchState>,
    visible: Res<VisiblePlayer>,
    relations: Res<TeamRelations>,
    buildings: Query<(&Team, &Structure)>,
    regions: Query<RegionItem<Option<Goal>>>,
) {
    let Some((place, _, shown)) = regions.iter().find(|item| *item.1 == Region::Goals) else {
        return;
    };
    let is_open = |team: Team| relations.are_enemies(visible.team, team) && state.is_exposed(team);
    let left = buildings
        .iter()
        .filter(|(team, building)| is_open(**team) && is_base_building(building.id))
        .count();
    let rule = settings.victory_condition;
    let goal = match mission.def() {
        Some(mission) => {
            let time = mission_survive_remaining(mission, &state);
            Some(Goal {
                text: mission.objective(),
                number: time
                    .map(clock_text)
                    .or((left > 0).then(|| left.to_string())),
                hint: if time.is_some() {
                    t(
                        "在时间结束前不要失去所有建筑。",
                        "Keep at least one building standing until time runs out.",
                    )
                } else {
                    rule.explanation()
                },
            })
        }
        None => (left > 0).then(|| Goal {
            text: rule.goal(),
            number: Some(left.to_string()),
            hint: rule.explanation(),
        }),
    };
    redraw(&mut commands, place, shown, goal, |parent, goal| {
        let Some(goal) = goal else {
            return;
        };
        let strip = Node {
            padding: UiRect::axes(px(10), px(6)),
            ..row(8.0)
        };
        let hint = Hint::new(goal.text).text(goal.hint);
        parent
            .spawn((
                strip,
                Plate::new(PlateKind::Panel),
                Control::new(Act::Nothing).hint(hint),
            ))
            .with_children(|strip| {
                strip.spawn(glyph_of(Glyph::Objective, 22.0, ink::GOLD));
                let text = Node {
                    flex_shrink: 1.0,
                    ..default()
                };
                strip.spawn((text, words(goal.text, Letters::Plain(15.0), ink::TEXT)));
                if let Some(number) = &goal.number {
                    strip.spawn(words(number, Letters::Strong(20.0), ink::GOLD));
                }
            });
    });
}

/// A message as it is shown.
#[derive(Clone, Debug, PartialEq)]
pub(super) struct Line {
    text: String,
    tone: Tone,
    place: Option<Vec3>,
    /// Shortly before it goes it becomes faint.
    is_old: bool,
}

pub(super) fn show_alerts(
    mut commands: Commands,
    log: Res<BattleLog>,
    screen: Res<Screen>,
    regions: Query<RegionItem<Vec<Line>>>,
) {
    let Some((place, _, shown)) = regions.iter().find(|item| *item.1 == Region::Alerts) else {
        return;
    };
    let count = if screen.is_phone { LINES - 1 } else { LINES };
    let lines = log
        .lines
        .iter()
        .rev()
        .take(count)
        .rev()
        .map(|line| Line {
            text: if line.count > 1 {
                format!("{} ×{}", line.text, line.count)
            } else {
                line.text.clone()
            },
            tone: line.tone,
            place: line.place,
            is_old: line.left < 0.8,
        })
        .collect::<Vec<_>>();
    redraw(&mut commands, place, shown, lines, |parent, lines| {
        for line in lines {
            let (glyph, colour) = match line.tone {
                Tone::Alarm => (Glyph::Alarm, ink::BAD),
                Tone::Bad => (Glyph::Cancel, ink::GOLD),
                Tone::Good => (Glyph::Good, ink::GOOD),
                Tone::Plain => (Glyph::Right, ink::MUTED),
            };
            let faint = if line.is_old { 0.4 } else { 1.0 };
            let strip = Node {
                padding: UiRect::axes(px(8), px(3)),
                ..row(6.0)
            };
            let act = line
                .place
                .map_or(Act::Nothing, |place| HudAct::Look(place).into());
            let there = t("点按后镜头移到那里。", "Press to move the view there.");
            let hint = Hint::new(line.text.clone()).text(there);
            let mut strip = parent.spawn((
                strip,
                BackgroundColor(Color::srgba(0.02, 0.03, 0.04, 0.55 * faint)),
            ));
            if line.place.is_some() {
                strip.insert(Control::new(act).hint(hint.key("Space")));
            }
            strip.with_children(|strip| {
                strip.spawn(glyph_of(glyph, 15.0, colour.with_alpha(faint)));
                let ink = ink::TEXT.with_alpha(faint);
                strip.spawn(words(&line.text, Letters::Plain(15.0), ink));
            });
        }
    });
}

/// How the clock of the battle runs, and what waits for attention.
#[derive(Clone, Debug, PartialEq)]
pub(super) struct Controls {
    is_paused: bool,
    speed: MatchSpeedPreset,
    idle_workers: usize,
    has_workers: bool,
    has_army: bool,
    /// The clock belongs to everybody in an online match.
    is_online: bool,
    /// All that is left to do is to go back to the table.
    is_over: bool,
    has_keys: bool,
    size: f32,
}

#[allow(clippy::too_many_arguments)]
pub(super) fn show_buttons(
    mut commands: Commands,
    screen: Res<Screen>,
    visible: Res<VisiblePlayer>,
    speed: Res<MatchSpeed>,
    pause: Res<TacticalPause>,
    online: Res<OnlineSession>,
    battle: Res<MatchState>,
    idle: Query<(&Team, &Unit), IdleUnitOrderFilter>,
    units: Query<(&Team, &Unit, Has<Weapon>)>,
    regions: Query<RegionItem<Controls>>,
) {
    let Some((place, _, shown)) = regions.iter().find(|item| *item.1 == Region::Buttons) else {
        return;
    };
    let own = || units.iter().filter(|(team, ..)| **team == visible.team);
    let controls = Controls {
        is_paused: pause.is_on(),
        speed: speed.preset,
        idle_workers: idle
            .iter()
            .filter(|(team, unit)| **team == visible.team && can_unit_collect_resources(unit))
            .count(),
        has_workers: own().any(|(_, unit, _)| can_unit_collect_resources(unit)),
        has_army: own().any(|(.., is_armed)| is_armed),
        is_online: online.phase == OnlinePhase::InMatch,
        is_over: !battle.is_running(),
        has_keys: screen.has_keys,
        size: if screen.is_phone { 40.0 } else { 36.0 },
    };
    redraw(&mut commands, place, shown, controls, |parent, controls| {
        if controls.is_over {
            let name = t("返回战果", "Back to the results");
            let back = menu::Bar::new(HudAct::Menu, Glyph::Back, name).call();
            back.draw(parent, auto(), 42.0);
            return;
        }
        if controls.has_workers {
            let hint = Hint::new(t("选择工程车", "Select a worker"))
                .key("F1")
                .text(t("空闲的优先。", "Idle workers come first."));
            let mut cell = Cell::new(HudAct::IdleWorker, Face::Sign(Glyph::IdleWorker), hint);
            cell.count = controls.idle_workers;
            cell.is_lit = controls.idle_workers > 0;
            cell.draw(parent, controls.size, None);
        }
        if controls.has_army {
            let hint = Hint::new(t("选择全部部队", "Select the army"))
                .key("F2")
                .text(if controls.has_keys {
                    t(
                        "右键只选择屏幕上的部队。",
                        "Right-click to select only those on screen.",
                    )
                } else {
                    t("战场上的所有作战单位。", "Every combat unit you have.")
                });
            Cell::new(HudAct::Army, Face::Sign(Glyph::SelectArmy), hint).draw(
                parent,
                controls.size,
                None,
            );
        }
        if !controls.is_online {
            let hint = Hint::new(t("暂停", "Pause")).key("F10").text(t(
                "暂停时仍可下达命令。",
                "Freezes the battle. You can still give orders.",
            ));
            let glyph = if controls.is_paused {
                Glyph::Play
            } else {
                Glyph::Pause
            };
            let mut cell = Cell::new(HudAct::Pause, Face::Sign(glyph), hint);
            cell.is_lit = controls.is_paused;
            cell.draw(parent, controls.size, None);
            let hint = Hint::new(t("游戏速度", "Speed"))
                .fact(Glyph::Faster, controls.speed.label(), ink::GOLD)
                .text(if controls.has_keys {
                    t(
                        "点击加快，右键减慢。",
                        "Click to speed up, right-click to slow down.",
                    )
                } else {
                    t(
                        "每按一次快一级，最快之后回到最慢。",
                        "Each tap is one step faster. After the fastest comes the slowest.",
                    )
                });
            let mut cell = Cell::new(HudAct::Speed, Face::Sign(Glyph::Faster), hint);
            let scale = controls.speed.scale();
            cell.is_lit = scale > 1.0;
            cell.note = (scale != 1.0).then(|| (format!("×{scale}"), ink::GOLD));
            cell.draw(parent, controls.size, None);
        }
        let hint = Hint::new(t("菜单", "Menu")).key("Esc");
        Cell::new(HudAct::Menu, Face::Sign(Glyph::Menu), hint).draw(parent, controls.size, None);
    });
}
