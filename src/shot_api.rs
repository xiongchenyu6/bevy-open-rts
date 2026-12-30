//! What the `shot` tool needs from inside the game: the game without a window, a hand on mouse
//! and keyboard, and a few things that a player cannot do.

use bevy::{
    app::PluginGroupBuilder,
    camera::{RenderTarget, ScalingMode, visibility::VisibilitySystems},
    diagnostic::DiagnosticsStore,
    ecs::system::RunSystemOnce,
    input::{
        ButtonState,
        keyboard::{Key, KeyboardInput, NativeKey, NativeKeyCode},
        mouse::{MouseButtonInput, MouseScrollUnit, MouseWheel},
        touch::{TouchInput, TouchPhase},
    },
    render::{diagnostic::RenderDiagnosticsPlugin, render_resource::TextureFormat},
    transform::TransformSystems,
    ui::UiSystems,
    window::{WindowEvent, WindowRef, WindowResolution},
};

use crate::*;

/// The side of whoever plays here.
const OWN: Team = Team::Player(0);

/// The picture that the game draws on.
#[derive(Resource, Clone)]
pub struct ShotCanvas(pub Handle<Image>);

#[derive(Component)]
struct DrawsOnCanvas;

/// What the game is made of, but for the window: pointer, keys and fingers come from whoever runs it.
pub(crate) fn plugins_without_window(width: u32, height: u32) -> PluginGroupBuilder {
    DefaultPlugins
        .build()
        .disable::<bevy::winit::WinitPlugin>()
        .set(asset_plugin())
        .set(WindowPlugin {
            // Nobody opens it, but the pointer needs one to be in.
            primary_window: Some(Window {
                resolution: WindowResolution::new(width, height),
                ..default()
            }),
            exit_condition: bevy::window::ExitCondition::DontExit,
            ..default()
        })
}

/// The whole game with sound and picture, but without a window. `frame` is the time that passes
/// with every update. `CAPTURE_LOG=1` turns the log on.
pub fn build_shot_app(width: u32, height: u32, frame: std::time::Duration) -> App {
    let mut plugins = plugins_without_window(width, height);
    plugins = if std::env::var_os("CAPTURE_LOG").is_some() {
        plugins.set(log_plugin())
    } else {
        plugins.disable::<bevy::log::LogPlugin>()
    };
    let mut app = App::new();
    app.add_plugins(plugins)
        .add_plugins(RenderDiagnosticsPlugin)
        .insert_resource(bevy::time::TimeUpdateStrategy::ManualDuration(frame));
    add_match(&mut app);
    add_presentation(&mut app);
    // The pictures are sharp, however long they take.
    let mut preferences = app.world_mut().resource_mut::<Preferences>();
    preferences.dynamic_resolution = false;
    let canvas = Image::new_target_texture(width, height, TextureFormat::Rgba8UnormSrgb, None);
    let canvas = app.world_mut().resource_mut::<Assets<Image>>().add(canvas);
    app.insert_resource(ShotCanvas(canvas))
        .init_resource::<Hits>()
        .init_resource::<sound::SoundBook>()
        .add_systems(Last, note_hits)
        .add_systems(
            PreUpdate,
            (
                apply_preferences,
                look_at_window.before(UiSystems::Focus),
                look_at_canvas.after(UiSystems::Focus),
            ),
        )
        .add_systems(
            PostUpdate,
            look_at_canvas.before(bevy::camera::CameraUpdateSystems),
        );
    app.finish();
    app.cleanup();
    app
}

/// The interface takes clicks only from cameras that draw in a window.
fn look_at_window(mut cameras: Query<&mut RenderTarget, With<DrawsOnCanvas>>) {
    for mut target in &mut cameras {
        *target = RenderTarget::Window(WindowRef::Primary);
    }
}

fn look_at_canvas(
    mut commands: Commands,
    canvas: Res<ShotCanvas>,
    mut cameras: Query<(Entity, &mut RenderTarget), With<Camera>>,
) {
    for (entity, mut target) in &mut cameras {
        *target = RenderTarget::Image(canvas.0.clone().into());
        commands
            .entity(entity)
            .try_insert((DrawsOnCanvas, bevy::ui::IsDefaultUiCamera));
    }
}

