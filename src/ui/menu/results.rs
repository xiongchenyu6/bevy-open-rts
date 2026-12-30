//! How a battle has ended.

use super::*;

#[derive(Component)]
pub(super) struct ResultsRoot;

/// One player in the table.
#[derive(Clone, Debug, PartialEq)]
struct Line {
    name: String,
    colour: Color,
    faction: SkirmishFaction,
    is_in: bool,
    tally: Tally,
}

#[derive(Clone, Debug, PartialEq)]
pub(super) struct Results {
    paper: Paper,
    phase: MatchPhase,
    reason: &'static str,
    clock: u32,
    lines: Vec<Line>,
    /// The mission after the one that is won.
    next_mission: Option<usize>,
    is_online: bool,
    /// The players of an online match can meet again in their room.
    has_room: bool,
    /// What goes on between the players.
    status: String,
}

#[allow(clippy::too_many_arguments)]
pub(super) fn show(
    mut commands: Commands,
    screen: Res<Screen>,
    state: Res<MatchState>,
    menu: Res<MatchMenuState>,
    mission: Res<ActiveMission>,
    session: Res<OnlineSession>,
    settings: Res<MatchSetupSettings>,
    roots: Query<(Entity, Option<&Shown<Option<Results>>>), With<ResultsRoot>>,
) {
    let Ok((root, shown)) = roots.single() else {
        let whole = Node {
            position_type: PositionType::Absolute,
            width: percent(100),
            height: percent(100),
            ..default()
        };
        let root = (
            Name::new("Results"),
            ResultsRoot,
            whole,
            GlobalZIndex(10),
            MatchScopedEntity,
        );
        commands.spawn(root);
        return;
    };
    let is_over = !state.is_running() && menu.visible;
    let results = is_over.then(|| {
        let is_won = state.phase == MatchPhase::HumanVictory;
        let next = mission.0.map(|index| index + 1).filter(|_| is_won);
        let is_finale = next == Some(CAMPAIGN_MISSIONS.len());
        Results {
            paper: Paper::of(&screen),
            phase: state.phase,
            reason: if is_finale {
                t(
                    "最后一个任务也完成了。你赢得了整场战役！",
                    "That was the last mission. You have won the campaign!",
                )
            } else {
                state.result_reason
            },
            clock: state.clock as u32,
            lines: lines(&state, &settings, &session),
            next_mission: next.filter(|_| !is_finale),
            is_online: is_online_match(Some(&session)),
            has_room: session.room_code().is_some(),
            status: session.status.clone(),
        }
    });
    redraw(&mut commands, root, shown, results, |parent, results| {
        if let Some(results) = results {
            parent
                .spawn(pause::curtain(0.62))
                .with_children(|page| results.draw(page));
        }
    });
}

fn lines(state: &MatchState, settings: &MatchSetupSettings, session: &OnlineSession) -> Vec<Line> {
    let teams = player_teams(settings.active_teams.len()).enumerate();
    teams
        .filter(|(_, team)| settings.team_active(*team))
        .map(|(index, team)| {
            let controller = settings.player_controllers.get(index).copied();
            let name = match controller.and_then(|controller| controller.ai_difficulty()) {
                _ if team == settings.visible_player.team => t("你", "You").to_string(),
                Some(difficulty) => with_remark(t("电脑", "Computer"), difficulty.label()),
                None => match session.leader(team) {
                    Some(name) => name.to_string(),
                    None => format!("{} {}", t("玩家", "Player"), index + 1),
                },
            };
            Line {
                name,
                colour: player_color(settings.player_color_slots.get(index).copied().unwrap_or(0)),
                faction: settings.player_faction(team),
                is_in: state.is_in(team),
                tally: state.tallies.get(index).copied().unwrap_or_default(),
            }
        })
        .collect()
}

impl Results {
    fn draw(&self, page: &mut ChildSpawnerCommands) {
        let paper = &self.paper;
        let (title, colour) = match self.phase {
            MatchPhase::HumanVictory => (t("胜利", "Victory"), ink::GOLD),
            MatchPhase::HumanDefeat => (t("战败", "Defeat"), ink::BAD),
            _ => (t("战斗结束", "The battle is over"), ink::TEXT),
        };
        let width = if paper.is_phone { 700.0 } else { 920.0 };
        section(
            page,
            paper,
            "",
            Node {
                width: px(width),
                ..default()
            },
            |section| {
                let size = if paper.is_phone { 40.0 } else { 68.0 };
                section
                    .spawn(Node {
                        width: percent(100),
                        height: px(size * 1.2),
                        ..row(14.0)
                    })
                    .with_children(|line| {
                        line.spawn(words(title, Letters::Title(size), colour));
                        let reason = Node {
                            flex_grow: 1.0,
                            flex_shrink: 1.0,
                            ..default()
                        };
                        line.spawn((
                            reason,
                            words(self.reason, Letters::Plain(paper.text), ink::TEXT),
                        ));
                        line.spawn(glyph_of(Glyph::Clock, paper.text * 1.2, ink::MUTED));
                        let clock = clock_text(self.clock as f32);
                        line.spawn(words(clock, Letters::Strong(paper.text * 1.2), ink::TEXT));
                    });
                self.draw_table(section, width - paper.pad().x * 2.0);
                section
                    .spawn(row(paper.gap))
                    .with_children(|line| self.draw_buttons(line));
            },
        );
    }

