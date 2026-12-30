//! Pictures of the real game, drawn offscreen without a window.
//!
//!   shot maps <dir>                                  plans of all maps
//!   shot look <map[@weather]> <dir> <WxH> <x,z,distance>...
//!       the battlefield at these places, no interface, no fog; weather is clear, overcast or storm
//!   shot above <dir> <side>
//!       every map from straight above with nothing of the players on it, in the order of the sheet
//!       `ui/maps.jpg`
//!   shot models <map[@weather]> <dir> <WxH> <x,z,distance> <id:x,z,turn[:state]>...
//!       models at these places, state like turret=40,damage=0.5 (names: `shot_place_model`)
//!   shot battle <map[@weather]> <dir> <WxH> <side> <side> <moment>...
//!       two computer players (sides like `duel`); a moment is second[+seconds][:distance[:x,z]]:
//!       a picture at this second, or a film of so many seconds; without a place it looks at the
//!       battle that is going on, or waits for the next one
//!   shot play <map|menu> <dir> <WxH> <step>...
//!       plays like a person, against a computer on this map or from the main menu. Steps:
//!       wait=<seconds> skip=<seconds> (undrawn and quicker; when the match is over it goes on
//!       after the step `end`, if there is one) built=<name> (the same, until an own building with
//!       this name stands)
//!       snap=<name> film=<name>,<seconds> press=<name of a control> try=<name> (press it if it
//!       is there) touch=<name> (with a finger) rest=<name> (keep the pointer there) type=<text>
//!       until=<name> (waits for a control that comes from the net) pace=<frames> (measures how
//!       long a frame takes, with and without the picture, and each pass on the graphics card)
//!       point=x,y click=x,y order=x,y (right button) frame=x,y,x,y tap=x,y swipe=x,y,x,y
//!       hold=<x,y or name> lift=<x,y or name> (a finger that stays) key=<KeyCode> wheel=<lines>
//!       look=x,z,distance see=<name of an own unit or building> fight=<distance> (looks at the
//!       battle that is going on, if there is one) site=x,z (looks at the best place around there
//!       for the building in the hand) reveal unit=<id>,<side>,<x>,<z> (puts a unit on the
//!       battlefield) won=<count> (the first missions of the campaign, which opens the next);
//!       places in parts of the screen, 0..1
//!
//! `CAPTURE_FRAME=0.2` lets so many seconds pass from picture to picture, like a slow computer.
#![cfg_attr(target_arch = "wasm32", no_main)]
#![cfg(not(target_arch = "wasm32"))]

use std::collections::BTreeMap;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use bevy::input::touch::TouchPhase;
use bevy::prelude::*;
use bevy::render::view::screenshot::{Screenshot, ScreenshotCaptured, save_to_disk};
use bevy_open_rts::*;

type Outcome<T = ()> = Result<T, String>;

/// For what comes from another machine, in real time.
const PATIENCE: Duration = Duration::from_secs(90);

fn main() -> std::process::ExitCode {
    let args = std::env::args().skip(1).collect::<Vec<_>>();
    let words = args.iter().map(String::as_str).collect::<Vec<_>>();
    let outcome = match words.as_slice() {
        ["maps", dir] => maps(Path::new(dir)),
        ["look", map, dir, size, places @ ..] => look(map, Path::new(dir), size, places),
        ["above", dir, side] => above(Path::new(dir), side),
        ["models", map, dir, size, place, models @ ..] => {
            show_models(map, Path::new(dir), size, place, models)
        }
        ["battle", map, dir, size, first, second, moments @ ..] => battle(
            map,
            Path::new(dir),
            size,
            [first.parse(), second.parse()],
            moments,
        ),
        ["play", map, dir, size, steps @ ..] => play(map, Path::new(dir), size, steps),
        _ => Err("usage: see the head of src/bin/shot.rs".into()),
    };
    finish_tasks();
    match outcome {
        Ok(()) => std::process::ExitCode::SUCCESS,
        Err(error) => {
            eprintln!("shot: {error}");
            std::process::ExitCode::FAILURE
        }
    }
}

fn maps(dir: &Path) -> Outcome {
    std::fs::create_dir_all(dir).map_err(|error| error.to_string())?;
    for id in shot_map_ids() {
        let (width, height, pixels) = shot_map_plan(id, 640).ok_or("no such map")?;
        let path = dir.join(format!("{id}.png"));
        let file = std::fs::File::create(&path).map_err(|error| error.to_string())?;
        let mut encoder = png::Encoder::new(file, width as u32, height as u32);
        encoder.set_color(png::ColorType::Rgba);
        encoder
            .write_header()
            .and_then(|mut writer| writer.write_image_data(&pixels))
            .map_err(|error| error.to_string())?;
    }
    Ok(())
}

