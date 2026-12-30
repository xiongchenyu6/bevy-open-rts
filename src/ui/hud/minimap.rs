//! The map in the corner: the ground, everything the player knows of, where the view is, and
//! where something has happened. A press moves the view, the right button gives an order.

use std::f32::consts::TAU;

use bevy::{
    asset::RenderAssetUsages,
    math::{uvec2, vec2, vec4},
};

use super::*;

/// Pixels of the picture from west to east.
const ACROSS: usize = 320;
const REDRAW_SECONDS: f32 = 0.04;
/// The fog on it follows at a slower pace.
const VEIL_SECONDS: f32 = 0.2;
/// What has never been seen is dark, what is out of sight dim.
const UNSEEN: f32 = 0.36;
const REMEMBERED: f32 = 0.66;
const SEEN: f32 = 1.2;
/// An alarm is marked for this long.
const ALARM_SECONDS: f32 = 3.5;

#[derive(Component)]
pub(crate) struct MapPicture;

#[derive(Component)]
struct RadarNote;

/// A press here is one on the map.
#[derive(Component)]
struct OnMap;

/// The picture and what it is painted from. It is there once the interface has a frame for it.
#[derive(Resource)]
struct Minimap {
    image: Handle<Image>,
    ground: Vec<u8>,
    /// The ground under the fog, and which picture of the fog that was.
    veiled: Vec<u8>,
    veil: Option<u32>,
    size: UVec2,
    since_redraw: f32,
    since_veil: f32,
    /// The view follows the pointer that was pressed on the map.
    is_held: bool,
}

impl Minimap {
    /// Lays the fog over the ground.
    fn lay_veil(&mut self, fog: &FogOfWar) {
        self.veil = Some(fog.pictures);
        let columns = (0..ACROSS)
            .map(|x| (x * 2 + 1) * FOG_TEXELS / (ACROSS * 2))
            .collect::<Vec<_>>();
        let rows = self.veiled.chunks_exact_mut(ACROSS * 4);
        for (y, (row, ground)) in rows.zip(self.ground.chunks_exact(ACROSS * 4)).enumerate() {
            let shown = fog.shown_row((y as f32 + 0.5) / self.size.y as f32);
            let pixels = row.chunks_exact_mut(4).zip(ground.chunks_exact(4));
            for ((pixel, ground), column) in pixels.zip(&columns) {
                let seen = shown[*column];
                let light = UNSEEN.lerp(REMEMBERED, seen.y).lerp(SEEN, seen.x);
                let light = (light * 256.0) as u32;
                for (pixel, ground) in pixel.iter_mut().zip(ground).take(3) {
                    *pixel = (*ground as u32 * light / 256).min(255) as u8;
                }
            }
        }
    }
}

/// The ground as a picture that can be painted over again and again.
fn canvas_of(field: &TerrainField) -> Image {
    let mut image = overview_image(field, ACROSS);
    image.asset_usage = RenderAssetUsages::all();
    image
}

/// Puts the picture into its frame.
fn hang_up_map(
    mut commands: Commands,
    screen: Res<Screen>,
    field: Res<TerrainField>,
    mut images: ResMut<Assets<Image>>,
    places: Query<(Entity, &Region), Added<Region>>,
) {
    let Some((place, _)) = places.iter().find(|(_, region)| **region == Region::Map) else {
        return;
    };
    let ground = overview_pixels(&field, ACROSS);
    let minimap = Minimap {
        image: images.add(canvas_of(&field)),
        veiled: ground.clone(),
        ground,
        veil: None,
        size: uvec2(ACROSS as u32, overview_height(&field, ACROSS) as u32),
        since_redraw: REDRAW_SECONDS,
        since_veil: VEIL_SECONDS,
        is_held: false,
    };
    let shape = minimap.size.as_vec2();
    let shown = shape * Measures::of(&screen).map / shape.max_element();
    let frame = Node {
        padding: UiRect::all(px(4)),
        ..default()
    };
    commands.entity(place).with_children(|place| {
        place
            .spawn((frame, Plate::new(PlateKind::Panel)))
            .with_children(|frame| {
                frame.spawn((
                    MapPicture,
                    OnMap,
                    Control::new(Act::Nothing),
                    Node {
                        width: px(shown.x),
                        height: px(shown.y),
                        ..default()
                    },
                    ImageNode::new(minimap.image.clone()),
                ));
                let corner = Node {
                    position_type: PositionType::Absolute,
                    right: px(6),
                    top: px(6),
                    ..default()
                };
                frame.spawn((RadarNote, corner));
            });
    });
    commands.insert_resource(minimap);
}

