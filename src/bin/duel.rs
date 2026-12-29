//! Lets computer players fight each other without a picture.
//!
//!   duel <map> <side> <side> <minutes> [variations]
//!       a side is faction:difficulty:start, like demon:hard:1; one line of JSON for each match
#![cfg_attr(target_arch = "wasm32", no_main)]
#![cfg(not(target_arch = "wasm32"))]

use bevy_open_rts::{DuelSide, run_duel};

fn main() -> std::process::ExitCode {
    let args = std::env::args().skip(1).collect::<Vec<_>>();
    match run(&args) {
        Ok(()) => std::process::ExitCode::SUCCESS,
        Err(error) => {
            eprintln!("duel: {error}");
            std::process::ExitCode::FAILURE
        }
    }
}

fn run(args: &[String]) -> Result<(), String> {
    let (map, first, second, minutes, variations) = match args {
        [map, first, second, minutes] => (map, first, second, minutes, "1"),
        [map, first, second, minutes, variations] => {
            (map, first, second, minutes, variations.as_str())
        }
        _ => return Err("usage: duel <map> <side> <side> <minutes> [variations]".to_string()),
    };
    let sides = [first.parse::<DuelSide>()?, second.parse::<DuelSide>()?];
    let minutes = minutes
        .parse::<f32>()
        .map_err(|error| format!("{minutes}: {error}"))?;
    let variations = variations
        .parse::<u32>()
        .map_err(|error| format!("{variations}: {error}"))?;
    for variation in 0..variations {
        let result = run_duel(map, &sides, minutes * 60.0, variation)?;
        println!(
            "{}",
            serde_json::to_string(&result).map_err(|error| error.to_string())?
        );
    }
    Ok(())
}
