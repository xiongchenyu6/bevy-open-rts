//! The interface over the battlefield. It stays at the edges and speaks in pictures; words are in
//! the tooltips.

use super::*;

mod acts;
mod banner;
mod card;
mod chosen;
mod facts;
mod guide;
mod minimap;
pub(crate) use card::Card;
#[cfg(test)]
pub(crate) use minimap::MapPicture;

/// What the controls over the battlefield do.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) enum HudAct {
    AttackMove,
    Patrol,
    Stop,
    Hold,
    Scatter,
    Rally,
    Repair,
    Sell,
    /// Another page of the command card.
    Turn(card::Page),
    Build(registry::Id),
    Train(registry::Id),
    /// One job of a building.
    Cancel(Entity, usize),
    Power(SupportPowerKind),
    /// Of the selection only this kind.
    OnlyKind(registry::Id),
    Group(usize),
    IdleWorker,
    Army,
    Menu,
    Pause,
    Speed,
    /// Look at the place of a message.
    Look(Vec3),
    TurnPlan,
    ConfirmPlan,
    /// Put away what the next click is for, the page of the card, or else the selection.
    GiveUp,
    /// No more help for new players.
    SkipSteps,
}

impl From<HudAct> for Act {
    fn from(act: HudAct) -> Self {
        Act::Hud(act)
    }
}

/// What Escape puts away before it opens the menu.
#[derive(SystemParam)]
pub(super) struct InHand<'w, 's> {
    mode: Res<'w, CommandMode>,
    card: Res<'w, Card>,
    selected: Query<'w, 's, (), With<Selected>>,
}

impl InHand<'_, '_> {
    pub(super) fn is_empty(&self) -> bool {
        !self.mode.has_pending_interaction()
            && self.card.page == card::Page::Main
            && self.selected.is_empty()
    }
}

/// A part of the interface and where it is.
#[derive(Component, Clone, Copy, Debug, PartialEq, Eq)]
enum Region {
    Stores,
    Goals,
    /// The first steps of a new player.
    Guide,
    Alerts,
    Buttons,
    Map,
    Chosen,
    Groups,
    Powers,
    Card,
    /// What the next click is for.
    Mode,
    /// What everybody has to see at once.
    Banner,
}

type RegionItem<'a, M> = (Entity, &'a Region, Option<&'a Shown<M>>);

#[derive(Component)]
struct HudRoot;

/// Space between the parts and the edge of the screen.
const EDGE: f32 = 8.0;
const PHONE_EDGE: f32 = 5.0;

/// Sizes that depend on the screen.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Measures {
    /// Side of a button on the command card.
    cell: f32,
    columns: usize,
    /// Side of the buttons for powers and of the small ones.
    small: f32,
    map: f32,
    edge: f32,
    text: f32,
}

impl Measures {
    fn of(screen: &Screen) -> Self {
        if screen.is_phone {
            Self {
                cell: 50.0,
                columns: 3,
                small: 44.0,
                map: 108.0,
                edge: PHONE_EDGE,
                text: 15.0,
            }
        } else {
            Self {
                cell: 56.0,
                columns: 4,
                small: 44.0,
                map: 188.0,
                edge: EDGE,
                text: 17.0,
            }
        }
    }

    /// The full command card with its frame.
    #[cfg(test)]
    fn card(&self) -> Vec2 {
        let rows = card::PLACES / self.columns;
        UVec2::new(self.columns as u32, rows as u32).as_vec2() * (self.cell + 4.0) + 12.0
    }
}

