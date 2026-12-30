//! Who is selected, and the groups the player has made.

use super::*;

type ChosenItem<'a> = (
    Entity,
    &'a Team,
    Option<&'a Unit>,
    Option<&'a Structure>,
    Option<&'a ResourceNode>,
    Option<&'a Health>,
    Option<&'a FactionShield>,
    Option<&'a Veterancy>,
    Option<&'a UnderConstruction>,
    Option<&'a ResourceCargo>,
    Option<&'a Garrison>,
    Option<&'a VisualFaction>,
    Option<&'a Weapon>,
);

/// What a query for [`ChosenItem`] gives.
type Seen<'w, 's> = <ChosenItem<'static> as bevy::ecs::query::QueryData>::Item<'w, 's>;

/// Several units of one kind.
#[derive(Clone, Debug, PartialEq)]
pub(super) struct Kind {
    id: registry::Id,
    model: &'static str,
    name: String,
    count: usize,
    /// Of all of them together, in hundredths.
    health: u8,
}

/// One thing in detail.
#[derive(Clone, Debug, PartialEq)]
pub(super) struct Portrait {
    model: &'static str,
    name: String,
    /// Whose it is, if it is not the player's.
    owner: Option<(String, Color)>,
    health: Option<(i32, i32)>,
    shield: Option<u8>,
    rank: u8,
    /// Of the building site, in hundredths.
    built: Option<u8>,
    facts: Vec<(Glyph, String, Color)>,
    /// What it is good for.
    text: String,
    jobs: Vec<Job>,
}

/// One unit in the making.
#[derive(Clone, Debug, PartialEq)]
struct Job {
    producer: Entity,
    index: usize,
    model: &'static str,
    name: String,
    /// What is still to wait, in sixtieths.
    wait: u8,
    seconds: u32,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub(super) enum Chosen {
    #[default]
    Nobody,
    One(Box<Portrait>),
    Many(Vec<Kind>),
}

fn model_of(id: &str, faction: Option<SkirmishFaction>) -> &'static str {
    registry::appearance(id, faction).map_or("", |look| look.model)
}

#[allow(clippy::too_many_arguments)]
pub(super) fn show_chosen(
    mut commands: Commands,
    screen: Res<Screen>,
    mode: Res<CommandMode>,
    visible: Res<VisiblePlayer>,
    relations: Res<TeamRelations>,
    colours: Res<PlayerColorSlots>,
    queue: Res<BuildQueue>,
    selected: Query<ChosenItem, With<Selected>>,
    regions: Query<RegionItem<(Chosen, bool)>>,
) {
    let Some((place, _, shown)) = regions.iter().find(|item| *item.1 == Region::Chosen) else {
        return;
    };
    let mut items = selected.iter().collect::<Vec<_>>();
    items.sort_unstable_by_key(|item| item.0);
    let chosen = match items.as_slice() {
        // What is in the hand has this place.
        _ if !mode.is_empty() => Chosen::Nobody,
        [] => Chosen::Nobody,
        [one] => {
            let mut portrait = Portrait::of(one, &queue);
            if *one.1 != visible.team && *one.1 != Team::Neutral {
                let [red, green, blue] = colours.color_rgb(*one.1);
                let is_friend = relations.are_allied(*one.1, visible.team);
                let owner = if is_friend {
                    t("盟友", "Ally")
                } else {
                    t("敌人", "Enemy")
                };
                portrait.owner = Some((owner.to_string(), Color::srgb(red, green, blue)));
            }
            Chosen::One(Box::new(portrait))
        }
        many => Chosen::Many(kinds(many)),
    };
    let model = (chosen, screen.is_phone);
    redraw(
        &mut commands,
        place,
        shown,
        model,
        |parent, (chosen, is_phone)| match chosen {
            Chosen::Nobody => {}
            Chosen::One(portrait) => portrait.draw(parent, *is_phone),
            Chosen::Many(kinds) => draw_kinds(parent, kinds, *is_phone),
        },
    );
}

