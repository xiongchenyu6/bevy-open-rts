//! The first page, and who made the game.

use super::*;

/// What the first page shows.
#[derive(Clone, Debug, PartialEq)]
pub(super) struct Title {
    paper: Paper,
    missions_done: usize,
    /// Name and clock of the battle to go on with.
    unfinished: Option<(&'static str, String)>,
    save_problem: Option<String>,
}

pub(super) fn show(
    mut commands: Commands,
    screen: Res<Screen>,
    memory: Res<MenuMemory>,
    progress: Res<CampaignProgress>,
    bodies: Query<BodyItem<Title>, With<PageBody>>,
) {
    let Ok((body, shown)) = bodies.single() else {
        return;
    };
    let title = Title {
        paper: Paper::of(&screen),
        missions_done: (0..CAMPAIGN_MISSIONS.len())
            .filter(|i| progress.completed(*i))
            .count(),
        unfinished: (memory.unfinished.as_ref())
            .map(|save| (save.name(), clock_text(save.battlefield.clock))),
        save_problem: memory.save_problem.clone(),
    };
    redraw(&mut commands, body, shown, title, |parent, title| {
        title.draw(parent)
    });
}

impl Title {
    fn draw(&self, parent: &mut ChildSpawnerCommands) {
        let paper = &self.paper;
        let (size, left) = if paper.is_phone {
            (46.0, 26.0)
        } else {
            (104.0, 84.0)
        };
        let whole = Node {
            width: percent(100),
            height: percent(100),
            padding: UiRect::axes(px(left), px(paper.margin)),
            justify_content: JustifyContent::Center,
            ..column(paper.gap)
        };
        parent.spawn(whole).with_children(|page| {
            page.spawn((
                words("OPEN RTS", Letters::Title(size), ink::TEXT),
                TextShadow {
                    offset: Vec2::splat(size * 0.03),
                    color: Color::srgba(0., 0., 0., 0.6),
                },
            ));
            // The colours of the three factions.
            page.spawn(row(6.0)).with_children(|line| {
                for faction in SkirmishFaction::ALL {
                    let stripe = Node {
                        width: px(size * 1.02),
                        height: px(size * 0.06),
                        ..default()
                    };
                    line.spawn((stripe, BackgroundColor(accent(Some(faction)))));
                }
            });
            page.spawn(Node {
                height: px(paper.gap * 1.2),
                ..default()
            });

            let columns = if paper.is_phone { 2 } else { 1 };
            let width = if paper.is_phone { 226.0 } else { 372.0 };
            let list = Node {
                width: px(width * columns as f32 + paper.gap + 1.0),
                flex_wrap: FlexWrap::Wrap,
                column_gap: px(paper.gap),
                row_gap: px(paper.gap * 0.8),
                ..default()
            };
            page.spawn(list).with_children(|list| {
                let mut button = |bar: Bar| bar.draw(list, px(width), paper.button * 1.14);
                if let Some((name, clock)) = &self.unfinished {
                    let note = if paper.is_phone {
                        clock.clone()
                    } else {
                        format!("{name} · {clock}")
                    };
                    let resume = Bar::new(MenuAct::Continue, Glyph::Load, t("继续", "Continue"));
                    let hint = Hint::new(*name).text(t(
                        "回到上次离开的战斗。",
                        "Goes on with the battle you left.",
                    ));
                    button(resume.note(note, ink::TEXT).hint(hint).call());
                }
                let done = format!("{} / {}", self.missions_done, CAMPAIGN_MISSIONS.len());
                let campaign = Bar::new(
                    MenuAct::Go(AppScreen::CampaignMenu),
                    Glyph::Campaign,
                    t("战役", "Campaign"),
                )
                .note(done, ink::TEXT);
                button(if self.unfinished.is_none() {
                    campaign.call()
                } else {
                    campaign
                });
                button(Bar::new(
                    MenuAct::Go(AppScreen::SkirmishSetup),
                    Glyph::Skirmish,
                    t("遭遇战", "Skirmish"),
                ));
                button(Bar::new(
                    MenuAct::Go(AppScreen::OnlineLobby),
                    Glyph::Online,
                    t("联机对战", "Online"),
                ));
                button(Bar::new(
                    MenuAct::Go(AppScreen::OptionsMenu),
                    Glyph::Options,
                    t("选项", "Options"),
                ));
                button(Bar::new(
                    MenuAct::Go(AppScreen::CreditsMenu),
                    Glyph::Credits,
                    t("制作名单", "Credits"),
                ));
                #[cfg(target_arch = "wasm32")]
                button(Bar::new(
                    MenuAct::Downloads,
                    Glyph::Save,
                    t("离线游玩", "Play offline"),
                ));
                #[cfg(not(target_arch = "wasm32"))]
                button(Bar::new(MenuAct::Quit, Glyph::Quit, t("退出", "Quit")));
            });
            if let Some(problem) = &self.save_problem {
                page.spawn(words(problem, Letters::Plain(paper.text), ink::BAD));
            }
        });
        let corner = Node {
            position_type: PositionType::Absolute,
            right: px(paper.margin),
            bottom: px(paper.margin * 0.6),
            ..default()
        };
        let version = concat!("v", env!("CARGO_PKG_VERSION"));
        parent.spawn((corner, words(version, Letters::Plain(14.0), ink::MUTED)));
    }
}

/// Everything in the game that others have made, with its licence.
fn credits() -> [(&'static str, &'static str); 9] {
    [
        (
            t("引擎", "Engine"),
            "Bevy and the Rust community (MIT / Apache 2.0)",
        ),
        (t("联机", "Online play"), "Matchbox (MIT / Apache 2.0)"),
        (
            t("音乐", "Music"),
            "Juggernaut, Machina, Intervention, Goliath, Red (No Vocals Alternative Mix) and \
             Monomyth – The Fall by Scott Buckley – released under CC-BY 4.0. \
             www.scottbuckley.com.au (shortened)",
        ),
        (
            t("音效", "Sounds"),
            t(
                "Freesound 与 OpenGameArt 上的录音 (CC0)",
                "Recordings from Freesound and OpenGameArt (CC0)",
            ),
        ),
        (
            t("语音", "Voices"),
            t(
                "由语音模型 Kokoro-82M 朗读 (Apache 2.0)",
                "Synthesized with Kokoro-82M (Apache 2.0)",
            ),
        ),
        (t("士兵动作", "Soldier animation"), "Mesh2Motion (CC0)"),
        (t("地面与天空", "Terrain and sky"), "Poly Haven (CC0)"),
        (
            t("字体", "Fonts"),
            "Barlow, The Barlow Project Authors (SIL OFL) · WenQuanYi Micro Hei (Apache 2.0)",
        ),
        (
            t("其余一切", "Everything else"),
            t(
                "专为本游戏制作:规则、地图、模型、特效与界面",
                "Made for this game: rules, maps, models, effects and interface",
            ),
        ),
    ]
}

pub(super) fn show_credits(
    mut commands: Commands,
    screen: Res<Screen>,
    bodies: Query<BodyItem<Paper>, With<PageBody>>,
) {
    let Ok((body, shown)) = bodies.single() else {
        return;
    };
    redraw(
        &mut commands,
        body,
        shown,
        Paper::of(&screen),
        |parent, paper| {
            let back = Some(MenuAct::Go(AppScreen::MainMenu).into());
            let title = t("制作名单", "Credits");
            frame(
                parent,
                paper,
                title,
                back,
                |_| {},
                |page| {
                    let node = Node {
                        width: percent(100),
                        flex_grow: 1.0,
                        ..default()
                    };
                    let list = Node {
                        flex_wrap: FlexWrap::Wrap,
                        column_gap: percent(4),
                        row_gap: px(paper.text * 0.5),
                        ..default()
                    };
                    section(page, paper, "", node, |section| {
                        section.spawn(list).with_children(|list| {
                            for (what, who) in credits() {
                                let entry = Node {
                                    width: percent(47),
                                    ..column(1.0)
                                };
                                list.spawn(entry).with_children(|entry| {
                                    let title = Letters::Strong(paper.text);
                                    entry.spawn(words(what, title, ink::GOLD));
                                    entry.spawn(words(who, Letters::Plain(paper.text), ink::TEXT));
                                });
                            }
                        });
                    });
                },
            );
        },
    );
}
