//! The missions: which are open, and what each is about.

use super::*;

#[derive(Clone, Debug, PartialEq)]
pub(super) struct Briefing {
    paper: Paper,
    /// The one that is looked at.
    mission: usize,
    /// Of each mission whether it is open and whether it is won.
    states: Vec<(bool, bool)>,
}

/// The page opens at the first mission that is not won yet.
pub(super) fn go_on(progress: Res<CampaignProgress>, mut memory: ResMut<MenuMemory>) {
    let mut missions = 0..CAMPAIGN_MISSIONS.len();
    memory.mission = missions
        .find(|index| !progress.completed(*index))
        .unwrap_or(0);
}

pub(super) fn show(
    mut commands: Commands,
    screen: Res<Screen>,
    progress: Res<CampaignProgress>,
    memory: Res<MenuMemory>,
    server: Res<AssetServer>,
    bodies: Query<BodyItem<Briefing>, With<PageBody>>,
) {
    let Ok((body, shown)) = bodies.single() else {
        return;
    };
    let states = (0..CAMPAIGN_MISSIONS.len())
        .map(|index| (progress.unlocked(index), progress.completed(index)))
        .collect::<Vec<_>>();
    let briefing = Briefing {
        paper: Paper::of(&screen),
        mission: memory.mission.min(states.len() - 1),
        states,
    };
    redraw(&mut commands, body, shown, briefing, |parent, briefing| {
        let back = MenuAct::Go(AppScreen::MainMenu);
        let paper = &briefing.paper;
        let (is_open, _) = briefing.states[briefing.mission];
        let start = |bar: &mut ChildSpawnerCommands| {
            if !is_open {
                let text = t("先完成前一个任务。", "Win the mission before it first.");
                bar.spawn(words(text, Letters::Plain(paper.text), ink::GOLD));
            }
            Bar::new(
                MenuAct::StartMission(briefing.mission),
                Glyph::Play,
                t("开始任务", "Start"),
            )
            .call()
            .on(is_open)
            .draw(bar, auto(), paper.button);
        };
        frame(
            parent,
            paper,
            t("战役", "Campaign"),
            Some(back.into()),
            start,
            |page| {
                let sides = Node {
                    flex_grow: 1.0,
                    align_items: AlignItems::Stretch,
                    min_height: px(0),
                    ..row(paper.gap)
                };
                page.spawn(sides).with_children(|sides| {
                    briefing.draw_list(sides);
                    briefing.draw_mission(sides, &server);
                });
            },
        );
    });
}

impl Briefing {
    fn list_width(&self) -> f32 {
        if self.paper.is_phone { 214.0 } else { 330.0 }
    }

    fn draw_list(&self, sides: &mut ChildSpawnerCommands) {
        let paper = &self.paper;
        let count = self.states.len() as f32;
        let gap = paper.gap * 0.6;
        let height = ((paper.body().y - gap * (count - 1.0)) / count).min(74.0);
        sides
            .spawn(Node {
                width: px(self.list_width()),
                flex_shrink: 0.0,
                ..column(gap)
            })
            .with_children(|list| {
                for (index, (is_open, is_won)) in self.states.iter().enumerate() {
                    let node = Node {
                        width: percent(100),
                        height: px(height),
                        padding: UiRect::axes(px(height * 0.24), px(0)),
                        ..row(height * 0.22)
                    };
                    let plate = Plate::new(PlateKind::Button)
                        .lit(index == self.mission)
                        .off(!is_open);
                    let control = Control::new(MenuAct::Mission(index));
                    list.spawn((node, plate, control)).with_children(|line| {
                        let ink = if *is_open { ink::TEXT } else { ink::FAINT };
                        let number = (index + 1).to_string();
                        line.spawn(words(number, Letters::Title(height * 0.56), ink::GOLD));
                        let name = CAMPAIGN_MISSIONS[index].name();
                        line.spawn(words(name, Letters::Strong(height * 0.36), ink));
                        line.spawn(Node {
                            flex_grow: 1.0,
                            ..default()
                        });
                        let sign = match (is_open, is_won) {
                            (_, true) => Some((Glyph::Good, ink::GOOD)),
                            (false, _) => Some((Glyph::Lock, ink::FAINT)),
                            _ => None,
                        };
                        if let Some((glyph, colour)) = sign {
                            line.spawn(glyph_of(glyph, height * 0.38, colour));
                        }
                    });
                }
            });
    }

    fn draw_mission(&self, sides: &mut ChildSpawnerCommands, server: &AssetServer) {
        let paper = &self.paper;
        let mission = &CAMPAIGN_MISSIONS[self.mission];
        let node = Node {
            flex_grow: 1.0,
            flex_basis: px(0),
            min_width: px(0),
            ..default()
        };
        section(sides, paper, "", node, |side| {
            let room = paper.body();
            let width = room.x - self.list_width() - paper.gap - paper.pad().x * 2.0;
            // As much of the picture as leaves room for the words.
            let height =
                (room.y - if paper.is_phone { 164.0 } else { 214.0 }).min(width / ART_SHAPE);
            let picture = Node {
                width: percent(100),
                height: px(height),
                flex_shrink: 0.0,
                overflow: Overflow::clip(),
                align_items: AlignItems::Center,
                ..default()
            };
            side.spawn(picture).with_children(|frame| {
                let whole = Node {
                    width: percent(100),
                    aspect_ratio: Some(ART_SHAPE),
                    flex_shrink: 0.0,
                    ..default()
                };
                frame.spawn((whole, ImageNode::new(server.load(mission.art))));
            });
            side.spawn(words(
                mission.name(),
                Letters::Title(paper.text * 1.6),
                ink::TEXT,
            ));
            side.spawn(words(
                mission.briefing(),
                Letters::Plain(paper.text),
                ink::TEXT,
            ));
            side.spawn(row(8.0)).with_children(|line| {
                line.spawn(glyph_of(Glyph::Objective, paper.text * 1.3, ink::GOLD));
                line.spawn(words(
                    mission.objective(),
                    Letters::Strong(paper.text),
                    ink::GOLD,
                ));
            });
            side.spawn(row(18.0)).with_children(|line| {
                for (whom, faction) in [
                    (t("你", "You"), mission.player_faction),
                    (t("敌人", "Enemy"), mission.enemy_faction),
                ] {
                    line.spawn(row(6.0)).with_children(|pair| {
                        let colour = accent(Some(faction));
                        pair.spawn(glyph_of(setup::emblem(faction), paper.text * 1.3, colour));
                        let text = about(whom, faction.label());
                        pair.spawn(words(text, Letters::Plain(paper.text), ink::TEXT));
                    });
                }
                let place = skirmish_map(mission.map_id).map_or("", localized_map_name);
                let place = about(t("地点", "Map"), place);
                line.spawn(words(place, Letters::Plain(paper.text), ink::MUTED));
            });
        });
    }
}