/// The selection by kind, the most valuable first.
fn kinds(items: &[Seen]) -> Vec<Kind> {
    let mut kinds: Vec<(Kind, f32, f32)> = Vec::new();
    for item in items {
        let Some(id) = item.2.map(|unit| unit.id).or(item.3.map(|house| house.id)) else {
            continue;
        };
        let (now, full) = item
            .5
            .map_or((1.0, 1.0), |health| (health.current, health.max));
        if let Some((kind, sum, most)) = kinds.iter_mut().find(|(kind, ..)| kind.id == id) {
            kind.count += 1;
            *sum += now;
            *most += full;
            continue;
        }
        let faction = item.11.map(|faction| faction.0);
        let kind = Kind {
            id,
            model: model_of(id, faction),
            name: entity_name(id, faction).to_string(),
            count: 1,
            health: 0,
        };
        kinds.push((kind, now, full));
    }
    kinds.sort_by_key(|(kind, ..)| {
        std::cmp::Reverse(registry::entity(kind.id).map_or(0, |def| def.cost.ore))
    });
    kinds
        .into_iter()
        .map(|(kind, now, full)| Kind {
            health: (now / full.max(1.0) * 100.0).ceil() as u8,
            ..kind
        })
        .collect()
}

impl Portrait {
    fn of(item: &Seen, queue: &BuildQueue) -> Self {
        let (
            entity,
            _,
            unit,
            house,
            node,
            health,
            shield,
            veterancy,
            site,
            cargo,
            garrison,
            faction,
            weapon,
        ) = *item;
        let faction = faction.map(|faction| faction.0);
        let id = unit.map(|unit| unit.id).or(house.map(|house| house.id));
        let mut facts = Vec::new();
        if let Some(weapon) = weapon.filter(|weapon| weapon.damage > 0.0) {
            let salvo = weapon.damage * weapon.shots.max(1) as f32;
            let rate = salvo / weapon.cooldown.max(0.05);
            facts.push((Glyph::Damage, format!("{rate:.0}/s"), ink::TEXT));
            facts.push((Glyph::Reach, format!("{:.0} m", weapon.range), ink::TEXT));
        }
        if let Some(unit) = unit.filter(|unit| unit.speed > 0.0) {
            facts.push((Glyph::Speed, format!("{:.1}", unit.speed), ink::TEXT));
        }
        if let Some(cargo) = cargo {
            let load = format!("{}/{}", cargo.load(), cargo.capacity);
            facts.push((Glyph::Ore, load, ink::GOLD));
        }
        if let Some(garrison) = garrison {
            let inside = format!("{}/{}", garrison.count, garrison.capacity);
            facts.push((Glyph::Person, inside, ink::TEXT));
        }
        let def = id.and_then(registry::entity);
        if let Some(def) = def.filter(|def| def.power_delta != 0) {
            let colour = if def.power_delta > 0 {
                ink::GOOD
            } else {
                ink::POWER
            };
            facts.push((Glyph::Energy, format!("{:+}", def.power_delta), colour));
        }
        if let Some(node) = node {
            let (glyph, colour) = match node.kind {
                ResourceKind::Ore => (Glyph::Ore, ink::GOLD),
                ResourceKind::Crystal => (Glyph::Crystal, ink::CRYSTAL),
            };
            facts.push((glyph, node.amount.to_string(), colour));
        }
        let jobs = queue.of(entity).enumerate().map(|(index, job)| Job {
            producer: entity,
            index,
            model: model_of(job.product, faction),
            name: entity_name(job.product, faction).to_string(),
            wait: ((1.0 - job.progress()) * 60.0).ceil() as u8,
            seconds: job.remaining.ceil() as u32,
        });
        Self {
            model: match node.map(|node| node.kind) {
                Some(ResourceKind::Ore) => DEPOSITS[0],
                Some(ResourceKind::Crystal) => DEPOSITS[1],
                None => id.map_or("", |id| model_of(id, faction)),
            },
            name: match node {
                Some(node) => node.kind.label().to_string(),
                None => id.map_or(String::new(), |id| entity_name(id, faction).to_string()),
            },
            owner: None,
            health: health.map(|health| (health.current.ceil() as i32, health.max as i32)),
            shield: shield
                .filter(|shield| shield.max > 0.0)
                .map(|shield| (shield.current / shield.max * 100.0) as u8),
            rank: veterancy.map_or(0, |veterancy| veterancy.rank),
            built: site.map(|site| (site.progress() * 100.0) as u8),
            facts,
            text: id.map_or(String::new(), |id| entity_purpose(id, faction).to_string()),
            jobs: jobs.collect(),
        }
    }

