//! What is in the hand: what the next click is for, or what has to be pressed once more. It takes
//! the place of the panel of the selection, so that nothing more lies over the battlefield while
//! the player looks for a place.

use super::*;

#[derive(Clone, Debug, PartialEq)]
pub(super) struct InHandPanel {
    face: Face,
    title: String,
    text: String,
    is_bad: bool,
    cells: Vec<Cell>,
    is_phone: bool,
}

type HouseItem<'a> = (
    &'a Structure,
    &'a Team,
    &'a Health,
    Option<&'a UnderConstruction>,
    Has<Selected>,
);

#[allow(clippy::too_many_arguments)]
pub(super) fn show(
    mut commands: Commands,
    mode: Res<CommandMode>,
    input: Res<PointerInput>,
    screen: Res<Screen>,
    visible: Res<VisiblePlayer>,
    factions: Res<PlayerFactions>,
    settings: Res<MatchSetupSettings>,
    houses: Query<HouseItem>,
    regions: Query<RegionItem<Option<InHandPanel>>>,
) {
    let Some((place, _, shown)) = regions.iter().find(|item| *item.1 == Region::Mode) else {
        return;
    };
    let faction = factions.slot_faction(visible.team);
    let click = |glyph: Glyph, title: &str, text: &str| {
        (Face::Sign(glyph), title.to_string(), text.to_string())
    };
    let mut is_bad = false;
    let mut cells = Vec::new();
    let known = if let Some(plan) = mode.pending_structure_placement {
        let turn = Hint::new(t("旋转", "Turn")).key("R");
        cells.push(Cell::new(HudAct::TurnPlan, Face::Sign(Glyph::Turn), turn));
        is_bad = plan.problem.is_some();
        if input.is_finger {
            let hint = Hint::new(t("建造", "Build here"));
            let mut cell = Cell::new(HudAct::ConfirmPlan, Face::Sign(Glyph::Confirm), hint);
            cell.is_on = !is_bad;
            cell.is_faded = is_bad;
            cell.is_lit = !is_bad;
            cell.light = ink::GOOD;
            cells.push(cell);
        }
        let text = plan
            .problem
            .map_or(t("可以建造", "You can build here"), SiteProblem::text);
        let model = registry::appearance(plan.id, Some(faction)).map_or("", |look| look.model);
        let name = entity_name(plan.id, Some(faction));
        Some((Face::Model(model), name.to_string(), text.to_string()))
    } else if let Some(power) = mode.support_power {
        let text = t("选择目标地点", "Choose a target");
        Some(click(card::sign_of(power), power.label(), text))
    } else if mode.attack_move {
        let text = t("攻击移动到哪里？", "Choose where to go");
        Some(click(Glyph::AttackMove, t("攻击移动", "Attack-move"), text))
    } else if mode.patrol {
        let text = t("巡逻到哪里？", "Choose where to patrol");
        Some(click(Glyph::Patrol, t("巡逻", "Patrol"), text))
    } else if mode.rally_point {
        let text = t("集结到哪里？", "Choose where units gather");
        Some(click(Glyph::Rally, t("集结点", "Rally point"), text))
    } else if mode.sell {
        let own = houses.iter().filter(|item| *item.1 == visible.team);
        let own = own.map(|(house, _, health, site, chosen)| (house.id, health, site, chosen));
        let sale = Sale::of(own, settings.victory_condition);
        is_bad = sale.loses;
        let hint = Hint::new(sale.answer());
        let mut cell = Cell::new(HudAct::Sell, Face::Sign(sale.glyph()), hint);
        cell.is_lit = true;
        cell.light = if is_bad { ink::BAD } else { ink::GOLD };
        cells.push(cell);
        let face = Face::Sign(sale.glyph());
        Some((face, sale.question(faction), sale.consequence()))
    } else {
        None
    };
    let model = known.map(|(face, title, text)| {
        let hint = Hint::new(t("取消", "Cancel")).key("Esc");
        cells.push(Cell::new(HudAct::GiveUp, Face::Sign(Glyph::Cancel), hint));
        InHandPanel {
            face,
            title,
            text,
            is_bad,
            cells,
            is_phone: screen.is_phone,
        }
    });
    redraw(&mut commands, place, shown, model, |parent, panel| {
        if let Some(panel) = panel {
            panel.draw(parent);
        }
    });
}

