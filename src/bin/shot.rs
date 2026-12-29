//! Pictures of the real game, drawn offscreen without a window.
//!
//!   shot maps <dir>                                  plans of all maps
//!   shot look <map> <dir> <WxH> <x,z,distance>...    the battlefield at these places, no interface, no fog
#![cfg_attr(target_arch = "wasm32", no_main)]
#![cfg(not(target_arch = "wasm32"))]

use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use bevy::prelude::*;
use bevy::render::view::screenshot::{Screenshot, ScreenshotCaptured, save_to_disk};
use bevy_open_rts::*;

type Outcome<T = ()> = Result<T, String>;

fn main() -> std::process::ExitCode {
    let args = std::env::args().skip(1).collect::<Vec<_>>();
    let words = args.iter().map(String::as_str).collect::<Vec<_>>();
    let outcome = match words.as_slice() {
        ["maps", dir] => maps(Path::new(dir)),
        ["look", map, dir, size, places @ ..] => look(map, Path::new(dir), size, places),
        _ => Err("usage: see the head of src/bin/shot.rs".into()),
    };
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
    let mut app = open(size)?;
    capture_select_map(&mut app, map)?;
    start_shared_match_scene_with_current_setup(&mut app);
    shot_reveal(&mut app);
    run(&mut app, 60);
    shot_hide_interface(&mut app);
    for (i, place) in places.iter().enumerate() {
        let numbers = place
            .split(',')
            .map(|number| number.parse::<f32>().map_err(|error| error.to_string()))
            .collect::<Outcome<Vec<_>>>()?;
        let [x, z, distance] = numbers[..] else {
            return Err(format!("{place}: expected x,z,distance"));
        };
        shot_look(&mut app, x, z, distance);
        run(&mut app, 20);
        save(&mut app, dir.join(format!("{map}_{i}.png")))?;
    }
    Ok(())
}

/// The game with all start-up assets loaded, on the main menu.
fn open(size: &str) -> Outcome<App> {
    let (width, height) = size
        .split_once('x')
        .and_then(|(w, h)| Some((w.parse().ok()?, h.parse().ok()?)))
        .ok_or_else(|| format!("{size}: expected a size like 1920x1080"))?;
    let mut app = build_capture_app(width, height);
    let deadline = Instant::now() + Duration::from_secs(120);
    while !capture_startup_ready(&mut app) {
        if Instant::now() > deadline {
            return Err("start-up assets did not load".into());
        }
        app.update();
        std::thread::sleep(Duration::from_millis(5));
    }
    run(&mut app, 30);
    Ok(app)
}

fn run(app: &mut App, frames: usize) {
    for _ in 0..frames {
        app.update();
    }
}

fn save(app: &mut App, path: PathBuf) -> Outcome {
    #[derive(Resource)]
    struct Saved;
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent).map_err(|error| error.to_string())?;
    }
    let target = app.world().resource::<CaptureTarget>().0.clone();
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