    fn draw_table(&self, section: &mut ChildSpawnerCommands, width: f32) {
        let paper = &self.paper;
        let height = if paper.is_phone { 26.0 } else { 38.0 };
        let first = width * 0.34;
        let other = (width - first - 12.0) / 5.0;
        // What each column counts, and how to read it from a tally.
        type Column = (Glyph, &'static str, fn(&Tally) -> String);
        let columns: [Column; 5] = [
            (Glyph::Army, t("投入", "Fielded"), |tally| {
                (tally.units_made + tally.units_sent).to_string()
            }),
            (Glyph::Damage, t("消灭", "Destroyed"), |tally| {
                tally.units_destroyed.to_string()
            }),
            (Glyph::Cancel, t("损失", "Lost"), |tally| {
                tally.units_lost.to_string()
            }),
            (Glyph::Build, t("摧毁建筑", "Razed"), |tally| {
                tally.buildings_destroyed.to_string()
            }),
            (Glyph::Ore, t("矿石", "Ore"), |tally| {
                tally.ore_gathered.to_string()
            }),
        ];
        let cell = |size: f32| Node {
            width: px(size),
            justify_content: JustifyContent::Center,
            ..row(5.0)
        };
        section.spawn(row(0.0)).with_children(|head| {
            head.spawn(cell(first + 6.0));
            for (glyph, name, _) in columns {
                head.spawn(cell(other)).with_children(|cell| {
                    cell.spawn(glyph_of(glyph, height * 0.5, ink::MUTED));
                    cell.spawn(words(name, Letters::Plain(height * 0.42), ink::MUTED));
                });
            }
        });
        for line in &self.lines {
            let node = Node {
                height: px(height),
                padding: UiRect::axes(px(6), px(0)),
                ..row(0.0)
            };
            section
                .spawn((node, Plate::new(PlateKind::Well)))
                .with_children(|cells| {
                    let who = Node {
                        justify_content: JustifyContent::FlexStart,
                        ..cell(first)
                    };
                    cells.spawn(who).with_children(|who| {
                        let mark = Node {
                            width: px(6),
                            height: px(height * 0.62),
                            ..default()
                        };
                        who.spawn((mark, BackgroundColor(line.colour)));
                        let light = accent(Some(line.faction));
                        who.spawn(glyph_of(setup::emblem(line.faction), height * 0.62, light));
                        let ink = if line.is_in { ink::TEXT } else { ink::MUTED };
                        who.spawn(words(&line.name, Letters::Strong(height * 0.50), ink));
                    });
                    for (.., read) in columns {
                        cells.spawn(cell(other)).with_children(|cell| {
                            let number = read(&line.tally);
                            cell.spawn(words(number, Letters::Strong(height * 0.52), ink::TEXT));
                        });
                    }
                });
        }
    }

    fn draw_buttons(&self, line: &mut ChildSpawnerCommands) {
        let mut button = |bar: Bar| bar.draw(line, auto(), self.paper.button);
        if let Some(next) = self.next_mission {
            let name = t("下一个任务", "Next mission");
            button(Bar::new(MenuAct::StartMission(next), Glyph::Play, name).call());
        }
        if self.has_room {
            let name = t("回到房间", "Back to the room");
            button(Bar::new(MenuAct::BackToRoom, Glyph::Host, name).call());
        }
        if !self.is_online {
            let again = Bar::new(
                MenuAct::Restart,
                Glyph::Restart,
                t("再来一次", "Play again"),
            );
            button(if self.next_mission.is_none() {
                again.call()
            } else {
                again
            });
        }
        button(Bar::new(
            MenuAct::Resume,
            Glyph::Camera,
            t("查看战场", "View battlefield"),
        ));
        button(Bar::new(MenuAct::Leave, Glyph::Quit, t("离开", "Leave")));
        let status = Letters::Plain(self.paper.text);
        line.spawn(words(&self.status, status, ink::GOLD));
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testing::*;

    #[test]
    fn whoever_wins_the_last_mission_has_won_the_campaign() {
        let mut game = Battle::whole_skirmish(DESKTOP, FRAME);
        for mission in 0..CAMPAIGN_MISSIONS.len() {
            let world = game.app.world_mut();
            world.resource_mut::<ActiveMission>().0 = Some(mission);
            world.resource_mut::<MatchState>().phase = MatchPhase::HumanVictory;
            game.run(3.0 * FRAME);
            let is_last = mission + 1 == CAMPAIGN_MISSIONS.len();
            let is_told = game.says("You have won the campaign!");
            assert_eq!(is_told, is_last, "mission {mission}");
            let goes_on = game.control("Next mission").is_some();
            assert_eq!(goes_on, !is_last, "mission {mission}");
        }
    }
}