    fn draw(&self, parent: &mut ChildSpawnerCommands, is_phone: bool) {
        let (picture, wide) = if is_phone {
            (58.0, 200.0)
        } else {
            (92.0, 320.0)
        };
        let panel = Node {
            padding: UiRect::all(px(6)),
            ..row(9.0)
        };
        let hint = Hint::new(self.name.clone()).text(self.text.clone());
        let control = Control::new(Act::Nothing).hint(hint);
        parent
            .spawn((panel, Plate::new(PlateKind::Panel)))
            .with_children(|panel| {
                let frame = Node {
                    width: px(picture),
                    height: px(picture),
                    ..default()
                };
                let frame = (
                    Node {
                        align_items: AlignItems::Center,
                        justify_content: JustifyContent::Center,
                        ..frame
                    },
                    Plate::new(PlateKind::Cell),
                    control,
                );
                panel.spawn(frame).with_children(|frame| {
                    let inside = px(picture - 6.0);
                    let inside = Node {
                        width: inside,
                        height: inside,
                        ..default()
                    };
                    frame.spawn((inside, Cameo(self.model), Faded(false)));
                });
                let side = Node {
                    width: px(wide - picture),
                    ..column(if is_phone { 2.0 } else { 5.0 })
                };
                panel.spawn(side).with_children(|side| {
                    side.spawn(row(6.0)).with_children(|line| {
                        let size = if is_phone { 16.0 } else { 20.0 };
                        line.spawn(words(&self.name, Letters::Strong(size), ink::TEXT));
                        for _ in 0..self.rank {
                            line.spawn(glyph_of(Glyph::Star, size * 0.8, ink::GOLD));
                        }
                        if let Some((owner, colour)) = &self.owner {
                            line.spawn(words(owner, Letters::Strong(size * 0.8), *colour));
                        }
                    });
                    if let Some(built) = self.built {
                        let share = built as f32 / 100.0;
                        bar(side, percent(100), 9.0, share, ink::POWER);
                    }
                    if let Some((now, full)) = self.health {
                        let share = now as f32 / full.max(1) as f32;
                        bar(side, percent(100), 9.0, share, health_colour(share));
                        if let Some(shield) = self.shield {
                            bar(side, percent(100), 5.0, shield as f32 / 100.0, ink::POWER);
                        }
                    }
                    let size = if is_phone { 14.0 } else { 16.0 };
                    side.spawn(Node {
                        flex_wrap: FlexWrap::Wrap,
                        ..row(12.0)
                    })
                    .with_children(|line| {
                        if let Some((now, full)) = self.health {
                            let text = format!("{now}/{full}");
                            figure_of(line, Glyph::Health, &text, size, ink::GOOD, ink::TEXT);
                        }
                        for (glyph, text, colour) in &self.facts {
                            figure_of(line, *glyph, text, size, ink::MUTED, *colour);
                        }
                    });
                    if !self.jobs.is_empty() {
                        side.spawn(row(4.0)).with_children(|line| {
                            for job in &self.jobs {
                                job.draw(line, if is_phone { 34.0 } else { 38.0 });
                            }
                        });
                    }
                });
            });
    }
}