/// Notes when a film begins, so that `tools/film_sound.py` can give it its sound.
pub fn shot_note_film(app: &mut App, name: &str) {
    let now = app.world().resource::<Time<Real>>().elapsed_secs();
    let mut book = app.world_mut().resource_mut::<sound::SoundBook>();
    book.0 += &format!("film {now:.4} {name}\n");
}

/// Everything that was heard so far.
pub fn shot_sounds(app: &App) -> &str {
    &app.world().resource::<sound::SoundBook>().0
}

/// Whether the game is through with loading and shows its main menu.
pub fn shot_is_ready(app: &App) -> bool {
    *app.world().resource::<State<AppScreen>>().get() == AppScreen::MainMenu
}

/// Starts a match on a map: a person against a computer player, as from the page for skirmishes.
pub fn shot_start_match(app: &mut App, map: &str) -> Result<(), String> {
    let map = skirmish_map(map).ok_or_else(|| format!("{map}: no such map"))?;
    let mut lobby = Lobby::skirmish();
    lobby.change(LobbyCommand::Map(map.id));
    let settings = lobby.skirmish_settings();
    app.insert_resource(settings.expect("there are two sides"));
    app.world_mut()
        .resource_mut::<NextState<AppScreen>>()
        .set(AppScreen::InMatch);
    Ok(())
}

pub fn shot_leave(app: &mut App) {
    app.world_mut()
        .resource_mut::<NextState<AppScreen>>()
        .set(AppScreen::MainMenu);
}

/// Starts a match of two computer players that is seen from above, without fog.
pub fn shot_start_duel(app: &mut App, map: &str, sides: &[DuelSide; 2]) -> Result<(), String> {
    let settings = crate::duel::duel_setup(map, sides)?;
    app.insert_resource(settings);
    app.world_mut().resource_mut::<Preferences>().first_steps = false;
    app.world_mut()
        .resource_mut::<NextState<AppScreen>>()
        .set(AppScreen::InMatch);
    Ok(())
}

/// Seconds since the match began.
pub fn shot_clock(app: &App) -> f32 {
    app.world().resource::<MatchState>().clock
}

pub fn shot_match_is_over(app: &App) -> bool {
    !app.world().resource::<MatchState>().is_running()
}

/// Without drawing, time passes faster.
pub fn shot_draw(app: &mut App, draws: bool) {
    let world = app.world_mut();
    let mut cameras = world.query::<&mut Camera>();
    for mut camera in cameras.iter_mut(world) {
        camera.is_active = draws;
    }
}

/// How many milliseconds the graphics card needs for each part of a picture, the longest first.
pub fn shot_passes(app: &App) -> String {
    let store = app.world().resource::<DiagnosticsStore>();
    let mut passes = store
        .iter()
        .filter_map(|pass| {
            let name = pass.path().as_str().strip_prefix("render/")?;
            let name = name.strip_suffix("/elapsed_gpu")?;
            let mut times = pass.values().copied().collect::<Vec<_>>();
            times.sort_by(f64::total_cmp);
            Some((name, *times.get(times.len() / 2)?))
        })
        .collect::<Vec<_>>();
    passes.sort_by(|a, b| b.1.total_cmp(&a.1));
    passes
        .iter()
        .map(|(name, time)| format!("{name} {time:.2}"))
        .collect::<Vec<_>>()
        .join(", ")
}

/// Where hits landed in the last seconds.
#[derive(Resource, Default)]
struct Hits(VecDeque<(Vec3, f32)>);

fn note_hits(time: Res<Time>, mut struck: MessageReader<Struck>, mut hits: ResMut<Hits>) {
    let now = time.elapsed_secs();
    hits.0.extend(struck.read().map(|hit| (hit.at, now)));
    while hits.0.front().is_some_and(|(_, then)| now - then > 2.5) {
        hits.0.pop_front();
    }
}