fn look(map: &str, dir: &Path, size: &str, places: &[&str]) -> Outcome {
    let mut app = battlefield(map, size)?;
    for (i, place) in places.iter().enumerate() {
        let [x, z, distance] = numbers(place)?;
        shot_look(&mut app, x, z, distance);
        run(&mut app, 20);
        save(&mut app, dir.join(format!("{map}_{i}.png")))?;
    }
    Ok(())
}

fn above(dir: &Path, side: &str) -> Outcome {
    let mut app = open(&format!("{side}x{side}"))?;
    shot_look_from_above(&mut app);
    for (i, map) in shot_map_ids().into_iter().enumerate() {
        enter(&mut app, map)?;
        save(&mut app, dir.join(format!("{i}_{map}.png")))?;
        shot_leave(&mut app);
        wait_for(&mut app, "the main menu", shot_is_ready)?;
    }
    Ok(())
}

fn show_models(map: &str, dir: &Path, size: &str, place: &str, models: &[&str]) -> Outcome {
    let mut app = battlefield(map, size)?;
    let [x, z, distance] = numbers(place)?;
    shot_look(&mut app, x, z, distance);
    for model in models {
        let mut words = model.splitn(3, ':');
        let (Some(id), Some(at)) = (words.next(), words.next()) else {
            return Err(format!("{model}: expected id:x,z,turn"));
        };
        let [x, z, turn] = numbers(at)?;
        shot_place_model(&mut app, id, x, z, turn, words.next().unwrap_or_default())?;
    }
    run(&mut app, 30);
    save(&mut app, dir.join(format!("models_{map}.png")))
}

fn battle(
    map: &str,
    dir: &Path,
    size: &str,
    sides: [Outcome<DuelSide>; 2],
    moments: &[&str],
) -> Outcome {
    let [first, second] = sides;
    let mut app = open(size)?;
    let (name, weather) = map.split_once('@').unwrap_or((map, ""));
    shot_start_duel(&mut app, name, &[first?, second?])?;
    wait_for(&mut app, "the battle", shot_match_runs)?;
    if !weather.is_empty() {
        shot_set_weather(&mut app, weather)?;
    }
    shot_hide_interface(&mut app);
    for (i, moment) in moments.iter().enumerate() {
        let mut words = moment.splitn(3, ':');
        let time = words.next().unwrap_or_default();
        let (second, length) = time.split_once('+').unwrap_or((time, "0"));
        let [second] = numbers(second)?;
        let [length] = numbers(length)?;
        let [distance] = words.next().map_or(Ok([17.0]), numbers)?;
        let place = words.next().map(numbers::<2>).transpose()?;
        shot_draw(&mut app, false);
        while shot_clock(&app) < second && !shot_match_is_over(&app) {
            app.update();
        }
        let looks = |app: &mut App| match place {
            Some([x, z]) => {
                shot_look(app, x, z, distance);
                true
            }
            None => shot_look_at_fight(app, distance),
        };
        while !looks(&mut app) && !shot_match_is_over(&app) {
            app.update();
        }
        shot_draw(&mut app, true);
        run(&mut app, 8);
        let name = format!("{i}_{:.0}s", shot_clock(&app));
        if length > 0.0 {
            film(&mut app, size, &dir.join(format!("{name}.mp4")), length)?;
        } else {
            save(&mut app, dir.join(format!("{name}.png")))?;
        }
    }
    Ok(())
}

