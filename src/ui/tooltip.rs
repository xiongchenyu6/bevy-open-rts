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
pub(crate) struct Tooltip;

/// A panel whose buttons are explained outside of it, so that a tip never covers their neighbours.
#[derive(Component)]
pub(crate) struct TipsOutside;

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
    parents: Query<&ChildOf>,
    panels: Query<(&ComputedNode, &UiGlobalTransform), With<TipsOutside>>,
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
        .and_then(|entity| Some((entity, controls.get(entity).ok()?)));
    let Some((control, mut hint, body, place)) =
        asked.and_then(|(entity, (control, body, place))| {
            Some((entity, control.hint.clone()?, body, place))
        })
    else {
        visibility.set_if_neq(Visibility::Hidden);
        return;
    };
    if !screen.has_keys {
        hint.key = None;
    }
    let is_measured = shown.is_some_and(|shown| shown.0 == hint) && own.size.y > 0.0;
    redraw(&mut commands, entity, shown, hint, write_hint);

    let scale = body.inverse_scale_factor;
    let frame = |body: &ComputedNode, place: &UiGlobalTransform| {
        Rect::from_center_size(place.translation * scale, body.size * scale)
    };
    let panel = parents
        .iter_ancestors(control)
        .find_map(|parent| panels.get(parent).ok())
        .map(|(body, place)| frame(body, place));
    let corner = place_of_tip(own.size * scale, frame(body, place), panel, screen.size);
    let (left, top) = (Val::Px(corner.x), Val::Px(corner.y));
    if node.left != left || node.top != top {
        (node.left, node.top) = (left, top);
    }
    visibility.set_if_neq(if is_measured {
        Visibility::Visible
    } else {
        Visibility::Hidden
    });
}

/// The upper left corner of a tip: above its control and the panel around it, or else below the
/// control, or beside the panel.
fn place_of_tip(size: Vec2, control: Rect, panel: Option<Rect>, screen: Vec2) -> Vec2 {
    let around = panel.unwrap_or(control);
    let above = around.min.y - GAP - size.y;
    let middle = control.center() - size * 0.5;
    let corner = if above >= GAP {
        Vec2::new(middle.x, above)
    } else if panel.is_some() {
        let left = around.min.x - GAP - size.x;
        let is_wide = left >= GAP || around.min.x > screen.x - around.max.x;
        Vec2::new(if is_wide { left } else { around.max.x + GAP }, middle.y)
    } else {
        Vec2::new(middle.x, control.max.y + GAP)
    };
    let last = (screen - size - GAP).max(Vec2::splat(GAP));
    corner.clamp(Vec2::splat(GAP), last).round()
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_tip_covers_neither_its_control_nor_the_panel_around_it() {
        let tip = Vec2::new(236.0, 90.0);
        let button = |x: f32, y: f32| Rect::new(x, y, x + 60.0, y + 60.0);
        for (screen, panel, control) in [
            // The command card on the desktop and on a phone, and a button at the top.
            (
                Vec2::new(1920.0, 1080.0),
                Some(Rect::new(1540.0, 800.0, 1910.0, 1070.0)),
                button(1550.0, 1000.0),
            ),
            (
                Vec2::new(844.0, 390.0),
                Some(Rect::new(640.0, 60.0, 836.0, 384.0)),
                button(700.0, 320.0),
            ),
            (Vec2::new(844.0, 390.0), None, button(760.0, 6.0)),
        ] {
            let corner = place_of_tip(tip, control, panel, screen);
            let tip = Rect::from_corners(corner, corner + tip);
            assert!(
                tip.intersect(panel.unwrap_or(control)).is_empty(),
                "{tip:?}"
            );
            assert!(tip.min.min_element() >= 0.0 && tip.max.cmple(screen).all());
        }
    }
}
