//! The command card: what can be done with whom is selected, always at the same places and on the
//! same keys.

use super::*;

pub(super) const PLACES: usize = 12;

const KEYS: [(KeyCode, &str); PLACES] = [
    (KeyCode::KeyQ, "Q"),
    (KeyCode::KeyW, "W"),
    (KeyCode::KeyE, "E"),
    (KeyCode::KeyR, "R"),
    (KeyCode::KeyA, "A"),
    (KeyCode::KeyS, "S"),
    (KeyCode::KeyD, "D"),
    (KeyCode::KeyF, "F"),
    (KeyCode::KeyZ, "Z"),
    (KeyCode::KeyX, "X"),
    (KeyCode::KeyC, "C"),
    (KeyCode::KeyV, "V"),
];

/// Keys of the buttons at the top of the screen.
const OTHER_KEYS: [(KeyCode, HudAct); 2] = [
    (KeyCode::F1, HudAct::IdleWorker),
    (KeyCode::F2, HudAct::Army),
];

/// Units that are ordered with one press while Shift is held.
pub(super) const MANY: usize = 5;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) enum Page {
    #[default]
    Main,
    Buildings,
    Defences,
}

#[derive(Resource, Default)]
pub(crate) struct Card {
    pub(super) page: Page,
    /// Whom the page was opened for.
    whom: Vec<Entity>,
    cells: Vec<Option<Cell>>,
}

/// The order in which buildings are offered: what comes first in a match stands first.
const ORDER: [&str; 16] = [
    "PowerReactor",
    "Refinery",
    "Barracks",
    "VehicleFactory",
    "RadarUplink",
    "RepairPad",
    "AircraftFactory",
    "TechLab",
    "AdvancedReactorPlant",
    "CommandCenter",
    "AntiGroundTurret",
    "AntiAirTurret",
    "LanceBeamDefenseTower",
    "RailCannonBunker",
    "ArcCoilDefenseTower",
    "PrismDefenseObelisk",
];

/// What a page of buildings offers.
fn offered(faction: SkirmishFaction, page: Page) -> Vec<&'static registry::EntityDef> {
    let has = faction_def(faction).map_or(&[][..], |def| def.structures);
    ORDER
        .iter()
        .filter(|id| has.contains(id))
        .filter_map(|id| registry::entity(id))
        .filter(|def| def.weapon.is_some() == (page == Page::Defences))
        .collect()
}

type ChosenItem<'a> = (
    Entity,
    &'a Team,
    Option<&'a Unit>,
    Option<&'a Structure>,
    Option<&'a UnderConstruction>,
    Option<&'a HoldPosition>,
    Option<&'a ManualStructureRepair>,
);