/// Puts the camera over the place where most of the last hits landed, when two armies are at it.
/// False when there is no such place.
pub fn shot_look_at_fight(app: &mut App, distance: f32) -> bool {
    let world = app.world_mut();
    let mut armed = world.query::<(&Unit, &Team, &Transform)>();
    let armed = armed.iter(world).filter_map(|(unit, team, transform)| {
        registry::entity(unit.id)?.weapon?;
        Some((*team, transform.translation))
    });
    let armed = armed.collect::<Vec<_>>();
    let hits = world.resource::<Hits>().0.iter().map(|hit| hit.0);
    let hits = hits.collect::<Vec<_>>();
    let is_battle = |at: &Vec3| {
        let near = armed
            .iter()
            .filter(|(_, place)| xz_distance(*place, *at) < 14.0);
        let sides = near.map(|(team, _)| *team).collect::<Vec<_>>();
        let strongest = sides
            .iter()
            .map(|side| sides.iter().filter(|team| *team == side).count());
        let strongest = strongest.max().unwrap_or(0);
        sides.len() >= 11 && sides.len() - strongest >= 3
    };
    let near = |at: &Vec3| {
        let near = hits.iter().filter(|other| xz_distance(**other, *at) < 6.0);
        near.count()
    };
    let Some(at) = hits
        .iter()
        .filter(|at| is_battle(at))
        .max_by_key(|at| near(at))
    else {
        return false;
    };
    shot_look(app, at.x, at.z, distance);
    true
}

/// Holds the weather: clear, overcast or storm.
pub fn shot_set_weather(app: &mut App, kind: &str) -> Result<(), String> {
    let kind = match kind {
        "clear" => WeatherKind::Clear,
        "overcast" => WeatherKind::Overcast,
        "storm" => WeatherKind::Storm,
        _ => return Err(format!("{kind}: no such weather")),
    };
    app.insert_resource(WeatherState {
        previous: kind,
        current: kind,
        blend: 1.0,
        phase_remaining: 10_000.0,
        step: 0,
    });
    Ok(())
}

pub fn shot_move_pointer(app: &mut App, at: Vec2) {
    let world = app.world_mut();
    let mut windows = world.query_filtered::<&mut Window, With<PrimaryWindow>>();
    if let Ok(mut window) = windows.single_mut(world) {
        window.set_cursor_position(Some(at));
    }
    let window = window_of(app);
    put_in(
        app,
        CursorMoved {
            window,
            position: at,
            delta: None,
        },
    );
}

/// The engine passes all input on in two ways, and its parts listen to one or the other.
fn put_in<T: Message + Clone + Into<WindowEvent>>(app: &mut App, input: T) {
    let world = app.world_mut();
    world.write_message::<WindowEvent>(input.clone().into());
    world.write_message(input);
}

pub fn shot_press_button(app: &mut App, button: MouseButton, is_down: bool) {
    let window = window_of(app);
    put_in(
        app,
        MouseButtonInput {
            button,
            state: state(is_down),
            window,
        },
    );
}

pub fn shot_press_key(app: &mut App, key_code: KeyCode, is_down: bool) {
    press_key(
        app,
        key_code,
        Key::Unidentified(NativeKey::Unidentified),
        is_down,
    );
}

/// A key that writes this letter.
pub fn shot_press_letter(app: &mut App, letter: char, is_down: bool) {
    let nameless = KeyCode::Unidentified(NativeKeyCode::Unidentified);
    press_key(
        app,
        nameless,
        Key::Character(letter.to_string().into()),
        is_down,
    );
}

fn press_key(app: &mut App, key_code: KeyCode, logical_key: Key, is_down: bool) {
    let window = window_of(app);
    let text = match &logical_key {
        Key::Character(text) if is_down => Some(text.clone()),
        _ => None,
    };
    put_in(
        app,
        KeyboardInput {
            key_code,
            logical_key,
            state: state(is_down),
            text,
            repeat: false,
            window,
        },
    );
}

