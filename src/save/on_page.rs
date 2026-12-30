//! A page can be closed at any moment, and once it is hidden the game does not run any more. So the
//! game hands over the battle every few seconds, and the page writes it down when it goes.

use std::cell::RefCell;

use bevy::time::common_conditions::on_real_timer;
use js_sys::wasm_bindgen::{JsCast, prelude::Closure};

use super::*;

thread_local! {
    static NEWEST: RefCell<Option<SaveGame>> = const { RefCell::new(None) };
}

const HAND_OVER: std::time::Duration = std::time::Duration::from_secs(3);

fn hand_over(world: &mut World) {
    let is_online = is_online_match(world.get_resource::<OnlineSession>());
    NEWEST.set(if is_online {
        None
    } else {
        collect_save_game(world)
    });
}

pub(super) fn forget() {
    NEWEST.set(None);
}

fn write_down() {
    NEWEST.with_borrow(|save| {
        if let Some(save) = save {
            keep(&mut Storage::Player, save);
        }
    });
}

fn listen() {
    let Some(window) = web_sys::window() else {
        return;
    };
    let on_going = Closure::<dyn FnMut()>::new(write_down);
    let on_going = on_going.into_js_value();
    let targets = [
        (
            window.document().map(web_sys::EventTarget::from),
            "visibilitychange",
        ),
        (Some(window.into()), "pagehide"),
    ];
    for (target, event) in targets {
        if let Some(target) = target {
            // Both exist in every browser.
            let _ = target.add_event_listener_with_callback(event, on_going.unchecked_ref());
        }
    }
}

pub(crate) fn install(app: &mut App) {
    app.add_systems(Startup, listen)
        .add_systems(OnExit(AppScreen::InMatch), forget)
        .add_systems(
            Last,
            hand_over.run_if(in_state(AppScreen::InMatch).and_then(on_real_timer(HAND_OVER))),
        );
}