/// Reads the selection and lays out the card for it.
#[allow(clippy::too_many_arguments)]
pub(super) fn deal(
    mut card: ResMut<Card>,
    visible: Res<VisiblePlayer>,
    factions: Res<PlayerFactions>,
    economies: Res<Economies>,
    queue: Res<BuildQueue>,
    mode: Res<CommandMode>,
    screen: Res<Screen>,
    selected: Query<ChosenItem, With<Selected>>,
    structures: Query<StructurePrereqItem>,
) {
    let card = &mut *card;
    card.cells = vec![None; PLACES];
    let Some(team) = controlled_player_team(Some(&*visible)) else {
        return;
    };
    let faction = factions.slot_faction(team);
    let own = selected
        .iter()
        .filter(|item| *item.1 == team)
        .collect::<Vec<_>>();
    let mut whom = own.iter().map(|item| item.0).collect::<Vec<_>>();
    whom.sort_unstable();
    if whom != card.whom {
        card.whom = whom;
        card.page = Page::Main;
    }
    let dealer = Dealer {
        team,
        faction,
        economy: economies.get(team),
        structures: &structures,
    };

    if card.page != Page::Main {
        for (place, def) in offered(faction, card.page)
            .into_iter()
            .take(PLACES - 1)
            .enumerate()
        {
            let mut cell = dealer.building(def);
            cell.is_lit = mode
                .pending_structure_placement
                .is_some_and(|plan| plan.id == def.id);
            card.cells[place] = Some(cell);
        }
        let hint = Hint::new(t("返回", "Back"));
        card.cells[PLACES - 1] = Some(Cell::new(
            HudAct::Turn(Page::Main),
            Face::Sign(Glyph::Back),
            hint,
        ));
        return;
    }

    let units = own
        .iter()
        .filter_map(|item| Some((item.2?, item.5)))
        .collect::<Vec<_>>();
    if !units.is_empty() {
        let fights =
            |unit: &Unit| registry::entity(unit.id).is_some_and(|def| def.weapon.is_some());
        let has_fighters = units.iter().any(|(unit, _)| fights(unit));
        let builds = units
            .iter()
            .any(|(unit, _)| can_unit_construct_structures(unit));
        let hold = units
            .iter()
            .all(|(_, hold)| hold.is_some_and(|hold| hold.enabled));
        let mut put = |place: usize, act, glyph, title: &'static str, text: &'static str, lit| {
            let mut cell = Cell::new(act, Face::Sign(glyph), Hint::new(title).text(text));
            cell.is_lit = lit;
            card.cells[place] = Some(cell);
        };
        if has_fighters {
            put(
                0,
                HudAct::AttackMove,
                Glyph::AttackMove,
                t("攻击移动", "Attack-move"),
                t(
                    "一起前往目标地点，途中攻击遇到的敌人。",
                    "March together to a location and attack everything on the way.",
                ),
                mode.attack_move,
            );
            put(
                3,
                HudAct::Patrol,
                Glyph::Patrol,
                t("巡逻", "Patrol"),
                t(
                    "在两点之间来回巡逻。",
                    "Move back and forth between two points.",
                ),
                mode.patrol,
            );
        }
        put(
            1,
            HudAct::Stop,
            Glyph::Stop,
            t("停止", "Stop"),
            t("取消所有命令。", "Cancel all orders."),
            false,
        );
        put(
            2,
            HudAct::Hold,
            Glyph::Hold,
            t("坚守", "Hold position"),
            t(
                "原地作战，不追击敌人。",
                "Hold this position and don't chase enemies.",
            ),
            hold,
        );
        put(
            4,
            HudAct::Scatter,
            Glyph::Scatter,
            t("散开", "Scatter"),
            t("分散躲避范围攻击。", "Spread out to limit area damage."),
            false,
        );
        if builds {
            card.cells[8] = Some(open_page(Page::Buildings));
            card.cells[9] = Some(open_page(Page::Defences));
        }
        return;
    }

    let houses = own
        .iter()
        .filter_map(|item| Some((item.0, item.3?, item.4, item.6)));
    let houses = houses.collect::<Vec<_>>();
    let Some((_, first, ..)) = houses.first() else {
        card.cells[0] = Some(open_page(Page::Buildings));
        card.cells[1] = Some(open_page(Page::Defences));
        return;
    };
    let ready = houses
        .iter()
        .filter(|(_, house, site, _)| house.id == first.id && structure_is_constructed(*site))
        .map(|(entity, ..)| *entity)
        .collect::<Vec<_>>();
    if !ready.is_empty() {
        let products = faction_def(faction)
            .and_then(|def| def.production_for(first.id))
            .unwrap_or_default();
        for (place, id) in products.iter().take(8).enumerate() {
            let Some(def) = registry::entity(id) else {
                continue;
            };
            let mut cell = dealer.unit(def);
            let jobs = ready
                .iter()
                .flat_map(|producer| queue.of(*producer).enumerate());
            let jobs = jobs
                .filter(|(_, job)| job.product == *id)
                .collect::<Vec<_>>();
            cell.count = jobs.len();
            let done = jobs
                .iter()
                .filter(|(i, _)| *i == 0)
                .map(|(_, job)| job.progress());
            if let Some(done) = done.reduce(f32::max) {
                cell = cell.waiting(1.0 - done);
            }
            card.cells[place] = Some(cell);
        }
        if !products.is_empty() {
            let hint = Hint::new(t("集结点", "Rally point")).text(if screen.has_keys {
                t(
                    "新单位会前往这里。右键点击地面也可以设置。",
                    "New units gather there. You can also right-click the ground to set it.",
                )
            } else {
                t(
                    "新单位会前往这里。直接点按地面也可以设置。",
                    "New units gather there. You can also just tap the ground to set it.",
                )
            });
            let mut cell = Cell::new(HudAct::Rally, Face::Sign(Glyph::Rally), hint);
            cell.is_lit = mode.rally_point;
            card.cells[8] = Some(cell);
        }
        let hint = Hint::new(t("修理", "Repair"))
            .text(t("花费矿石修复建筑。", "Repairs the building for ore."));
        let mut cell = Cell::new(HudAct::Repair, Face::Sign(Glyph::Repair), hint);
        cell.is_lit = houses.iter().any(|(.., repair)| repair.is_some());
        card.cells[9] = Some(cell);
    }
    let is_site = ready.is_empty();
    let hint = if is_site {
        Hint::new(t("放弃建造", "Cancel construction"))
            .text(t("返还全部费用。", "Refunds everything you paid."))
    } else {
        Hint::new(t("出售", "Sell")).text(t(
            "拆除建筑并返还一半费用。",
            "Demolishes the building for half its price.",
        ))
    };
    let glyph = if is_site { Glyph::Cancel } else { Glyph::Sell };
    card.cells[PLACES - 1] = Some(Cell::new(HudAct::Sell, Face::Sign(glyph), hint));
}