impl Job {
    fn draw(&self, parent: &mut ChildSpawnerCommands, size: f32) {
        let hint = Hint::new(self.name.clone())
            .fact(Glyph::Clock, format!("{}s", self.seconds), ink::TEXT)
            .text(t(
                "点按可取消，费用全部返还。",
                "Press to cancel for a full refund.",
            ));
        let act = HudAct::Cancel(self.producer, self.index);
        let mut cell = Cell::new(act, Face::Model(self.model), hint);
        cell.wait = self.wait;
        cell.is_lit = self.index == 0;
        cell.draw(parent, size, None);
    }
}

fn draw_kinds(parent: &mut ChildSpawnerCommands, kinds: &[Kind], is_phone: bool) {
    let (size, most) = if is_phone { (44.0, 5) } else { (52.0, 7) };
    let panel = Node {
        padding: UiRect::all(px(6)),
        ..row(5.0)
    };
    parent
        .spawn((panel, Plate::new(PlateKind::Panel)))
        .with_children(|panel| {
            for kind in kinds.iter().take(most) {
                let hint = Hint::new(kind.name.clone())
                    .fact(Glyph::Health, format!("{}%", kind.health), ink::TEXT)
                    .text(t("只选择这一类。", "Select only this type."));
                panel.spawn(column(3.0)).with_children(|stack| {
                    let mut cell =
                        Cell::new(HudAct::OnlyKind(kind.id), Face::Model(kind.model), hint);
                    cell.count = kind.count;
                    cell.draw(stack, size, None);
                    let share = kind.health as f32 / 100.0;
                    bar(stack, px(size), 6.0, share, health_colour(share));
                });
            }
        });
}

/// A group that the player has made.
#[derive(Clone, Debug, PartialEq)]
pub(super) struct Group {
    slot: usize,
    count: usize,
    model: &'static str,
    is_chosen: bool,
    has_keys: bool,
}

pub(super) fn show_groups(
    mut commands: Commands,
    groups: Res<UnitGroups>,
    screen: Res<Screen>,
    things: Query<(
        Option<&Unit>,
        Option<&Structure>,
        Option<&VisualFaction>,
        Has<Selected>,
    )>,
    regions: Query<RegionItem<Vec<Group>>>,
) {
    let Some((place, _, shown)) = regions.iter().find(|item| *item.1 == Region::Groups) else {
        return;
    };
    let size = if screen.is_phone { 36.0 } else { 34.0 };
    let groups = groups
        .slots
        .iter()
        .enumerate()
        .filter_map(|(slot, members)| {
            let members = members
                .iter()
                .filter_map(|member| things.get(*member).ok())
                .collect::<Vec<_>>();
            let (unit, house, faction, _) = members.first()?;
            let id = unit.map(|unit| unit.id).or(house.map(|house| house.id))?;
            Some(Group {
                slot,
                count: members.len(),
                model: model_of(id, faction.map(|faction| faction.0)),
                is_chosen: members.iter().all(|(.., is_selected)| *is_selected),
                has_keys: screen.has_keys,
            })
        })
        .collect::<Vec<_>>();
    redraw(&mut commands, place, shown, groups, |parent, groups| {
        const KEYS: [&str; 9] = ["1", "2", "3", "4", "5", "6", "7", "8", "9"];
        for group in groups {
            let title = format!("{} {}", t("编队", "Group"), group.slot + 1);
            let key = KEYS[group.slot];
            let hint = Hint::new(title).key(key).text(if group.has_keys {
                t(
                    "按两次跳转到该编队。Ctrl+数字重新编队，Shift+数字加入。",
                    "Press twice to jump to it. Ctrl+number assigns the group, Shift+number adds to it.",
                )
            } else {
                t("按两次跳转到该编队。", "Press twice to jump to it.")
            });
            let mut cell = Cell::new(HudAct::Group(group.slot), Face::Model(group.model), hint);
            cell.is_lit = group.is_chosen;
            cell.note = Some((group.count.to_string(), ink::TEXT));
            cell.draw(parent, size, group.has_keys.then_some(key));
        }
    });
}