/// Says why no enemies are on the map.
fn show_radar(
    mut commands: Commands,
    known: Known,
    notes: Query<(Entity, Option<&Shown<RadarState>>), With<RadarNote>>,
) {
    let Ok((place, shown)) = notes.single() else {
        return;
    };
    let state = if known.sees_enemies() {
        RadarState::Online
    } else {
        known.radar()
    };
    redraw(&mut commands, place, shown, state, |parent, state| {
        let text = match state {
            RadarState::Online => return,
            RadarState::MissingRadar => t(
                "没有雷达，地图上看不到敌人。请建造雷达站。",
                "The map shows no enemies without radar. Build a radar station.",
            ),
            RadarState::LowPower => t(
                "电力不足，雷达停止工作。请建造发电站。",
                "Not enough power for the radar. Build a power plant.",
            ),
        };
        let hint = Hint::new(t("雷达离线", "Radar offline")).text(text);
        let control = Control::new(Act::Nothing).hint(hint);
        parent.spawn((OnMap, glyph_of(Glyph::RadarOff, 22.0, ink::BAD), control));
    });
}

/// The picture while something is drawn on it.
struct Canvas<'a> {
    pixels: &'a mut [u8],
    size: IVec2,
}

impl Canvas<'_> {
    fn blend(&mut self, x: i32, y: i32, colour: Vec4) {
        if x < 0 || y < 0 || x >= self.size.x || y >= self.size.y {
            return;
        }
        let first = ((y * self.size.x + x) * 4) as usize;
        for (pixel, new) in self.pixels[first..first + 3]
            .iter_mut()
            .zip(colour.to_array())
        {
            *pixel = (*pixel as f32).lerp(new * 255.0, colour.w) as u8;
        }
    }

    /// A filled square.
    fn square(&mut self, middle: Vec2, half: f32, colour: Vec4) {
        let from = (middle - half).round().as_ivec2();
        let to = (middle + half).round().as_ivec2();
        for y in from.y..to.y.max(from.y + 1) {
            for x in from.x..to.x.max(from.x + 1) {
                self.blend(x, y, colour);
            }
        }
    }

    fn line(&mut self, from: Vec2, to: Vec2, colour: Vec4) {
        let steps = (to - from).abs().max_element().ceil().max(1.0);
        for i in 0..=steps as i32 {
            let at = from.lerp(to, i as f32 / steps);
            self.square(at, 0.8, colour);
        }
    }

    fn ring(&mut self, middle: Vec2, radius: f32, colour: Vec4) {
        let steps = (radius * TAU).ceil().max(8.0) as i32;
        for i in 0..steps {
            let way = Vec2::from_angle(i as f32 / steps as f32 * TAU) * radius;
            self.square(middle + way, 1.0, colour);
        }
    }
}

type MapThing<'a> = (
    &'a Transform,
    Option<&'a Team>,
    Option<&'a Footprint>,
    Has<Unit>,
    Option<&'a ResourceNode>,
    Option<&'a VisibilityState>,
    Has<FogMemoryVisible>,
    Has<SupplyCrate>,
);

/// What there is to draw.
#[derive(SystemParam)]
struct Known<'w, 's> {
    visible: Res<'w, VisiblePlayer>,
    relations: Res<'w, TeamRelations>,
    colours: Res<'w, PlayerColorSlots>,
    economies: Res<'w, Economies>,
    fog: Res<'w, FogOfWar>,
    bounds: Res<'w, MapBounds>,
    log: Res<'w, BattleLog>,
    battle: Res<'w, MatchState>,
    things: Query<'w, 's, MapThing<'static>>,
    structures: Query<
        'w,
        's,
        (
            &'static Structure,
            &'static Team,
            &'static Health,
            Option<&'static UnderConstruction>,
        ),
    >,
}

