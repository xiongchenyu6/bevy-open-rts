//! Pieces that several screens are built from.

use super::*;

pub(crate) fn row(gap: f32) -> Node {
    Node {
        column_gap: px(gap),
        align_items: AlignItems::Center,
        ..default()
    }
}

pub(crate) fn column(gap: f32) -> Node {
    Node {
        flex_direction: FlexDirection::Column,
        row_gap: px(gap),
        ..default()
    }
}

/// The picture on a button.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) enum Face {
    Sign(Glyph),
    Model(&'static str),
}

/// A square button with a picture.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Cell {
    pub(crate) act: Act,
    pub(crate) face: Face,
    pub(crate) hint: Hint,
    /// It can be pressed.
    pub(crate) is_on: bool,
    /// Drawn as something that cannot be had now.
    pub(crate) is_faded: bool,
    pub(crate) is_lit: bool,
    pub(crate) light: Color,
    /// Small letters in the lower corner: a price or a number.
    pub(crate) note: Option<(String, Color)>,
    /// Number in the upper corner.
    pub(crate) count: usize,
    /// Share of the time that is still to wait, in steps of a sixtieth.
    pub(crate) wait: u8,
}

impl Cell {
    pub(crate) fn new(act: impl Into<Act>, face: Face, hint: Hint) -> Self {
        Self {
            act: act.into(),
            face,
            hint,
            is_on: true,
            is_faded: false,
            is_lit: false,
            light: ink::GOLD,
            note: None,
            count: 0,
            wait: 0,
        }
    }

    pub(crate) fn waiting(mut self, share: f32) -> Self {
        self.wait = (share.clamp(0.0, 1.0) * 60.0).ceil() as u8;
        self
    }

    /// Draws it. `key` is the key on the keyboard that presses it.
    pub(crate) fn draw(&self, parent: &mut ChildSpawnerCommands, size: f32, key: Option<&str>) {
        let node = Node {
            width: px(size),
            height: px(size),
            flex_shrink: 0.0,
            align_items: AlignItems::Center,
            justify_content: JustifyContent::Center,
            ..default()
        };
        let plate = Plate::new(PlateKind::Cell)
            .lit(self.is_lit)
            .off(self.is_faded && !self.is_lit)
            .light(self.light);
        let control = Control::new(self.act.clone())
            .on(self.is_on)
            .hint(self.hint.clone());
        parent.spawn((node, plate, control)).with_children(|cell| {
            match self.face {
                Face::Sign(glyph) => {
                    let colour = match (self.is_faded, self.is_lit) {
                        (true, _) => ink::FAINT,
                        (false, true) => self.light,
                        (false, false) => ink::TEXT,
                    };
                    cell.spawn(glyph_of(glyph, (size * 0.62).round(), colour));
                }
                Face::Model(model) => {
                    let inside = Node {
                        width: px(size - 5.0),
                        height: px(size - 5.0),
                        ..default()
                    };
                    cell.spawn((inside, Cameo(model), Faded(self.is_faded)));
                }
            }
            if self.wait > 0 {
                let over = Node {
                    position_type: PositionType::Absolute,
                    left: px(2.5),
                    right: px(2.5),
                    top: px(2.5),
                    bottom: px(2.5),
                    ..default()
                };
                cell.spawn((over, Waiting(self.wait as f32 / 60.0)));
            }
            let small = (size * 0.23).clamp(11.0, 15.0);
            let mut corner = |text: &str, colour: Color, place: Node| {
                let place = Node {
                    position_type: PositionType::Absolute,
                    ..place
                };
                let shade = TextShadow {
                    offset: Vec2::splat(1.0),
                    color: Color::BLACK,
                };
                cell.spawn((place, words(text, Letters::Strong(small), colour), shade));
            };
            if let Some(key) = key {
                corner(
                    key,
                    ink::MUTED,
                    Node {
                        left: px(5),
                        top: px(1),
                        ..default()
                    },
                );
            }
            if self.count > 0 {
                let place = Node {
                    right: px(5),
                    top: px(1),
                    ..default()
                };
                corner(&self.count.to_string(), ink::GOLD, place);
            }
            if let Some((note, colour)) = &self.note {
                corner(
                    note,
                    *colour,
                    Node {
                        right: px(5),
                        bottom: px(1),
                        ..default()
                    },
                );
            }
        });
    }
}