fn play(map: &str, dir: &Path, size: &str, steps: &[&str]) -> Outcome {
    let mut app = open(size)?;
    if map != "menu" {
        shot_start_match(&mut app, map)?;
        wait_for(&mut app, "the battle", shot_match_runs)?;
        run(&mut app, 10);
    }
    let [width, height] = numbers(&size.replace('x', ","))?;
    let screen = Vec2::new(width, height);
    let end = steps.iter().position(|step| *step == "end").unwrap_or(0);
    let mut next = 0;
    while let Some(step) = steps.get(next) {
        next += 1;
        let (what, how) = step.split_once('=').unwrap_or((step, ""));
        let place = |how: &str| numbers(how).map(|[x, y]| Vec2::new(x, y) * screen);
        let button = |what: &str| match what {
            "order" => MouseButton::Right,
            _ => MouseButton::Left,
        };
        match what {
            "wait" => {
                let [seconds] = numbers(how)?;
                run(&mut app, (seconds * 30.0) as usize);
            }
            "skip" => {
                let [seconds] = numbers(how)?;
                skip(&mut app, seconds, |_| false)?;
                if shot_match_is_over(&app) {
                    next = next.max(end);
                }
            }
            "built" => skip(&mut app, 120.0, |app| shot_find_own(app, how).is_some())?,
            "end" => {}
            "snap" => save(&mut app, dir.join(format!("{how}.png")))?,
            "pace" => {
                let [frames] = numbers(how)?;
                let mut measure = |is_drawn: bool| -> Outcome<f32> {
                    shot_draw(&mut app, is_drawn);
                    // A saved picture is behind everything that the card had to do.
                    save(&mut app, dir.join("pace.png"))?;
                    let begin = Instant::now();
                    run(&mut app, frames as usize);
                    save(&mut app, dir.join("pace.png"))?;
                    Ok(begin.elapsed().as_secs_f32() * 1000.0 / frames)
                };
                let (without, with) = (measure(false)?, measure(true)?);
                let state = shot_state(&mut app);
                println!("pace: {with:.1} ms a frame, {without:.1} without the picture; {state}");
                println!("pace: {}", shot_passes(&app));
            }
            "film" => {
                let (name, seconds) = how.split_once(',').ok_or("film=<name>,<seconds>")?;
                let [seconds] = numbers(seconds)?;
                film(&mut app, size, &dir.join(format!("{name}.mp4")), seconds)?;
            }
            "until" => {
                let begin = Instant::now();
                while shot_find_control(&mut app, how).is_none() {
                    if begin.elapsed() > PATIENCE {
                        return Err(format!("{how} does not come"));
                    }
                    run(&mut app, 1);
                    std::thread::sleep(Duration::from_millis(10));
                }
            }
            "press" | "rest" | "touch" | "try" => {
                let Some(at) = shot_find_control(&mut app, how) else {
                    println!("{what} {how}: not there");
                    if what == "try" {
                        continue;
                    }
                    return Err(format!("no control {how}"));
                };
                println!("{what} {how}: {:.0},{:.0}", at.x, at.y);
                if what == "touch" {
                    tap(&mut app, at);
                    continue;
                }
                shot_move_pointer(&mut app, at);
                run(&mut app, 12);
                if what != "rest" {
                    click(&mut app, MouseButton::Left);
                }
            }
            "point" => {
                shot_move_pointer(&mut app, place(how)?);
                run(&mut app, 4);
            }
            "click" | "order" => {
                shot_move_pointer(&mut app, place(how)?);
                run(&mut app, 2);
                click(&mut app, button(what));
            }
            "frame" => {
                let [x0, y0, x1, y1] = numbers(how)?;
                let (from, to) = (Vec2::new(x0, y0) * screen, Vec2::new(x1, y1) * screen);
                shot_move_pointer(&mut app, from);
                run(&mut app, 2);
                shot_press_button(&mut app, MouseButton::Left, true);
                for i in 1..=8 {
                    run(&mut app, 1);
                    shot_move_pointer(&mut app, from.lerp(to, i as f32 / 8.0));
                }
                run(&mut app, 2);
                shot_press_button(&mut app, MouseButton::Left, false);
                run(&mut app, 2);
            }
            "tap" => tap(&mut app, place(how)?),
            "hold" | "lift" => {
                let control = shot_find_control(&mut app, how);
                let at = control.map_or_else(|| place(how), Ok)?;
                let is_down = what == "hold";
                let phase = if is_down {
                    TouchPhase::Started
                } else {
                    TouchPhase::Ended
                };
                shot_touch(&mut app, 1, at, phase);
                run(&mut app, if is_down { 40 } else { 2 });
            }
            "swipe" => {
                let [x0, y0, x1, y1] = numbers(how)?;
                let (from, to) = (Vec2::new(x0, y0) * screen, Vec2::new(x1, y1) * screen);
                shot_touch(&mut app, 1, from, TouchPhase::Started);
                for i in 1..=8 {
                    run(&mut app, 1);
                    let at = from.lerp(to, i as f32 / 8.0);
                    shot_touch(&mut app, 1, at, TouchPhase::Moved);
                }
                run(&mut app, 1);
                shot_touch(&mut app, 1, to, TouchPhase::Ended);
                run(&mut app, 2);
            }
            "key" => {
                let key = key_named(how).ok_or(format!("{how}: no such key"))?;
                shot_press_key(&mut app, key, true);
                run(&mut app, 2);
                shot_press_key(&mut app, key, false);
                run(&mut app, 2);
            }
            "type" => {
                for letter in how.chars() {
                    for is_down in [true, false] {
                        shot_press_letter(&mut app, letter, is_down);
                        run(&mut app, 1);
                    }
                }
            }
            "wheel" => {
                let [lines] = numbers(how)?;
                shot_turn_wheel(&mut app, lines);
                run(&mut app, 10);
            }
            "look" => {
                let [x, z, distance] = numbers(how)?;
                shot_look(&mut app, x, z, distance);
                run(&mut app, 3);
            }
            "see" => match shot_find_own(&mut app, how) {
                Some(place) => {
                    shot_look(&mut app, place.x, place.z, 26.0);
                    run(&mut app, 3);
                }
                None => println!("{step}: there is none"),
            },
            "fight" => {
                let [distance] = numbers(how)?;
                if shot_look_at_fight(&mut app, distance) {
                    run(&mut app, 3);
                }
            }
            "site" => {
                let [x, z] = numbers(how)?;
                let site = shot_find_site(&mut app, x, z).ok_or(format!("{step}: no place"))?;
                println!("site: {},{}", site.x, site.z);
                shot_look(&mut app, site.x, site.z, 26.0);
                run(&mut app, 3);
            }
            "reveal" => shot_reveal(&mut app),
            "won" => {
                let [count] = numbers(how)?;
                shot_win_missions(&mut app, count as usize);
            }
            "unit" => {
                let (id, at) = how.split_once(',').ok_or(format!("{step}: no place"))?;
                let [side, x, z] = numbers(at)?;
                shot_add_unit(&mut app, id, side as usize, Vec2::new(x, z))?;
            }
            _ => return Err(format!("{step}: no such step")),
        }
    }
    Ok(())
}