fn open_page(page: Page) -> Cell {
    let (glyph, title, text) = match page {
        Page::Defences => (
            Glyph::Defences,
            t("防御", "Defenses"),
            t(
                "炮塔与防御工事。",
                "Towers and guns that protect your base.",
            ),
        ),
        _ => (
            Glyph::Build,
            t("建造", "Build"),
            t(
                "工程车会前往建造。",
                "A worker will drive there and build it.",
            ),
        ),
    };
    Cell::new(
        HudAct::Turn(page),
        Face::Sign(glyph),
        Hint::new(title).text(text),
    )
}

/// What decides whether something can be had.
struct Dealer<'a, 'w, 's, 'q> {
    team: Team,
    faction: SkirmishFaction,
    economy: &'a TeamEconomy,
    structures: &'a Query<'w, 's, StructurePrereqItem<'q>>,
}

impl Dealer<'_, '_, '_, '_> {
    fn building(&self, def: &'static registry::EntityDef) -> Cell {
        self.offer(HudAct::Build(def.id), def, def.cost)
    }

    fn unit(&self, def: &'static registry::EntityDef) -> Cell {
        let cost = faction_unit_cost(Some(self.faction), def.cost);
        self.offer(HudAct::Train(def.id), def, cost)
    }

    fn offer(&self, act: HudAct, def: &'static registry::EntityDef, cost: registry::Cost) -> Cell {
        let missing = first_missing_requirement(def, self.team, self.structures);
        let model = registry::appearance(def.id, Some(self.faction)).map_or("", |look| look.model);
        let mut hint = facts_of(
            Hint::new(entity_name(def.id, Some(self.faction)))
                .text(entity_purpose(def.id, Some(self.faction))),
            cost,
            def,
        );
        let can_pay = self.economy.can_afford(cost);
        if let Some(missing) = missing {
            let needed = entity_name(missing, Some(self.faction));
            hint.problem = Some(format!("{} {needed}", t("需要", "Needs")));
        } else if !can_pay {
            hint.problem = Some(Refusal::of_missing(self.economy, cost).text().to_string());
        }
        let mut cell = Cell::new(act, Face::Model(model), hint);
        cell.is_on = missing.is_none();
        cell.is_faded = missing.is_some();
        cell.light = accent(Some(self.faction));
        let colour = if can_pay { ink::TEXT } else { ink::BAD };
        cell.note = missing.is_none().then(|| (cost.ore.to_string(), colour));
        cell
    }
}

/// Price, time, power and the numbers of a weapon.
fn facts_of(hint: Hint, cost: registry::Cost, def: &registry::EntityDef) -> Hint {
    let mut hint = hint.fact(Glyph::Ore, cost.ore.to_string(), ink::GOLD);
    if cost.crystal > 0 {
        hint = hint.fact(Glyph::Crystal, cost.crystal.to_string(), ink::CRYSTAL);
    }
    hint = hint.fact(
        Glyph::Clock,
        format!("{:.0}s", def.build_seconds),
        ink::TEXT,
    );
    if def.power_delta != 0 {
        let colour = if def.power_delta > 0 {
            ink::GOOD
        } else {
            ink::POWER
        };
        hint = hint.fact(Glyph::Energy, format!("{:+}", def.power_delta), colour);
    }
    hint
}

/// The keys do what the buttons do.
pub(super) fn press_keys(
    keyboard: Res<ButtonInput<KeyCode>>,
    card: Res<Card>,
    mode: Res<CommandMode>,
    mut chosen: MessageWriter<Chosen>,
) {
    if keyboard.any_pressed([KeyCode::ControlLeft, KeyCode::ControlRight]) {
        return;
    }
    let many = keyboard.any_pressed([KeyCode::ShiftLeft, KeyCode::ShiftRight]);
    for ((key, _), cell) in KEYS.iter().zip(&card.cells) {
        // R turns the plan of a building.
        let is_taken = *key == KeyCode::KeyR && mode.pending_structure_placement.is_some();
        if keyboard.just_pressed(*key)
            && !is_taken
            && let Some(cell) = cell.as_ref().filter(|cell| cell.is_on)
        {
            chosen.write(Chosen {
                act: cell.act.clone(),
                is_other: false,
                many,
            });
        }
    }
    for (key, act) in OTHER_KEYS {
        if keyboard.just_pressed(key) {
            chosen.write(Chosen {
                act: act.into(),
                is_other: false,
                many,
            });
        }
    }
}

