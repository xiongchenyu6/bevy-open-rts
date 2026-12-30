//! Open RTS, a real-time strategy game with three factions.
//!
//! The rules of the battle know nothing of pictures, sounds and windows. They run the same in the
//! game, on the host of an online match and in the tests. `STRUCTURE.md` shows the parts.

use std::collections::{HashMap, VecDeque};

use bevy::{
    ecs::system::SystemParam,
    prelude::*,
    window::{PrimaryWindow, WindowMode},
};
use serde::{Deserialize, Serialize};

mod ai;
mod app;
mod army;
mod bones;
mod camera;
mod campaign;
mod campaign_progress;
mod canvas;
mod combat;
mod commands;
mod dice;
#[cfg(not(target_arch = "wasm32"))]
mod duel;
mod economy;
mod effects;
mod factions;
mod figure;
mod fog;
mod footprint;
mod geometry;
mod language;
mod loading;
mod maps;
mod marks;
mod model;
mod movement;
mod nav;
mod news;
mod online;
mod orders;
mod pointer;
mod preferences;
mod production;
mod registry;
mod rules;
mod save;
mod scene;
mod selection;
mod setup;
#[cfg(not(target_arch = "wasm32"))]
mod shot_api;
mod snapshot;
mod sound;
mod spawn;
mod sprites;
mod storage;
mod support_powers;
mod teams;
mod terrain;
#[cfg(test)]
mod testing;
mod things;
mod ui;
mod view;
mod weather;
#[cfg(target_arch = "wasm32")]
mod web_delivery;

pub(crate) use ai::*;
pub(crate) use app::*;
pub(crate) use army::*;
pub(crate) use bones::*;
pub(crate) use camera::*;
pub(crate) use campaign::*;
pub(crate) use campaign_progress::*;
pub(crate) use canvas::*;
pub(crate) use combat::*;
pub(crate) use commands::*;
pub(crate) use dice::Dice;
pub(crate) use economy::*;
pub(crate) use effects::*;
pub(crate) use factions::*;
pub(crate) use figure::*;
pub(crate) use fog::*;
pub(crate) use footprint::*;
pub(crate) use geometry::*;
pub(crate) use language::*;
pub(crate) use loading::*;
pub(crate) use maps::*;
pub(crate) use marks::*;
pub(crate) use model::*;
pub(crate) use movement::*;
pub(crate) use nav::*;
pub(crate) use news::*;
pub(crate) use online::*;
pub(crate) use orders::*;
pub(crate) use pointer::*;
pub(crate) use preferences::*;
pub(crate) use production::*;
pub(crate) use registry::Id;
pub(crate) use rules::*;
pub(crate) use save::*;
pub(crate) use scene::*;
pub(crate) use selection::*;
pub(crate) use setup::*;
pub(crate) use snapshot::*;
pub(crate) use sound::*;
pub(crate) use spawn::*;
pub(crate) use sprites::*;
pub(crate) use storage::Storage;
pub(crate) use support_powers::*;
pub(crate) use teams::*;
pub(crate) use terrain::*;
pub(crate) use things::*;
pub(crate) use view::*;
pub(crate) use weather::*;

#[cfg(not(target_arch = "wasm32"))]
pub use app::finish_tasks;
pub use app::{GameAppMode, build_game_app, run_game_app};
#[cfg(not(target_arch = "wasm32"))]
pub use duel::{DuelMoment, DuelResult, DuelSide, run_duel};
#[cfg(not(target_arch = "wasm32"))]
pub use shot_api::*;
