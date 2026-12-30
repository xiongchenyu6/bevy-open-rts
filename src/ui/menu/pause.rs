//! The menu over a battle.

use super::*;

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
    screen: Res<Screen>,
    menu: Res<MatchMenuState>,
    memory: Res<MenuMemory>,
    battle: Res<MatchState>,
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
    let pad = if paper.is_phone { 16.0 } else { 32.0 };
    let node = Node {
        width: px(width * columns + paper.gap * (columns - 1.0) + pad + 1.0),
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