/// Lets the match go on undrawn and quicker, for so many seconds or until it is enough.
fn skip(app: &mut App, seconds: f32, mut is_enough: impl FnMut(&mut App) -> bool) -> Outcome {
    let until = shot_clock(app) + seconds;
    shot_draw(app, false);
    while shot_clock(app) < until && !shot_match_is_over(app) && !is_enough(app) {
        let before = shot_clock(app);
        run(app, 30);
        if shot_clock(app) == before && !shot_match_is_over(app) {
            return Err(format!("skip: the battle stands still at {before:.0} s"));
        }
    }
    println!("skip: {}", shot_state(app));
    shot_draw(app, true);
    run(app, 8);
    Ok(())
}

fn click(app: &mut App, button: MouseButton) {
    shot_press_button(app, button, true);
    run(app, 2);
    shot_press_button(app, button, false);
    run(app, 3);
}

fn tap(app: &mut App, at: Vec2) {
    shot_touch(app, 1, at, TouchPhase::Started);
    run(app, 2);
    shot_touch(app, 1, at, TouchPhase::Ended);
    run(app, 4);
}

fn key_named(name: &str) -> Option<KeyCode> {
    use KeyCode::*;
    let keys = [
        KeyQ,
        KeyW,
        KeyE,
        KeyR,
        KeyA,
        KeyS,
        KeyD,
        KeyF,
        KeyZ,
        KeyX,
        KeyC,
        KeyV,
        Digit1,
        Digit2,
        Digit3,
        F1,
        F2,
        F10,
        Space,
        Tab,
        Escape,
        Enter,
        ArrowLeft,
        ArrowRight,
        ArrowUp,
        ArrowDown,
        ControlLeft,
        ShiftLeft,
        BracketLeft,
        BracketRight,
        Delete,
    ];
    keys.into_iter().find(|key| format!("{key:?}") == name)
}

fn numbers<const N: usize>(text: &str) -> Outcome<[f32; N]> {
    let numbers = text
        .split(',')
        .map(|number| {
            number
                .parse::<f32>()
                .map_err(|error| format!("{text}: {error}"))
        })
        .collect::<Outcome<Vec<_>>>()?;
    numbers
        .try_into()
        .map_err(|_| format!("{text}: expected {N} numbers"))
}

/// A running match without interface and fog.
fn battlefield(map: &str, size: &str) -> Outcome<App> {
    let mut app = open(size)?;
    enter(&mut app, map)?;
    Ok(app)
}