pub(super) fn show(
    mut commands: Commands,
    card: Res<Card>,
    screen: Res<Screen>,
    regions: Query<RegionItem<(Vec<Option<Cell>>, Measures, bool)>>,
) {
    let Some((place, _, shown)) = regions.iter().find(|item| *item.1 == Region::Card) else {
        return;
    };
    let size = Measures::of(&screen);
    // Places belong to keys. Where there are none, the buttons close up and leave more room.
    let mut cells = card.cells.clone();
    if screen.is_phone {
        cells.retain(Option::is_some);
    }
    let model = (cells, size, screen.has_keys);
    redraw(
        &mut commands,
        place,
        shown,
        model,
        |parent, (cells, size, has_keys)| {
            // Only as many rows as are needed.
            let Some(last) = cells.iter().rposition(Option::is_some) else {
                return;
            };
            let side = size.cell + 4.0;
            let grid = Node {
                display: Display::Grid,
                grid_template_columns: RepeatedGridTrack::px(size.columns as u16, side),
                grid_auto_rows: GridTrack::px(side),
                padding: UiRect::all(px(6)),
                ..default()
            };
            parent
                .spawn((grid, Plate::new(PlateKind::Panel), TipsOutside))
                .with_children(|grid| {
                    for (cell, (_, key)) in cells.iter().zip(KEYS).take(last + 1) {
                        let room = Node {
                            padding: UiRect::all(px(2)),
                            ..default()
                        };
                        grid.spawn(room).with_children(|room| {
                            if let Some(cell) = cell {
                                cell.draw(room, size.cell, has_keys.then_some(key));
                            }
                        });
                    }
                });
        },
    );
}

fn sign_of(power: SupportPowerKind) -> Glyph {
    match power {
        SupportPowerKind::RadarSweep => Glyph::RadarSweep,
        SupportPowerKind::Paradrop => Glyph::Paradrop,
        SupportPowerKind::NaniteRepairSwarm => Glyph::RepairSwarm,
        SupportPowerKind::EmpPulse => Glyph::Emp,
        SupportPowerKind::OrbitalStrike => Glyph::OrbitalStrike,
        SupportPowerKind::ChronoRelay => Glyph::WarDrums,
        SupportPowerKind::StrategicMissile => Glyph::DoomRocket,
        SupportPowerKind::ShieldOverdrive => Glyph::ShieldSurge,
        SupportPowerKind::WeatherStorm => Glyph::RiftStorm,
    }
}

/// The powers of the player that have their building.
#[allow(clippy::too_many_arguments)]
pub(super) fn show_powers(
    mut commands: Commands,
    screen: Res<Screen>,
    visible: Res<VisiblePlayer>,
    factions: Res<PlayerFactions>,
    economies: Res<Economies>,
    cooldowns: Res<SupportCooldowns>,
    mode: Res<CommandMode>,
    structures: Query<StructurePrereqItem>,
    regions: Query<RegionItem<(Vec<Cell>, Measures)>>,
) {
    let Some((place, _, shown)) = regions.iter().find(|item| *item.1 == Region::Powers) else {
        return;
    };
    let mut cells = Vec::new();
    if let Some(team) = controlled_player_team(Some(&*visible)) {
        let faction = factions.slot_faction(team);
        for power in SupportPowerKind::ALL {
            if !support_power_unlocked(team, faction, power, &structures) {
                continue;
            }
            let left = cooldowns.remaining_for(team, power);
            let is_usable =
                support_power_usable(team, faction, power, &economies, &cooldowns, &structures);
            let mut hint = Hint::new(power.label()).text(power.purpose());
            if left > 0.0 {
                hint = hint.fact(Glyph::Clock, clock_text(left.ceil()), ink::GOLD);
            } else if !is_usable {
                hint.problem = Some(t("电力不足", "Not enough power").to_string());
            }
            let definition = power.definition();
            let whole = definition.cooldown.max(definition.charge).max(1.0);
            let mut cell = Cell::new(HudAct::Power(power), Face::Sign(sign_of(power)), hint)
                .waiting(left / whole);
            cell.light = accent(Some(faction));
            cell.is_on = is_usable;
            cell.is_faded = !is_usable;
            cell.is_lit = is_usable;
            if mode.support_power == Some(power) {
                cell.light = ink::GOLD;
            }
            cells.push(cell);
        }
    }
    redraw(
        &mut commands,
        place,
        shown,
        (cells, Measures::of(&screen)),
        |parent, (cells, size)| {
            for cell in cells {
                cell.draw(parent, size.small, None);
            }
        },
    );
}

