//! What everybody has to see at once: how the battle ends, and that the clock stands still.

use super::*;

#[derive(Clone, Debug, PartialEq)]
pub(super) struct Banner {
    title: String,
    text: String,
    colour: Color,
    /// Size of the title.
    size: f32,
}

pub(super) fn show(
    mut commands: Commands,
    screen: Res<Screen>,
    battle: Res<MatchState>,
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
        })
    } else if let Some((title, text)) = online::trouble(&session, &lifecycle) {
        Some(Banner {
            title,
            text,
            colour: ink::BAD,
            size: 26.0 * scale.max(0.8),
        })
    } else if pause.0 && !menu.visible {
        Some(Banner {
            title: t("已暂停", "Paused").into(),
            text: t("仍可下达命令", "You can still give orders").into(),
            colour: ink::TEXT,
            size: 34.0 * scale,
        })
    } else {
        None
    };
    redraw(&mut commands, place, shown, banner, |parent, banner| {
        let Some(banner) = banner else {
            return;
        };
        let strip = Node {
            padding: UiRect::axes(px(banner.size * 0.7), px(banner.size * 0.16)),
            align_items: AlignItems::Center,
            ..column(0.0)
        };
        parent
            .spawn((strip, Plate::new(PlateKind::Panel).light(banner.colour)))
            .with_children(|strip| {
                let title = Letters::Title(banner.size);
                strip.spawn(words(&banner.title, title, banner.colour));
                if !banner.text.is_empty() {
                    let text = Letters::Plain((banner.size * 0.30).max(14.0));
                    strip.spawn(words(&banner.text, text, ink::TEXT));
                }
            });
    });
}
