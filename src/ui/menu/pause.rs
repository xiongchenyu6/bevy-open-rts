//! The menu over a battle.

use super::*;

/// A question does not take the second half of a double press for an answer.
const THINKING: Duration = Duration::from_millis(400);

#[derive(Component)]
pub(super) struct PauseRoot;

#[derive(Clone, Debug, PartialEq)]
pub(super) enum Pause {
    Closed,
    Menu {
        paper: Paper,
        is_online: bool,
        has_save: bool,
    },
    Options(options::Sheet),
    Question {
        paper: Paper,
        question: Question,
        can_answer: bool,
    },
}

/// What the player is asked before a battle is given away.
#[derive(Clone, Debug, PartialEq)]
pub(super) struct Question {
    act: MenuAct,
    glyph: Glyph,
    title: &'static str,
    /// What it means.
    text: &'static str,
    yes: &'static str,
}

impl Question {
    fn about(act: MenuAct, clock: f32, session: &OnlineSession) -> Self {
        let (glyph, title, text, yes) = match &act {
            MenuAct::Restart => (
                Glyph::Restart,
                t("重新开始这场战斗？", "Start this battle over?"),
                t(
                    "到目前为止的一切都会丢失。",
                    "Everything that has happened so far is lost.",
                ),
                t("重新开始", "Restart"),
            ),
            MenuAct::Save(_) => (
                Glyph::Load,
                t("读取存档？", "Load your saved battle?"),
                t(
                    "保存之后发生的一切都会丢失。",
                    "Everything that has happened since you saved is lost.",
                ),
                t("读取存档", "Load"),
            ),
            MenuAct::Surrender => (
                Glyph::Rally,
                t("投降？", "Surrender?"),
                t("你会输掉这场战斗。", "You lose this battle."),
                t("投降", "Surrender"),
            ),
            _ => (
                Glyph::Quit,
                t("离开战斗？", "Leave the battle?"),
                if session.phase == OnlinePhase::InMatch && session.is_host {
                    t(
                        "你是房主，所有人的战斗都会结束。",
                        "You are the host: it ends for everybody.",
                    )
                } else if session.phase == OnlinePhase::InMatch {
                    t("其他玩家会继续战斗。", "The others play on without you.")
                } else if clock < WORTH_KEEPING_SECONDS {
                    t(
                        "战斗刚刚开始，不会保存。",
                        "It has only just begun and is not kept.",
                    )
                } else {
                    t(
                        "战斗会保存下来。在主菜单选择“继续”就能接着打。",
                        "It is kept. Choose Continue on the main menu to play on.",
                    )
                },
                t("离开战斗", "Leave battle"),
            ),
        };
        Self {
            act,
            glyph,
            title,
            text,
            yes,
        }
    }

    fn draw(&self, page: &mut ChildSpawnerCommands, paper: &Paper, can_answer: bool) {
        let width = if paper.is_phone { 214.0 } else { 300.0 };
        let pad = if paper.is_phone { 16.0 } else { 32.0 };
        let node = Node {
            width: px(width * 2.0 + paper.gap + pad + 1.0),
            ..default()
        };
        section(page, paper, self.title, node, |section| {
            section.spawn(words(self.text, Letters::Plain(paper.text), ink::TEXT));
            let line = Node {
                margin: UiRect::top(px(paper.gap)),
                ..row(paper.gap)
            };
            section.spawn(line).with_children(|line| {
                let mut button = |bar: Bar| bar.draw(line, px(width), paper.button);
                button(Bar::new(self.act.clone(), self.glyph, self.yes).on(can_answer));
                button(Bar::new(MenuAct::Resume, Glyph::Play, t("继续战斗", "Resume")).call());
            });
        });
    }
}

/// A sheet over the whole screen that keeps the battlefield from being pressed.
pub(super) fn curtain(alpha: f32) -> impl Bundle {
    let node = Node {
        position_type: PositionType::Absolute,
        width: percent(100),
        height: percent(100),
        align_items: AlignItems::Center,
        justify_content: JustifyContent::Center,
        ..default()
    };
    (
        node,
        BackgroundColor(Color::srgba(0.01, 0.015, 0.02, alpha)),
        Lid,
        CoversBattlefield,
    )
}