/// Turns the wheel, up is positive.
pub fn shot_turn_wheel(app: &mut App, lines: f32) {
    let window = window_of(app);
    put_in(
        app,
        MouseWheel {
            unit: MouseScrollUnit::Line,
            x: 0.0,
            y: lines,
            window,
            phase: TouchPhase::Moved,
        },
    );
}

/// A finger touches the screen, moves on it or leaves it.
pub fn shot_touch(app: &mut App, finger: u64, position: Vec2, phase: TouchPhase) {
    let window = window_of(app);
    put_in(
        app,
        TouchInput {
            phase,
            position,
            window,
            force: None,
            id: finger,
        },
    );
}

/// The middle of a piece of the interface that can be pressed, by its name or by the text on it.
pub fn shot_find_control(app: &mut App, name: &str) -> Option<Vec2> {
    let world = app.world_mut();
    let scale = window_of_world(world).1;
    let mut controls = world.query::<(Entity, &ui::Control, &InheritedVisibility)>();
    let found = controls
        .iter(world)
        .filter(|(_, _, visible)| visible.get())
        .find(|(entity, control, _)| {
            control.hint.as_ref().is_some_and(|hint| hint.title == name)
                || says(world, *entity, name)
        })
        .map(|(entity, ..)| entity)?;
    Some(world.get::<UiGlobalTransform>(found)?.translation / scale)
}

/// Opens the campaign up to the mission after these.
pub fn shot_win_missions(app: &mut App, count: usize) {
    app.insert_resource(CampaignProgress::with_missions_won(count));
}

/// Whether a piece of the interface or something in it bears this text.
fn says(world: &World, entity: Entity, text: &str) -> bool {
    world.get::<Text>(entity).is_some_and(|own| own.0 == text)
        || world
            .get::<Children>(entity)
            .is_some_and(|children| children.iter().any(|child| says(world, child, text)))
}

fn state(is_down: bool) -> ButtonState {
    if is_down {
        ButtonState::Pressed
    } else {
        ButtonState::Released
    }
}

fn window_of(app: &mut App) -> Entity {
    window_of_world(app.world_mut()).0
}

/// The window and its pixels per logical pixel.
fn window_of_world(world: &mut World) -> (Entity, f32) {
    let mut windows = world.query_filtered::<(Entity, &Window), With<PrimaryWindow>>();
    let (entity, window) = windows.single(world).expect("there is one window");
    (entity, window.scale_factor())
}

pub fn shot_map_ids() -> Vec<&'static str> {
    SKIRMISH_MAPS.iter().map(|map| map.id).collect()
}

/// The plan of a map with starts (white), ore (yellow), crystal (blue), neutral buildings (magenta)
/// and crates (red) marked. Width, height, RGBA.
pub fn shot_map_plan(id: &str, width: usize) -> Option<(usize, usize, Vec<u8>)> {
    let map = skirmish_map(id)?;
    let field = TerrainField::of(map);
    let mut pixels = overview_pixels(&field, width);
    let height = overview_height(&field, width);
    let per_metre = width as f32 / map.size.0;
    let mut mark = |at: (f32, f32), radius: f32, colour: [u8; 3]| {
        let (cx, cy, r) = (at.0 * per_metre, at.1 * per_metre, radius * per_metre);
        for y in 0..height {
            for x in 0..width {
                let d = Vec2::new(x as f32 + 0.5 - cx, y as f32 + 0.5 - cy).length();
                if d <= r {
                    pixels[(y * width + x) * 4..][..3].copy_from_slice(&colour);
                }
            }
        }
    };
    for start in map.spawn_points {
        mark(*start, 2.8, [245, 245, 245]);
    }
    for node in map.resources {
        let colour = match node.kind {
            ResourceKind::Ore => [250, 200, 40],
            ResourceKind::Crystal => [60, 160, 255],
        };
        mark(node.position, 0.7, colour);
    }
    for tech in map.neutral_tech {
        mark(tech.position, 1.6, [230, 60, 230]);
    }
    for supply in map.supply_crates {
        mark(supply.position, 0.8, [255, 50, 40]);
    }
    Some((width, height, pixels))
}