/// The picture of a map from above.
#[derive(Component)]
pub(crate) struct MapPlan(pub(crate) Id);

/// Pixels along a side of these pictures.
const PLAN_PX: usize = 384;

/// Seconds between two maps that are drawn ahead.
const AHEAD_SECONDS: f32 = 0.35;

/// Draws the maps, one in a frame: each takes a moment. Those that are to be seen come first, the
/// others while the player still reads the menu.
fn draw_plans(
    mut commands: Commands,
    time: Res<Time<Real>>,
    screen: Res<State<AppScreen>>,
    mut images: ResMut<Assets<Image>>,
    mut plans: Local<HashMap<Id, Handle<Image>>>,
    mut last: Local<f32>,
    places: Query<(Entity, &MapPlan, &ComputedNode), Without<ImageNode>>,
) {
    let is_missing = |id: Id| !plans.contains_key(id);
    // The largest first.
    let shown = places
        .iter()
        .filter(|(_, plan, _)| is_missing(plan.0))
        .max_by(|a, b| a.2.size.x.total_cmp(&b.2.size.x))
        .and_then(|(_, plan, _)| skirmish_map(plan.0));
    let now = time.elapsed_secs();
    let has_time = *screen.get() != AppScreen::InMatch && now - *last > AHEAD_SECONDS;
    let ahead = SKIRMISH_MAPS.iter().find(|map| is_missing(map.id));
    if let Some(map) = shown.or(ahead.filter(|_| has_time)) {
        let picture = terrain::overview_image(&TerrainField::of(map), PLAN_PX);
        plans.insert(map.id, images.add(picture));
        *last = now;
    }
    for (place, plan, _) in &places {
        if let Some(picture) = plans.get(plan.0) {
            commands
                .entity(place)
                .insert(ImageNode::new(picture.clone()));
        }
    }
}

pub(crate) struct PiecesPlugin;

impl Plugin for PiecesPlugin {
    fn build(&self, app: &mut App) {
        app.add_systems(PostUpdate, draw_plans.after(bevy::ui::UiSystems::Layout));
    }
}

/// A filled line. `share` is what is full of it.
pub(crate) fn bar(
    parent: &mut ChildSpawnerCommands,
    width: Val,
    height: f32,
    share: f32,
    colour: Color,
) {
    let frame = Node {
        width,
        height: px(height),
        padding: UiRect::all(px(1)),
        ..default()
    };
    parent
        .spawn((frame, BackgroundColor(Color::srgba(0.0, 0.0, 0.0, 0.75))))
        .with_children(|bar| {
            let full = Node {
                width: percent(share.clamp(0.0, 1.0) * 100.0),
                height: percent(100),
                ..default()
            };
            bar.spawn((full, BackgroundColor(colour)));
        });
}

/// Colour of a bar for this share of the health.
pub(crate) fn health_colour(share: f32) -> Color {
    match share {
        0.6.. => ink::GOOD,
        0.3.. => ink::GOLD,
        _ => ink::BAD,
    }
}

/// Minutes and seconds.
pub(crate) fn clock_text(seconds: f32) -> String {
    let seconds = seconds.max(0.0) as u32;
    format!("{}:{:02}", seconds / 60, seconds % 60)
}

/// A glyph with a number beside it.
pub(crate) fn figure_of(
    parent: &mut ChildSpawnerCommands,
    glyph: Glyph,
    text: &str,
    size: f32,
    tint: Color,
    colour: Color,
) {
    parent.spawn(row(5.0)).with_children(|pair| {
        pair.spawn(glyph_of(glyph, (size * 1.1).round(), tint));
        pair.spawn(words(text, Letters::Strong(size), colour));
    });
}