#[allow(clippy::too_many_arguments)]
pub(super) fn show(
    mut commands: Commands,
    time: Res<Time<Real>>,
    screen: Res<Screen>,
    battle: Res<MatchState>,
    menu: Res<MatchMenuState>,
    memory: Res<MenuMemory>,
    session: Res<OnlineSession>,
    preferences: Res<Preferences>,
    roots: Query<(Entity, Option<&Shown<Pause>>), With<PauseRoot>>,
) {
    let Ok((root, shown)) = roots.single() else {
        let whole = Node {
            position_type: PositionType::Absolute,
            width: percent(100),
            height: percent(100),
            ..default()
        };
        commands.spawn((
            Name::new("Pause"),
            PauseRoot,
            whole,
            GlobalZIndex(20),
            MatchScopedEntity,
        ));
        return;
    };
    let pause = if !menu.visible {
        Pause::Closed
    } else if memory.shows_options {
        let keys = memory.shows_keys;
        Pause::Options(options::Sheet::of(&screen, &preferences, keys))
    } else if !battle.is_running() {
        // The table has the choices of a battle that is over.
        Pause::Closed
    } else if let Some((act, since)) = &memory.question {
        Pause::Question {
            paper: Paper::of(&screen),
            question: Question::about(act.clone(), battle.clock, &session),
            can_answer: time.elapsed() - *since > THINKING,
        }
    } else {
        Pause::Menu {
            paper: Paper::of(&screen),
            is_online: is_online_match(Some(&session)),
            has_save: memory.has_save,
        }
    };
    redraw(
        &mut commands,
        root,
        shown,
        pause,
        |parent, pause| match pause {
            Pause::Closed => {}
            Pause::Options(sheet) => {
                parent
                    .spawn(curtain(0.72))
                    .with_children(|page| sheet.draw(page, MenuAct::Options(false)));
            }
            Pause::Question {
                paper,
                question,
                can_answer,
            } => {
                parent
                    .spawn(curtain(0.55))
                    .with_children(|page| question.draw(page, paper, *can_answer));
            }
            Pause::Menu {
                paper,
                is_online,
                has_save,
            } => {
                parent.spawn(curtain(0.55)).with_children(|page| {
                    draw_menu(page, paper, *is_online, *has_save);
                });
            }
        },
    );
}

fn draw_menu(page: &mut ChildSpawnerCommands, paper: &Paper, is_online: bool, has_save: bool) {
    let columns = if paper.is_phone { 2.0 } else { 1.0 };
    let width = if paper.is_phone { 214.0 } else { 330.0 };
    let pads = paper.pad().x * 2.0;
    let node = Node {
        width: px(width * columns + paper.gap * (columns - 1.0) + pads + 1.0),
        ..default()
    };
    let title = if is_online {
        t("菜单", "Menu")
    } else {
        t("已暂停", "Paused")
    };
    section(page, paper, title, node, |section| {
        let list = Node {
            flex_wrap: FlexWrap::Wrap,
            column_gap: px(paper.gap),
            row_gap: px(paper.gap * 0.8),
            ..default()
        };
        section.spawn(list).with_children(|list| {
            let mut button = |bar: Bar| bar.draw(list, px(width), paper.button);
            let key = |key: &'static str| if paper.has_keys { key } else { "" };
            button(Bar::new(MenuAct::Resume, Glyph::Play, t("继续战斗", "Resume")).call());
            if !is_online {
                let save = MenuAct::Save(SaveRequest::Save);
                let save = Bar::new(save, Glyph::Save, t("保存", "Save"));
                button(save.note(key("Ctrl S"), ink::MUTED));
                let load = MenuAct::Save(SaveRequest::Load);
                button(
                    Bar::new(load, Glyph::Load, t("读取存档", "Load"))
                        .note(key("Ctrl L"), ink::MUTED)
                        .on(has_save),
                );
                button(Bar::new(
                    MenuAct::Restart,
                    Glyph::Restart,
                    t("重新开始", "Restart"),
                ));
            }
            button(Bar::new(
                MenuAct::Options(true),
                Glyph::Options,
                t("选项", "Options"),
            ));
            if is_online {
                button(Bar::new(
                    MenuAct::Surrender,
                    Glyph::Rally,
                    t("投降", "Surrender"),
                ));
            }
            button(Bar::new(
                MenuAct::Leave,
                Glyph::Quit,
                t("离开战斗", "Leave battle"),
            ));
        });
    });
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testing::*;

    fn open_menu(game: &mut Battle) {
        let world = game.app.world_mut();
        world.resource_mut::<MatchMenuState>().visible = true;
        game.run(3.0 * FRAME);
    }

    #[test]
    fn a_running_battle_is_given_away_only_after_a_question() {
        let mut game = Battle::whole_skirmish(DESKTOP, FRAME);
        game.app.world_mut().write_message(SaveRequest::Save);
        game.run(3.0);
        for name in ["Load", "Restart", "Leave battle"] {
            open_menu(&mut game);
            let clock = shot_clock(&game.app);
            game.click_on(name);
            let place = game.control(name).expect("the answer");
            // The second half of a double press is none.
            game.click_at(place);
            game.press(KeyCode::Escape);
            game.run(3.0 * FRAME);
            assert!(game.control("Save").is_some(), "{name}: back in the menu");
            assert_eq!(shot_clock(&game.app), clock, "{name}");

            game.click_on(name);
            game.click_on("Resume");
            game.run(0.5);
            assert!(shot_clock(&game.app) > clock, "{name}: it goes on");

            open_menu(&mut game);
            let clock = shot_clock(&game.app);
            game.click_on(name);
            game.run(0.5);
            game.click_on(name);
            if name == "Leave battle" {
                game.wait_for("the title", shot_is_ready);
            } else {
                game.wait_for("the battle", shot_match_runs);
                assert!(shot_clock(&game.app) < clock - 1.0, "{name}");
                game.run(2.0);
            }
        }
    }
}
