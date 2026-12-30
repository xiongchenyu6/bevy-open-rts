//! What everybody has to see at once: how the battle ends, and that the clock stands still. A
//! battle that waits for its player begins here.

use super::*;

#[derive(Clone, Debug, PartialEq)]
pub(super) struct Banner {
    title: String,
    text: String,
    colour: Color,
    /// Size of the title.
    size: f32,
    /// The button that lets the battle begin.
    begin: Option<&'static str>,
}

pub(super) fn show(
    mut commands: Commands,
    screen: Res<Screen>,
    battle: Res<MatchState>,
    mission: Res<ActiveMission>,
    settings: Res<MatchSetupSettings>,
    session: Res<OnlineSession>,
    lifecycle: Res<OnlineLifecycle>,
    pause: Res<TacticalPause>,
    menu: Res<MatchMenuState>,
    regions: Query<RegionItem<Option<Banner>>>,
) {
    let Some((place, _, shown)) = regions.iter().find(|item| *item.1 == Region::Banner) else {
        return;
    };
    let scale = if screen.is_phone { 0.6 } else { 1.0 };
    let banner = if let Some(ending) = battle.ending.filter(|_| battle.is_running()) {
        let (title, colour) = match ending.phase {
            MatchPhase::HumanVictory => (t("胜利", "Victory"), ink::GOLD),
            MatchPhase::HumanDefeat => (t("战败", "Defeat"), ink::BAD),
            _ => (t("战斗结束", "The battle is over"), ink::TEXT),
        };
        Some(Banner {
            title: title.into(),
            text: ending.reason.into(),
            colour,
            size: 64.0 * scale,
            begin: None,
        })
    } else if let Some((title, text)) = online::trouble(&session, &lifecycle) {
        Some(Banner {
            title,
            text,
            colour: ink::BAD,
            size: 26.0 * scale.max(0.8),
            begin: None,
        })
    } else if *pause == TacticalPause::BeforeTheStart && !menu.visible {
        let goal = settings.victory_condition.goal();
        Some(Banner {
            title: t("准备就绪", "Ready").into(),
            text: mission.def().map_or(goal, MissionDef::objective).into(),
            colour: ink::GOLD,
            size: 46.0 * scale,
            begin: Some(if battle.clock < WORTH_KEEPING_SECONDS {
                t("开始战斗", "Start the battle")
            } else {
                t("继续战斗", "Continue the battle")
            }),
        })
    } else if pause.is_on() && !menu.visible {
        Some(Banner {
            title: t("已暂停", "Paused").into(),
            text: t("仍可下达命令", "You can still give orders").into(),
            colour: ink::TEXT,
            size: 34.0 * scale,
            begin: None,
        })
    } else {
        None
    };
    redraw(&mut commands, place, shown, banner, |parent, banner| {
        let Some(banner) = banner else {
            return;
        };
        let below = if banner.begin.is_some() { 12.0 } else { 0.0 };
        let strip = Node {
            padding: UiRect::axes(px(banner.size * 0.7), px(banner.size * 0.16 + below * 0.5)),
            align_items: AlignItems::Center,
            ..column(below * 0.5)
        };
        let plate = Plate::new(PlateKind::Panel).light(banner.colour);
        parent
            .spawn((strip, plate, CoversBattlefield))
            .with_children(|strip| {
                let title = Letters::Title(banner.size);
                strip.spawn(words(&banner.title, title, banner.colour));
                if !banner.text.is_empty() {
                    let text = Letters::Plain((banner.size * 0.30).max(14.0));
                    strip.spawn(words(&banner.text, text, ink::TEXT));
                }
                if let Some(begin) = banner.begin {
                    menu::Bar::new(HudAct::Pause, Glyph::Play, begin)
                        .call()
                        .draw(strip, auto(), 44.0);
                }
            });
    });
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testing::*;

    /// How far the clock of the battle gets within a second.
    fn pace(game: &mut Battle) -> f32 {
        let before = shot_clock(&game.app);
        game.run(1.0);
        ((shot_clock(&game.app) - before) * 20.0).round() / 20.0
    }

    fn assert_nothing_lies_over_the_banner(game: &mut Battle) {
        let world = game.app.world_mut();
        let mut regions = world.query::<(&Region, &ComputedNode, &UiGlobalTransform)>();
        let regions = regions.iter(world).map(|(region, node, place)| {
            let rect = Rect::from_center_size(place.translation, node.size);
            (*region, rect)
        });
        let regions = regions.collect::<Vec<_>>();
        let (_, banner) = regions
            .iter()
            .find(|item| item.0 == Region::Banner)
            .unwrap();
        assert!(!banner.is_empty());
        for (region, rect) in regions.iter().filter(|item| item.0 != Region::Banner) {
            assert!(banner.intersect(*rect).is_empty(), "{region:?} at {rect:?}");
        }
    }

    #[test]
    fn the_buttons_of_the_clock_move_it() {
        let mut game = Battle::whole_skirmish(UVec2::new(667, 375), FRAME);
        assert_eq!(pace(&mut game), 1.0);
        game.click_on("Pause");
        assert_eq!(pace(&mut game), 0.0);
        assert!(game.says("Paused"));
        game.click_on("Pause");
        assert_eq!(pace(&mut game), 1.0);
        game.click_on("Speed");
        assert_eq!(pace(&mut game), 1.25);

        // As after a long wait for the files.
        let world = game.app.world_mut();
        world.insert_resource(TacticalPause::BeforeTheStart);
        assert_eq!(pace(&mut game), 0.0);
        assert!(game.says("Ready"));
        assert_nothing_lies_over_the_banner(&mut game);
        game.click_on("Start the battle");
        assert_eq!(pace(&mut game), 1.25);
        assert!(!game.says("Ready"));
    }
}