impl Known<'_, '_> {
    /// Pixels of a place on the ground.
    fn on_picture(&self, at: Vec2, size: Vec2) -> Vec2 {
        let half = vec2(self.bounds.half_width, self.bounds.half_depth);
        (at + half) / (half * 2.0) * size
    }

    fn radar(&self) -> RadarState {
        radar_state(self.visible.team, &self.economies, &self.structures)
    }

    fn sees_enemies(&self) -> bool {
        self.visible.all_players_visible() || self.radar() == RadarState::Online
    }
}

fn draw_map(
    time: Res<Time<Real>>,
    known: Known,
    mut minimap: ResMut<Minimap>,
    mut images: ResMut<Assets<Image>>,
    cameras: Query<(&Camera, &GlobalTransform), With<MainCamera>>,
) {
    minimap.since_redraw += time.delta_secs();
    minimap.since_veil += time.delta_secs();
    if minimap.since_redraw < REDRAW_SECONDS {
        return;
    }
    minimap.since_redraw = 0.0;
    if minimap.since_veil >= VEIL_SECONDS && minimap.veil != Some(known.fog.pictures) {
        minimap.since_veil = 0.0;
        minimap.lay_veil(&known.fog);
    }
    let Some(mut image) = images.get_mut(&minimap.image) else {
        return;
    };
    let Some(pixels) = image.data.as_mut() else {
        return;
    };
    let size = minimap.size.as_vec2();
    let everything = known.visible.all_players_visible();
    pixels.copy_from_slice(&minimap.veiled);

    let mut canvas = Canvas {
        pixels,
        size: minimap.size.as_ivec2(),
    };
    let metre = size.x / (known.bounds.half_width * 2.0);
    let sees_enemies = known.sees_enemies();
    let mut dots = Vec::new();
    for (transform, team, body, is_unit, node, sight, remembered, is_crate) in &known.things {
        let place = transform.translation;
        let at = known.on_picture(place.xz(), size);
        if node.is_some() || is_crate {
            if everything || known.fog.is_explored(place, *known.bounds) {
                let colour = node.map_or(Color::srgb(0.95, 0.95, 0.85), |node| node.kind.color());
                dots.push((0, at, 1.7, colour));
            }
            continue;
        }
        let (Some(team), Some(body)) = (team, body) else {
            continue;
        };
        let is_known = sight.is_none_or(|sight| sight.visible) || remembered;
        let is_foe = known.relations.are_enemies(known.visible.team, *team);
        let is_open = !is_unit && known.battle.is_exposed(*team);
        if !is_known || (is_foe && *team != Team::Neutral && !sees_enemies && !is_open) {
            continue;
        }
        let half = if is_unit {
            1.6 + 0.3 * body.size()
        } else {
            body.size() * metre * 0.9
        };
        dots.push((
            1 + i32::from(is_unit),
            at,
            half,
            known.colours.minimap_color(*team),
        ));
    }
    dots.sort_by_key(|(layer, ..)| *layer);
    for (_, at, half, colour) in dots {
        canvas.square(at, half + 1.0, vec4(0.02, 0.02, 0.03, 0.8));
        canvas.square(at, half, colour.to_srgba().to_vec4().with_w(1.0));
    }

    for line in known
        .log
        .lines
        .iter()
        .filter(|line| line.tone == Tone::Alarm)
    {
        let age = LINE_SECONDS - line.left;
        if let Some(place) = line.place.filter(|_| age < ALARM_SECONDS) {
            let beat = (age * 1.4).fract();
            let at = known.on_picture(place.xz(), size);
            canvas.ring(
                at,
                26.0 * (1.0 - beat) + 3.0,
                vec4(1.0, 0.25, 0.15, 0.35 + beat * 0.6),
            );
        }
    }

    // What the camera shows of the ground.
    let Ok((camera, eye)) = cameras.single() else {
        return;
    };
    let Some(view) = camera.logical_viewport_size() else {
        return;
    };
    let corners = [
        vec2(0.0, 0.0),
        vec2(1.0, 0.0),
        vec2(1.0, 1.0),
        vec2(0.0, 1.0),
    ]
    .map(|corner| camera.viewport_to_world(eye, corner * view).ok())
    .map(|ray| {
        let ray = ray?;
        let down = -ray.direction.y;
        let far = if down > 0.02 {
            ray.origin.y / down
        } else {
            200.0
        };
        Some(known.on_picture((ray.origin + ray.direction * far).xz(), size))
    });
    for i in 0..4 {
        if let (Some(from), Some(to)) = (corners[i], corners[(i + 1) % 4]) {
            canvas.line(from, to, vec4(1.0, 1.0, 1.0, 0.8));
        }
    }
}