impl InHandPanel {
    fn draw(&self, parent: &mut ChildSpawnerCommands) {
        // As high as the panel of the selection.
        let (picture, wide, name, small): (f32, _, _, _) = if self.is_phone {
            (58.0, 158.0, 16.0, 14.0)
        } else {
            (92.0, 236.0, 20.0, 17.0)
        };
        let panel = Node {
            padding: UiRect::all(px(6)),
            ..row(9.0)
        };
        parent
            .spawn((panel, Plate::new(PlateKind::Panel)))
            .with_children(|panel| {
                let frame = Node {
                    width: px(picture),
                    height: px(picture),
                    align_items: AlignItems::Center,
                    justify_content: JustifyContent::Center,
                    ..default()
                };
                panel
                    .spawn((frame, Plate::new(PlateKind::Cell)))
                    .with_children(|frame| match self.face {
                        Face::Sign(glyph) => {
                            frame.spawn(glyph_of(glyph, (picture * 0.6).round(), ink::GOLD));
                        }
                        Face::Model(model) => {
                            let inside = Node {
                                width: px(picture - 6.0),
                                height: px(picture - 6.0),
                                ..default()
                            };
                            frame.spawn((inside, Cameo(model), Faded(false)));
                        }
                    });
                let side = Node {
                    width: px(wide),
                    ..column(3.0)
                };
                panel.spawn(side).with_children(|side| {
                    side.spawn(words(&self.title, Letters::Strong(name), ink::TEXT));
                    let colour = if self.is_bad { ink::BAD } else { ink::GOLD };
                    side.spawn(words(&self.text, Letters::Plain(small), colour));
                });
                panel.spawn(row(4.0)).with_children(|line| {
                    for cell in &self.cells {
                        cell.draw(line, 44.0, None);
                    }
                });
            });
    }
}

/// What it means to sell the buildings that are selected.
#[derive(Debug, Default, PartialEq)]
struct Sale {
    /// The first of them and how many there are.
    id: registry::Id,
    count: usize,
    refund: registry::Cost,
    /// None of them is finished.
    is_site: bool,
    /// The match is lost with it.
    loses: bool,
}