fn enter(app: &mut App, map: &str) -> Outcome {
    let (map, weather) = map.split_once('@').unwrap_or((map, "clear"));
    shot_start_match(app, map)?;
    wait_for(app, "the battle", shot_match_runs)?;
    shot_reveal(app);
    run(app, 60);
    shot_set_weather(app, weather)?;
    shot_hide_interface(app);
    run(app, 30);
    Ok(())
}

/// The game with all start-up assets loaded, on the main menu.
fn open(size: &str) -> Outcome<App> {
    let (width, height) = size
        .split_once('x')
        .and_then(|(w, h)| Some((w.parse().ok()?, h.parse().ok()?)))
        .ok_or_else(|| format!("{size}: expected a size like 1920x1080"))?;
    let frame = std::env::var("CAPTURE_FRAME").map_or(Ok(1.0 / 30.0), |text| text.parse());
    let frame = Duration::from_secs_f32(frame.map_err(|error| format!("CAPTURE_FRAME: {error}"))?);
    let mut app = build_shot_app(width, height, frame);
    wait_for(&mut app, "the main menu", shot_is_ready)?;
    run(&mut app, 30);
    Ok(app)
}

fn wait_for(app: &mut App, what: &str, is_there: fn(&App) -> bool) -> Outcome {
    let deadline = Instant::now() + Duration::from_secs(120);
    while !is_there(app) {
        if Instant::now() > deadline {
            return Err(format!("{what} did not load"));
        }
        app.update();
        std::thread::sleep(Duration::from_millis(5));
    }
    Ok(())
}

fn run(app: &mut App, frames: usize) {
    for _ in 0..frames {
        app.update();
    }
}

/// Films so many seconds of the game with `ffmpeg`.
fn film(app: &mut App, size: &str, path: &Path, seconds: f32) -> Outcome {
    #[derive(Resource, Default)]
    struct Reel(BTreeMap<usize, Vec<u8>>);
    let problem = |error: &dyn std::fmt::Display| format!("{}: {error}", path.display());
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent).map_err(|error| problem(&error))?;
    }
    let mut encoder = std::process::Command::new("ffmpeg")
        .args([
            "-v", "error", "-y", "-f", "rawvideo", "-pix_fmt", "rgba", "-s", size, "-r", "30",
        ])
        .args([
            "-i", "-", "-c:v", "libx264", "-crf", "20", "-pix_fmt", "yuv420p",
        ])
        .arg(path)
        .stdin(std::process::Stdio::piped())
        .spawn()
        .map_err(|error| problem(&error))?;
    let mut input = encoder.stdin.take().ok_or_else(|| problem(&"no input"))?;
    let target = app.world().resource::<ShotCanvas>().0.clone();
    let count = (seconds * 30.0) as usize;
    app.insert_resource(Reel::default());
    let name = path.file_name().unwrap_or_default().to_string_lossy();
    shot_note_film(app, &name);
    let mut written = 0;
    for i in 0..count + 200 {
        if i < count {
            app.world_mut()
                .spawn(Screenshot::image(target.clone()))
                .observe(
                    move |shot: On<ScreenshotCaptured>, mut reel: ResMut<Reel>| {
                        reel.0
                            .insert(i, shot.image.data.clone().unwrap_or_default());
                    },
                );
        }
        app.update();
        while let Some(frame) = app.world_mut().resource_mut::<Reel>().0.remove(&written) {
            input.write_all(&frame).map_err(|error| problem(&error))?;
            written += 1;
        }
        if written == count {
            break;
        }
    }
    drop(input);
    let status = encoder.wait().map_err(|error| problem(&error))?;
    if written < count || !status.success() {
        return Err(problem(&format!(
            "{written} of {count} frames, ffmpeg {status}"
        )));
    }
    let sounds = path.with_file_name("sounds.txt");
    std::fs::write(&sounds, shot_sounds(app)).map_err(|error| problem(&error))?;
    println!("{}", path.display());
    Ok(())
}

fn save(app: &mut App, path: PathBuf) -> Outcome {
    #[derive(Resource)]
    struct Saved;
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent).map_err(|error| error.to_string())?;
    }
    let target = app.world().resource::<ShotCanvas>().0.clone();
    app.world_mut().remove_resource::<Saved>();
    app.world_mut()
        .spawn(Screenshot::image(target))
        .observe(save_to_disk(path.clone()))
        .observe(|_: On<ScreenshotCaptured>, mut commands: Commands| {
            commands.insert_resource(Saved);
        });
    for _ in 0..200 {
        app.update();
        if app.world().contains_resource::<Saved>() {
            println!("{}", path.display());
            return Ok(());
        }
    }
    Err(format!("{}: the picture never arrived", path.display()))
}