/// Moves the view to where the map is pressed, or orders the selection there.
#[allow(clippy::too_many_arguments)]
fn use_map(
    windows: Query<&Window, With<PrimaryWindow>>,
    buttons: Res<ButtonInput<MouseButton>>,
    touches: Res<Touches>,
    bounds: Res<MapBounds>,
    mode: Res<CommandMode>,
    hand: Res<Hand>,
    mut minimap: ResMut<Minimap>,
    mut input: ResMut<PointerInput>,
    mut camera: ResMut<RtsCamera>,
    pictures: Query<(&ComputedNode, &UiGlobalTransform), With<MapPicture>>,
    on_map: Query<(), With<OnMap>>,
) {
    let (Ok(window), Ok((node, place))) = (windows.single(), pictures.single()) else {
        return;
    };
    let share = input
        .at
        .and_then(|at| node.normalize_point(*place, at * window.scale_factor()))
        .map(|share| share + 0.5);
    let is_over = hand.over().is_some_and(|thing| on_map.contains(thing));
    let (pressed, holds) = if input.is_finger {
        (touches.any_just_pressed(), touches.iter().next().is_some())
    } else {
        (
            buttons.just_pressed(MouseButton::Left),
            buttons.pressed(MouseButton::Left),
        )
    };
    let half = vec2(bounds.half_width, bounds.half_depth);
    let ground = share.map(|share| {
        let at = share.clamp(Vec2::ZERO, Vec2::ONE) * half * 2.0 - half;
        Vec3::new(at.x, 0.0, at.y)
    });
    // With an order in the hand a press gives it.
    let gives_order = mode.attack_move || mode.patrol || mode.rally_point;
    if is_over && (buttons.just_pressed(MouseButton::Right) || (pressed && gives_order)) {
        input.order_on_map = ground;
        return;
    }
    // A quick press may begin and end within one picture.
    let begins = pressed && is_over;
    minimap.is_held = holds && (minimap.is_held || begins);
    if (minimap.is_held || begins)
        && let Some(ground) = ground
    {
        camera.look_at(ground, *bounds);
    }
}

pub(super) struct MinimapPlugin;

impl Plugin for MinimapPlugin {
    fn build(&self, app: &mut App) {
        let is_hung_up = resource_exists::<Minimap>;
        app.add_systems(
            Update,
            (
                use_map
                    .run_if(is_hung_up)
                    .run_if(battlefield_is_open)
                    .before(SimulationPhase::UiAndManagement),
                (hang_up_map, draw_map.run_if(is_hung_up), show_radar)
                    .chain()
                    .after(SimulationPhase::PostCombat),
            )
                .run_if(in_state(AppScreen::InMatch)),
        );
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_picture_keeps_its_pixels_after_it_was_drawn() {
        let image = canvas_of(&TerrainField::of(skirmish_map("dust_basin").unwrap()));
        assert!(image.asset_usage.contains(RenderAssetUsages::MAIN_WORLD));
    }

    #[test]
    fn marks_stay_on_the_picture() {
        let mut pixels = vec![0; 20 * 10 * 4];
        let mut canvas = Canvas {
            pixels: &mut pixels,
            size: ivec2(20, 10),
        };
        canvas.square(vec2(19.5, 9.5), 4.0, Vec4::ONE);
        canvas.line(vec2(-30.0, 5.0), vec2(50.0, 5.0), Vec4::ONE);
        canvas.ring(vec2(0.0, 0.0), 12.0, Vec4::ONE);
        assert!(pixels[(5 * 20 + 10) * 4] > 200);
        assert_eq!(pixels[(3 * 20 + 15) * 4], 0);
    }
}