/// What the next click is for, and the buttons that a finger needs for it.
#[derive(Clone, Debug, PartialEq)]
pub(super) struct NextClick {
    glyph: Glyph,
    text: String,
    is_bad: bool,
    is_plan: bool,
    is_finger: bool,
}

pub(super) fn show_mode(
    mut commands: Commands,
    mode: Res<CommandMode>,
    input: Res<PointerInput>,
    regions: Query<RegionItem<Option<NextClick>>>,
) {
    let Some((place, _, shown)) = regions.iter().find(|item| *item.1 == Region::Mode) else {
        return;
    };
    let choose = |glyph: Glyph, text: &str| (glyph, text.to_string(), false);
    let next = if let Some(plan) = mode.pending_structure_placement {
        Some(match plan.problem {
            Some(problem) => (Glyph::Build, problem.text().to_string(), true),
            None => choose(Glyph::Build, t("可以建造", "You can build here")),
        })
    } else if let Some(power) = mode.support_power {
        Some(choose(sign_of(power), t("选择目标地点", "Choose a target")))
    } else if mode.attack_move {
        Some(choose(
            Glyph::AttackMove,
            t("攻击移动到哪里？", "Choose where to attack-move"),
        ))
    } else if mode.patrol {
        Some(choose(
            Glyph::Patrol,
            t("巡逻到哪里？", "Choose where to patrol"),
        ))
    } else if mode.rally_point {
        Some(choose(
            Glyph::Rally,
            t("集结到哪里？", "Choose a rally point"),
        ))
    } else {
        None
    };
    let next = next.map(|(glyph, text, is_bad)| NextClick {
        glyph,
        text,
        is_bad,
        is_plan: mode.pending_structure_placement.is_some(),
        is_finger: input.is_finger,
    });
    redraw(&mut commands, place, shown, next, |parent, next| {
        let Some(next) = next else {
            return;
        };
        let strip = Node {
            padding: UiRect::axes(px(12), px(6)),
            ..row(8.0)
        };
        parent
            .spawn((strip, Plate::new(PlateKind::Panel)))
            .with_children(|strip| {
                let colour = if next.is_bad { ink::BAD } else { ink::GOLD };
                strip.spawn(glyph_of(next.glyph, 22.0, colour));
                strip.spawn(words(&next.text, Letters::Strong(17.0), ink::TEXT));
                let size = if next.is_finger { 44.0 } else { 34.0 };
                if next.is_plan {
                    let hint = Hint::new(t("旋转", "Turn")).key("R");
                    Cell::new(HudAct::TurnPlan, Face::Sign(Glyph::Turn), hint)
                        .draw(strip, size, None);
                }
                if next.is_plan && next.is_finger {
                    let hint = Hint::new(t("建造", "Build here"));
                    let mut cell = Cell::new(HudAct::ConfirmPlan, Face::Sign(Glyph::Confirm), hint);
                    cell.is_on = !next.is_bad;
                    cell.is_faded = next.is_bad;
                    cell.is_lit = !next.is_bad;
                    cell.light = ink::GOOD;
                    cell.draw(strip, size, None);
                }
                let hint = Hint::new(t("取消", "Cancel")).key("Esc");
                Cell::new(HudAct::GiveUp, Face::Sign(Glyph::Cancel), hint).draw(strip, size, None);
            });
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_building_of_a_faction_is_offered_once() {
        for faction in SkirmishFaction::ALL {
            let mut offers = [Page::Buildings, Page::Defences]
                .into_iter()
                .flat_map(|page| offered(faction, page))
                .map(|def| def.id)
                .collect::<Vec<_>>();
            let mut has = faction_def(faction).unwrap().structures.to_vec();
            offers.sort_unstable();
            has.sort_unstable();
            assert_eq!(offers, has, "{faction:?}");
            assert!(offered(faction, Page::Buildings).len() < PLACES);
        }
    }

    #[test]
    fn what_a_building_needs_is_offered_before_it() {
        for (i, id) in ORDER.iter().enumerate() {
            for needed in registry::entity(id).unwrap().requirements {
                let at = ORDER.iter().position(|other| other == needed).unwrap();
                assert!(at < i, "{id} is offered before {needed}");
            }
        }
    }
}