/// Puts the camera over a place of the running match, at once.
pub fn shot_look(app: &mut App, x: f32, z: f32, distance: f32) {
    app.world_mut()
        .resource_mut::<RtsCamera>()
        .jump_to(CameraView {
            focus: Vec3::new(x, 0.0, z),
            distance,
            ..default()
        });
}

/// Hangs the camera over the middle of the map, so that a square picture shows the whole of it, and
/// takes away what the players have there.
pub fn shot_look_from_above(app: &mut App) {
    app.add_systems(
        PostUpdate,
        (
            hang_above.before(TransformSystems::Propagate),
            clear_the_land.before(VisibilitySystems::VisibilityPropagate),
        ),
    );
}

fn hang_above(
    bounds: Res<MapBounds>,
    mut cameras: Query<(&mut Transform, &mut Projection), With<MainCamera>>,
) {
    let side = 2.0 * bounds.half_width.max(bounds.half_depth);
    for (mut place, mut lens) in &mut cameras {
        *place = Transform::from_xyz(0.0, 60.0, 0.0).looking_at(Vec3::ZERO, Vec3::NEG_Z);
        *lens = Projection::Orthographic(OrthographicProjection {
            scaling_mode: ScalingMode::Fixed {
                width: side,
                height: side,
            },
            far: 100.0,
            ..OrthographicProjection::default_3d()
        });
    }
}

fn clear_the_land(teams: Query<&Team>, mut figures: Query<(&Actor, &mut Visibility)>) {
    for (figure, mut visibility) in &mut figures {
        if matches!(teams.get(figure.thing), Ok(Team::Player(_))) {
            *visibility = Visibility::Hidden;
        }
    }
}

/// The good place nearest to a point for the building that is in the hand.
pub fn shot_find_site(app: &mut App, x: f32, z: f32) -> Option<Vec3> {
    /// People build closer together than computer players.
    const LANE_M: f32 = 2.6;
    let find = move |mode: Res<CommandMode>, sites: BuildingSites| {
        let plan = mode.pending_structure_placement?;
        let def = registry::entity(plan.id)?;
        sites.find(OWN, def, Vec3::new(x, 0.0, z), plan.yaw, LANE_M)
    };
    app.world_mut().run_system_once(find).ok()?
}

/// Where an own unit or finished building with this name stands, the newest one if there are more.
pub fn shot_find_own(app: &mut App, name: &str) -> Option<Vec3> {
    let world = app.world_mut();
    let faction = Some(world.resource::<PlayerFactions>().slot_faction(OWN));
    let mut things = world.query_filtered::<
        (Entity, &Transform, &Team, Option<&Unit>, Option<&Structure>),
        Without<UnderConstruction>,
    >();
    things
        .iter(world)
        .filter(|(_, _, team, unit, structure)| {
            let id = unit.map(|unit| unit.id).or(structure.map(|made| made.id));
            **team == OWN && id.is_some_and(|id| entity_name(id, faction) == name)
        })
        .max_by_key(|(entity, ..)| *entity)
        .map(|(_, place, ..)| place.translation)
}

/// How the match stands, in a line.
pub fn shot_state(app: &mut App) -> String {
    let world = app.world_mut();
    let money = world.resource::<Economies>().get(OWN).ore;
    let mut things = world.query::<(&Team, Has<Structure>, Has<Unit>)>();
    let [mut units, mut buildings, mut foes, mut foreign] = [0; 4];
    for (team, is_building, is_unit) in things.iter(world) {
        *match (*team == OWN, is_building, is_unit) {
            (true, true, _) => &mut buildings,
            (true, _, true) => &mut units,
            (_, true, _) => &mut foreign,
            (_, _, true) => &mut foes,
            _ => continue,
        } += 1;
    }
    let clock = shot_clock(app);
    format!(
        "{clock:.0} s, {money} ore; own {units} units, {buildings} buildings; others {foes} units, {foreign} buildings"
    )
}

/// Lifts the fog of war.
pub fn shot_reveal(app: &mut App) {
    app.insert_resource(VisiblePlayer::all_players(OWN));
}

