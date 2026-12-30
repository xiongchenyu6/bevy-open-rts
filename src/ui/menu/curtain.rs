//! What is seen while something loads: the first pictures of the game, or a battle that is laid
//! out behind it.

use super::*;

#[derive(Component)]
struct CurtainRoot;

/// The filled part of the bar.
#[derive(Component)]
struct Progress;

/// The line below the bar.
#[derive(Component)]
struct Advice;

/// Advice for the wait. A battle takes one after the other.
fn advice(index: usize, has_keys: bool) -> &'static str {
    let all = [
        if has_keys {
            t(
                "闲着的工程车不会赚钱。按 F1 找到下一辆。",
                "Idle workers earn nothing. Press F1 to find the next one.",
            )
        } else {
            t(
                "闲着的工程车不会赚钱。右上角的按钮可以找到它们。",
                "Idle workers earn nothing. The button in the upper right corner finds them.",
            )
        },
        t(
            "火箭步兵克制坦克，步枪兵克制步兵。",
            "Rockets beat tanks, rifles beat infantry. Bring both.",
        ),
        t(
            "攻击移动会让部队边走边打。",
            "Attack-move makes your army engage everything it meets on the way.",
        ),
        t(
            "电力不足时，雷达与重型炮塔会停止工作。",
            "When power runs short, radar and heavy guns stop working.",
        ),
        t(
            "占领油井可以获得持续收入。",
            "A captured oil derrick pays you ore for as long as you hold it.",
        ),
        t(
            "悬崖和巨石会挡住视线与直射火力。",
            "Cliffs and boulders block shots and hide whatever is behind them.",
        ),
        t(
            "己方车辆与建筑会挡住炮火，坦克要展开成弧形。",
            "Your own vehicles and buildings block your shots. Spread your tanks around the target.",
        ),
        t(
            "榴弹炮可以越过悬崖射击，只要有人看得见目标。",
            "Howitzers can fire over cliffs as long as another unit sees the target.",
        ),
        t(
            "受损的车辆可以在维修平台上修复。",
            "A repair pad brings damaged vehicles back to full strength.",
        ),
    ];
    all[index % all.len()]
}

#[allow(clippy::too_many_arguments)]
fn draw_curtain(
    mut commands: Commands,
    screen: Res<Screen>,
    state: Res<State<AppScreen>>,
    flow: Res<MatchFlow>,
    server: Res<AssetServer>,
    settings: Res<MatchSetupSettings>,
    mission: Res<ActiveMission>,
    mut battles: Local<usize>,
    roots: Query<Entity, With<CurtainRoot>>,
) {
    let is_battle = *state.get() != AppScreen::AssetLoading;
    let is_closed = match state.get() {
        AppScreen::AssetLoading | AppScreen::RestartingMatch => true,
        AppScreen::InMatch => flow.is_behind_curtain(),
        _ => false,
    };
    if !is_closed {
        for root in &roots {
            commands.entity(root).despawn();
        }
        return;
    }
    if !roots.is_empty() {
        return;
    }
    *battles += usize::from(is_battle);
    let paper = Paper::of(&screen);
    let whole = Node {
        position_type: PositionType::Absolute,
        width: percent(100),
        height: percent(100),
        overflow: Overflow::clip(),
        ..default()
    };
    let black = BackgroundColor(Color::BLACK);
    let root = (
        Name::new("Curtain"),
        CurtainRoot,
        whole.clone(),
        black,
        GlobalZIndex(50),
        CoversBattlefield,
        Lid,
    );
    commands.spawn(root).with_children(|root| {
        if is_battle {
            root.spawn((
                Backdrop,
                Node {
                    position_type: PositionType::Absolute,
                    ..default()
                },
                ImageNode::new(server.load(TITLE_ART)),
            ));
            root.spawn((
                whole.clone(),
                BackgroundColor(Color::srgba(0.01, 0.015, 0.02, 0.80)),
            ));
        }
        let page = Node {
            width: percent(100),
            height: percent(100),
            align_items: AlignItems::Center,
            justify_content: JustifyContent::Center,
            ..column(paper.gap)
        };
        root.spawn(page).with_children(|page| {
            let wide = if paper.is_phone { 420.0 } else { 560.0 };
            if let Some(map) = skirmish_map(settings.map_id).filter(|_| is_battle) {
                let side = if paper.is_phone { 170.0 } else { 330.0 };
                setup::draw_plan(page, map, side, |start| {
                    let index = settings
                        .player_spawn_slots
                        .iter()
                        .position(|slot| *slot == start)?;
                    settings.active_teams.get(index).filter(|plays| **plays)?;
                    let slot = settings.player_color_slots.get(index)?;
                    Some((
                        player_color(*slot),
                        if paper.is_phone { 18.0 } else { 26.0 },
                    ))
                });
                let name = mission
                    .def()
                    .map_or(localized_map_name(map), |mission| mission.name());
                page.spawn(words(name, Letters::Title(paper.text * 2.2), ink::TEXT));
            } else {
                page.spawn(words(
                    "OPEN RTS",
                    Letters::Title(paper.text * 4.0),
                    ink::TEXT,
                ));
            }
            let track = Node {
                width: px(wide),
                height: px(8),
                padding: UiRect::all(px(1)),
                ..default()
            };
            let dark = BackgroundColor(Color::srgba(1.0, 1.0, 1.0, 0.12));
            page.spawn((track, dark)).with_children(|track| {
                let full = Node {
                    width: percent(0),
                    height: percent(100),
                    ..default()
                };
                track.spawn((Progress, full, BackgroundColor(ink::GOLD)));
            });
            if is_battle {
                let advice = advice(*battles, paper.has_keys);
                let advice = words(advice, Letters::Plain(paper.text), ink::MUTED);
                page.spawn((Advice, advice));
            }
        });
    });
}

fn fill_bar(arrivals: Res<Arrivals>, mut bars: Query<&mut Node, With<Progress>>) {
    for mut bar in &mut bars {
        bar.width = percent(arrivals.share() * 100.0);
    }
}

fn name_the_wait(flow: Res<MatchFlow>, mut lines: Query<&mut Text, With<Advice>>) {
    if flow.is_waiting && !flow.is_covered {
        for mut line in &mut lines {
            line.set_if_neq(Text::new(t(
                "等待其他玩家…",
                "Waiting for the other players…",
            )));
        }
    }
}

pub(super) struct CurtainPlugin;

impl Plugin for CurtainPlugin {
    fn build(&self, app: &mut App) {
        app.add_systems(
            Update,
            (draw_curtain, fill_bar, name_the_wait)
                .chain()
                .after(SimulationPhase::PostCombat),
        );
    }
}