/// Puts up the interface at the start of a battle, and anew when the screen has changed. Who looks
/// around in a battle that is over needs only the map and the way back.
fn raise_hud(
    mut commands: Commands,
    screen: Res<Screen>,
    battle: Res<MatchState>,
    roots: Query<Entity, With<HudRoot>>,
    mut laid_out: Local<Option<(bool, Language, bool)>>,
) {
    let is_running = battle.is_running();
    let wanted = (screen.is_phone, screen.language, is_running);
    if *laid_out == Some(wanted) && !roots.is_empty() {
        return;
    }
    *laid_out = Some(wanted);
    for root in &roots {
        commands.entity(root).try_despawn();
    }
    let size = Measures::of(&screen);
    let edge = px(size.edge);
    let place = |node: Node| Node {
        position_type: PositionType::Absolute,
        ..node
    };
    let whole = place(Node {
        width: percent(100),
        height: percent(100),
        ..default()
    });
    commands
        .spawn((Name::new("HUD"), HudRoot, whole, MatchScopedEntity))
        .with_children(|hud| {
            hud.spawn((
                Region::Buttons,
                place(Node {
                    top: edge,
                    right: edge,
                    ..row(4.0)
                }),
                CoversBattlefield,
            ));
            // On a phone the thumbs rest at the lower corners, so the map goes to the top.
            let map_place = if screen.is_phone {
                Node {
                    left: edge,
                    top: edge,
                    ..default()
                }
            } else {
                Node {
                    left: edge,
                    bottom: edge,
                    ..default()
                }
            };
            hud.spawn((Region::Map, place(map_place), CoversBattlefield));
            if !is_running {
                return;
            }

            let middle = |node: Node| {
                place(Node {
                    left: px(0),
                    right: px(0),
                    justify_content: JustifyContent::Center,
                    ..node
                })
            };
            hud.spawn(middle(Node {
                top: px(0),
                ..default()
            }))
            .with_children(|top| {
                top.spawn((Region::Stores, Node::default(), CoversBattlefield));
            });
            let below_stores = if screen.is_phone { 44.0 } else { 58.0 };
            hud.spawn(middle(Node {
                top: px(below_stores),
                ..default()
            }))
            .with_children(|top| {
                top.spawn((Region::Banner, Node::default()));
            });
            // On a phone the stores reach over the map, so this begins below them.
            let (aside, above) = if screen.is_phone {
                (size.map + size.edge * 2.0 + 8.0, 36.0)
            } else {
                (size.edge, size.edge)
            };
            let left = Node {
                top: px(above),
                left: px(aside),
                max_width: px(if screen.is_phone { 190 } else { 290 }),
                ..column(5.0)
            };
            hud.spawn(place(left)).with_children(|left| {
                left.spawn((Region::Goals, column(4.0)));
                left.spawn((Region::Guide, column(4.0)));
                left.spawn((Region::Alerts, column(3.0)));
            });
            let beside_map = if screen.is_phone {
                size.edge
            } else {
                size.edge * 2.0 + size.map + 10.0
            };
            let below = Node {
                left: px(beside_map),
                bottom: edge,
                align_items: AlignItems::FlexStart,
                ..column(5.0)
            };
            hud.spawn(place(below)).with_children(|below| {
                below.spawn((Region::Groups, row(4.0), CoversBattlefield));
                below.spawn((Region::Chosen, Node::default(), CoversBattlefield));
            });
            let right = Node {
                right: edge,
                bottom: edge,
                align_items: AlignItems::FlexEnd,
                ..column(6.0)
            };
            hud.spawn(place(right)).with_children(|right| {
                right.spawn((Region::Powers, row(4.0), CoversBattlefield));
                right.spawn((Region::Card, Node::default(), CoversBattlefield));
            });
            let high = if screen.is_phone { 90.0 } else { 150.0 };
            hud.spawn(middle(Node {
                bottom: px(high),
                ..default()
            }))
            .with_children(|low| {
                low.spawn((Region::Mode, Node::default(), CoversBattlefield));
            });
        });
}

/// A page that takes the whole screen stands alone on it, and so does the battlefield on a picture.
fn make_way(
    page: menu::PageOver,
    bare: Option<Res<marks::Unmarked>>,
    mut roots: Query<&mut Visibility, With<HudRoot>>,
) {
    for mut root in &mut roots {
        root.set_if_neq(if page.is_full() || bare.is_some() {
            Visibility::Hidden
        } else {
            Visibility::Inherited
        });
    }
}

pub(crate) struct HudPlugin;

impl Plugin for HudPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<Card>()
            .add_plugins((minimap::MinimapPlugin, guide::GuidePlugin))
            .add_systems(
                Update,
                (
                    raise_hud,
                    make_way,
                    (
                        card::press_keys.run_if(battlefield_is_open),
                        acts::carry_out,
                        card::deal,
                        (card::show, card::show_powers, card::show_mode),
                        (
                            facts::show_stores,
                            facts::show_goals,
                            facts::show_alerts,
                            banner::show,
                            guide::show,
                        ),
                        (
                            facts::show_buttons,
                            chosen::show_chosen,
                            chosen::show_groups,
                        ),
                    )
                        .chain(),
                )
                    .chain()
                    .after(SimulationPhase::PostCombat)
                    .after(menu::end_battle)
                    .run_if(in_state(AppScreen::InMatch)),
            );
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use bevy::math::vec2;

    /// Nothing may lie over the middle of the screen, where the battle is.
    #[test]
    fn the_interface_leaves_the_battlefield_free() {
        for window in [
            [667.0, 375.0],
            [844.0, 390.0],
            [1280.0, 720.0],
            [1920.0, 1080.0],
        ] {
            let (screen, _) = Screen::of(window.into(), 1.0);
            let size = Measures::of(&screen);
            let card = size.card() + vec2(0.0, size.small + 6.0);
            let map = size.map * size.map;
            let chosen = if screen.is_phone {
                270.0 * 78.0
            } else {
                430.0 * 104.0
            };
            let covered = card.element_product() + map + chosen + 340.0 * 34.0;
            let covered = covered / screen.size.element_product();
            assert!(
                covered < 0.36,
                "{window:?}: {covered:.2} of the screen is covered"
            );
            assert!(card.y + size.edge < screen.size.y - 40.0);
        }
    }
}