/// Puts a unit of a side on the battlefield, for a staged picture.
pub fn shot_add_unit(app: &mut App, id: &str, side: usize, place: Vec2) -> Result<(), String> {
    let def = registry::entity(id).ok_or_else(|| format!("{id}: no such unit"))?;
    let spawn = |In((id, team, place)): In<(&'static str, Team, Vec3)>,
                 mut commands: Commands,
                 mut next_id: ResMut<NextSpawnId>,
                 factions: Res<PlayerFactions>| {
        let faction = factions.faction(team);
        spawn_unit(
            &mut commands,
            &mut next_id,
            id,
            team,
            faction,
            place,
            0,
            OWN,
        );
    };
    let place = Vec3::new(place.x, 0.0, place.y);
    app.world_mut()
        .run_system_cached_with(spawn, (def.id, Team::Player(side), place))
        .map_err(|error| error.to_string())
}

/// Leaves only the battlefield on the picture.
pub fn shot_hide_interface(app: &mut App) {
    let world = app.world_mut();
    world.insert_resource(marks::Unmarked);
    world.resource_mut::<Preferences>().first_steps = false;
    let mut roots = world.query_filtered::<&mut Visibility, (With<Node>, Without<ChildOf>)>();
    for mut visibility in roots.iter_mut(world) {
        *visibility = Visibility::Hidden;
    }
}

/// Puts a model on the battlefield, `state` like `turret=40,damage=0.5,built=0.4`.
pub fn shot_place_model(
    app: &mut App,
    id: &str,
    x: f32,
    z: f32,
    turn: f32,
    state: &str,
) -> Result<(), String> {
    let model = app
        .world()
        .resource::<AssetServer>()
        .load(format!("units/{id}.model"));
    let mut figure = Figure::new(model, Color::srgb(0.75, 0.16, 0.14).into());
    figure.craft = match id.get(..2) {
        Some("de") => Craft::Cast,
        Some("ch") => Craft::Grown,
        _ => Craft::Projected,
    };
    for word in state.split(',').filter(|word| !word.is_empty()) {
        let (name, number) = word
            .split_once('=')
            .ok_or(format!("{word}: expected name=number"))?;
        let number = number
            .parse::<f32>()
            .map_err(|error| format!("{word}: {error}"))?;
        let pose = &mut figure.pose;
        match name {
            "turret" => pose.turret = number.to_radians(),
            "gun" => pose.gun = number.to_radians(),
            "recoil" => pose.recoil = number,
            "work" => pose.work = number,
            "way" => pose.way = Vec2::splat(number),
            "steer" => pose.steer = number.to_radians(),
            "gait" => pose.gait = number,
            "open" => pose.open = number,
            "damage" => figure.damage = number,
            "flash" => figure.flash = number,
            "built" => figure.built = number,
            "burnt" => figure.burnt = number,
            "charge" => figure.charge = number,
            "outline" => figure.outline = number,
            "blue" => figure.team = Color::srgb(0.12, 0.38, 0.78).into(),
            "plan" => {
                figure.plan = if number < 1.5 {
                    Plan::Allowed
                } else {
                    Plan::Forbidden
                }
            }
            "piece" => {
                figure.pieces = if number < 1.5 {
                    Pieces::Turret
                } else {
                    Pieces::WithoutTurret
                }
            }
            _ => return Err(format!("{name}: no such state")),
        }
    }
    let height = app
        .world()
        .resource::<TerrainField>()
        .height_at(Vec3::new(x, 0.0, z));
    app.world_mut().spawn((
        figure,
        Transform::from_xyz(x, height, z).with_rotation(Quat::from_rotation_y(turn.to_radians())),
        MatchScopedEntity,
    ));
    Ok(())
}

/// Whether the battle has begun: everything in it has been loaded and can be drawn.
pub fn shot_match_runs(app: &App) -> bool {
    *app.world().resource::<State<AppScreen>>().get() == AppScreen::InMatch
        && app.world().resource::<MatchFlow>().is_active()
}