impl Sale {
    /// `own`: all buildings of the player and whether they are selected.
    fn of<'a>(
        own: impl Iterator<
            Item = (
                registry::Id,
                &'a Health,
                Option<&'a UnderConstruction>,
                bool,
            ),
        >,
        rule: VictoryCondition,
    ) -> Self {
        let mut sale = Self {
            is_site: true,
            ..default()
        };
        let mut rest = Vec::new();
        for (id, health, site, is_selected) in own.filter(|item| item.1.current > 0.0) {
            if !is_selected {
                rest.push(id);
                continue;
            }
            let Some(def) = registry::entity(id) else {
                continue;
            };
            if sale.count == 0 {
                sale.id = id;
            }
            sale.count += 1;
            let refund = structure_refund(def, health, site);
            sale.refund.ore += refund.ore;
            sale.refund.crystal += refund.crystal;
            sale.is_site &= !structure_is_constructed(site);
        }
        sale.loses = !rule.keeps_in(rest.into_iter());
        sale
    }

    fn glyph(&self) -> Glyph {
        if self.is_site {
            Glyph::Cancel
        } else {
            Glyph::Sell
        }
    }

    fn answer(&self) -> &'static str {
        if self.is_site {
            t("放弃建造", "Cancel construction")
        } else {
            t("出售", "Sell")
        }
    }

    fn question(&self, faction: SkirmishFaction) -> String {
        let what = match self.count {
            1 => entity_name(self.id, Some(faction)).to_string(),
            count => format!("{count} {}", t("座建筑", "buildings")),
        };
        let verb = if self.is_site {
            t("放弃", "Cancel ")
        } else {
            t("出售", "Sell ")
        };
        format!("{verb}{what}{}", t("？", "?"))
    }

    fn consequence(&self) -> String {
        if self.loses {
            return t(
                "失去它，你就输掉这场战斗。",
                "Without it you lose the battle.",
            )
            .to_string();
        }
        let registry::Cost { ore, crystal } = self.refund;
        let mut text = format!("+{ore} {}", ResourceKind::Ore.label());
        if crystal > 0 {
            text += &format!("  +{crystal} {}", ResourceKind::Crystal.label());
        }
        text
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testing::*;

    /// How far the nearest piece of the interface is from the middle of the screen, where the
    /// player looks for a place, in heights of the screen, and which piece it is.
    fn room_in_the_middle(game: &mut Battle) -> (f32, String) {
        let screen = game.resource::<Screen>().size;
        let world = game.app.world_mut();
        let mut covers = world.query_filtered::<(
            &ComputedNode,
            &UiGlobalTransform,
            &InheritedVisibility,
            Option<&Region>,
        ), With<CoversBattlefield>>();
        covers
            .iter(world)
            .filter(|(node, _, visible, _)| visible.get() && node.size.min_element() > 0.0)
            .map(|(node, place, _, region)| {
                let scale = node.inverse_scale_factor;
                let (middle, size) = (place.translation * scale, node.size * scale);
                let gap = (middle - screen * 0.5).abs() - size * 0.5;
                let who = format!("{region:?}, {size} around {middle} of {screen}");
                (gap.max(Vec2::ZERO).length() / screen.y, who)
            })
            .min_by(|a, b| a.0.total_cmp(&b.0))
            .expect("there is an interface")
    }

    #[test]
    fn the_middle_of_the_battlefield_stays_free_whatever_is_in_the_hand() {
        for screen in [PHONE, UVec2::new(667, 375), UVec2::new(1280, 800)] {
            let mut game = Battle::whole_skirmish(screen, FRAME);
            // The first steps have their own button that closes them.
            let world = game.app.world_mut();
            world.resource_mut::<Preferences>().first_steps = false;
            let house = game.all(US, "CommandCenter")[0];
            game.app.world_mut().entity_mut(house).insert(Selected);
            let plans = card::ORDER.map(|id| CommandMode {
                pending_structure_placement: Some(PendingStructurePlacement::new(id)),
                ..default()
            });
            let powers = SupportPowerKind::ALL.map(|power| CommandMode {
                support_power: Some(power),
                ..default()
            });
            let others: [fn(&mut CommandMode); 4] = [
                |mode| mode.attack_move = true,
                |mode| mode.patrol = true,
                |mode| mode.rally_point = true,
                |mode| mode.sell = true,
            ];
            let others = others.map(|take| {
                let mut mode = CommandMode::default();
                take(&mut mode);
                mode
            });
            for hand in plans.into_iter().chain(powers).chain(others) {
                let what = format!("{screen}: {hand:?}");
                let world = game.app.world_mut();
                world.resource_mut::<PointerInput>().is_finger = true;
                world.insert_resource(hand);
                game.run(3.0 * FRAME);
                assert!(game.control("Cancel").is_some(), "{what}");
                let (room, by) = room_in_the_middle(&mut game);
                assert!(room > 0.28, "{what}: only {room} to {by}");
            }
        }
    }

    #[test]
    fn a_building_is_sold_with_the_second_press() {
        let mut game = Battle::whole_skirmish(PHONE, FRAME);
        let [free, defences] = ["Build", "Defenses"].map(|name| game.control(name).unwrap());
        let house = game.all(US, "CommandCenter")[0];
        game.app.world_mut().entity_mut(house).insert(Selected);
        game.run(3.0 * FRAME);
        let sell = game.control("Sell").unwrap();
        for other in [free, defences] {
            assert!(sell.distance(other) > 50.0, "{sell} is where {other} was");
        }
        game.click_at(sell);
        assert!(game.says("Without it you lose the battle"));
        game.click_on("Cancel");
        game.click_at(sell);
        // Whatever else is pressed is an answer, too.
        game.click_on("Repair");
        assert!(!game.says("Without it you lose the battle"));
        assert!(game.is_alive(house));
        game.click_at(sell);
        game.click_at(sell);
        assert!(!game.is_alive(house));
    }

    #[test]
    fn whoever_would_lose_the_battle_by_selling_is_told() {
        let health = Health::new(1000.0);
        for (rule, sells_home, sells_plant, loses) in [
            (VictoryCondition::Headquarters, true, false, true),
            (VictoryCondition::Headquarters, false, true, false),
            (VictoryCondition::Annihilation, true, false, false),
            (VictoryCondition::Annihilation, true, true, true),
        ] {
            let own = [
                ("CommandCenter", &health, None, sells_home),
                ("PowerReactor", &health, None, sells_plant),
            ];
            let sale = Sale::of(own.into_iter(), rule);
            assert_eq!(sale.loses, loses, "{rule:?} {sells_home} {sells_plant}");
            assert_eq!(
                sale.count,
                usize::from(sells_home) + usize::from(sells_plant)
            );
        }
    }
}
