//! Explanations beside what the pointer rests on.

use super::*;

/// What a control says about itself.
#[derive(Clone, Debug, Default, PartialEq)]
pub(crate) struct Hint {
    pub(crate) title: String,
    /// The key that does the same.
    pub(crate) key: Option<&'static str>,
    pub(crate) text: String,
    /// Glyphs with numbers: price, power, time.
    pub(crate) facts: Vec<(Glyph, String, Color)>,
    /// Why it cannot be pressed now.
    pub(crate) problem: Option<String>,
}

impl Hint {
    pub(crate) fn new(title: impl Into<String>) -> Self {
        Self {
            title: title.into(),
            ..default()
        }
    }

    pub(crate) fn text(mut self, text: impl Into<String>) -> Self {
        self.text = text.into();
        self
    }

    pub(crate) fn key(mut self, key: &'static str) -> Self {
        self.key = Some(key);
        self
    }

    pub(crate) fn fact(mut self, glyph: Glyph, text: impl Into<String>, colour: Color) -> Self {
        self.facts.push((glyph, text.into(), colour));
        self
    }

    pub(crate) fn problem(mut self, problem: Option<String>) -> Self {
        self.problem = problem;
        self
    }
}

const WIDTH: f32 = 236.0;
const GAP: f32 = 8.0;

#[derive(Component)]
struct Tooltip;

fn hang_up_tooltip(mut commands: Commands) {
    commands.spawn((
        Name::new("Tooltip"),
        Tooltip,
        Node {
            position_type: PositionType::Absolute,
            ..default()
        },
        GlobalZIndex(100),
        Visibility::Hidden,
    ));
}

fn explain(
    mut commands: Commands,
    hand: Res<Hand>,
    input: Res<PointerInput>,
    screen: Res<Screen>,
    controls: Query<(&Control, &ComputedNode, &UiGlobalTransform)>,
    mut tooltips: Query<
        (
            Entity,
            &mut Node,
            &mut Visibility,
            &ComputedNode,
            Option<&Shown<Hint>>,
        ),
        (With<Tooltip>, Without<Control>),
    >,
) {
    let Ok((entity, mut node, mut visibility, own, shown)) = tooltips.single_mut() else {
        return;
    };
    let asked = hand
        .question(input.is_finger)
        .and_then(|entity| controls.get(entity).ok());
    let Some((hint, body, place)) =
        asked.and_then(|(control, body, place)| Some((control.hint.as_ref()?, body, place)))
    else {
        visibility.set_if_neq(Visibility::Hidden);
        return;
    };
    let is_measured = shown.is_some_and(|shown| shown.0 == *hint) && own.size.y > 0.0;
    redraw(&mut commands, entity, shown, hint.clone(), write_hint);

    // Above or below the control, inside the screen.
    let scale = body.inverse_scale_factor;
    let half = body.size * 0.5 * scale;
    let middle = place.translation * scale;
    let size = own.size * scale;
    let above = middle.y - half.y - GAP - size.y;
    let top = if above >= GAP {
        above
    } else {
        middle.y + half.y + GAP
    };
    let left = (middle.x - size.x * 0.5).clamp(GAP, (screen.size.x - size.x - GAP).max(GAP));
    let top = top.clamp(GAP, (screen.size.y - size.y - GAP).max(GAP));
    let (left, top) = (Val::Px(left.round()), Val::Px(top.round()));
    if node.left != left || node.top != top {
        (node.left, node.top) = (left, top);
    }
    visibility.set_if_neq(if is_measured {
        Visibility::Visible
    } else {
        Visibility::Hidden
    });
}

fn write_hint(parent: &mut ChildSpawnerCommands, hint: &Hint) {
    let column = Node {
        width: Val::Px(if hint.text.is_empty() && hint.facts.is_empty() {
            0.0
        } else {
            WIDTH
        }),
        min_width: Val::Auto,
        flex_direction: FlexDirection::Column,
        row_gap: Val::Px(5.0),
        padding: UiRect::axes(Val::Px(11.0), Val::Px(8.0)),
        ..default()
    };
    let column = if hint.text.is_empty() && hint.facts.is_empty() {
        Node {
            width: Val::Auto,
            ..column
        }
    } else {
        column
    };
    parent
        .spawn((column, Plate::new(PlateKind::Tip)))
        .with_children(|tip| {
            tip.spawn(Node {
                justify_content: JustifyContent::SpaceBetween,
                column_gap: Val::Px(12.0),
                ..default()
            })
            .with_children(|row| {
                row.spawn(words(&hint.title, Letters::Strong(16.0), ink::TEXT));
                if let Some(key) = hint.key {
                    row.spawn(words(key, Letters::Strong(14.0), ink::GOLD));
                }
            });
            if !hint.facts.is_empty() {
                tip.spawn(Node {
                    column_gap: Val::Px(12.0),
                    ..default()
                })
                .with_children(|row| {
                    for (glyph, text, colour) in &hint.facts {
                        row.spawn(Node {
                            align_items: AlignItems::Center,
                            column_gap: Val::Px(4.0),
                            ..default()
                        })
                        .with_children(|fact| {
                            fact.spawn(glyph_of(*glyph, 14.0, *colour));
                            fact.spawn(words(text, Letters::Strong(14.0), *colour));
                        });
                    }
                });
            }
            if !hint.text.is_empty() {
                tip.spawn(words(&hint.text, Letters::Plain(14.0), ink::MUTED));
            }
            if let Some(problem) = &hint.problem {
                tip.spawn(words(problem, Letters::Strong(14.0), ink::BAD));
            }
        });
}

pub(crate) struct TooltipPlugin;

impl Plugin for TooltipPlugin {
    fn build(&self, app: &mut App) {
        app.add_systems(Startup, hang_up_tooltip)
            .add_systems(PostUpdate, explain.before(bevy::ui::UiSystems::Prepare));
    }
}
