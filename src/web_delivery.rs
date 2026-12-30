//! The game in a browser. The page around it downloads: `web/downloads.js` asks before it fetches
//! what a battle needs, and `web/sw.js` keeps it. Until then only the menus read files.

use std::{
    future::poll_fn,
    path::Path,
    sync::{
        Arc, Mutex,
        atomic::{AtomicBool, Ordering},
    },
    task::{Poll, Waker},
    time::Duration,
};

use bevy::asset::io::{
    AssetReader, AssetReaderError, AssetSourceBuilder, AssetSourceId, PathStream, Reader,
    wasm::HttpWasmAssetReader,
};
use js_sys::wasm_bindgen::{JsCast, JsValue};

use crate::*;

/// How the paths of files begin that the menus need. `web/sw.js` and `tools/generate_web_manifest.py`
/// have the same list, but for the names: that font comes only when it is asked for.
const MENU_FILES: [&str; 7] = [
    "names/",
    "fonts/",
    "ui/",
    "shaders/",
    "campaign/",
    "sfx/ui_",
    "music/menu.",
];

/// Holds back the files of the battles until the page has them.
#[derive(Default)]
struct Gate {
    is_open: AtomicBool,
    waiting: Mutex<Vec<Waker>>,
}

impl Gate {
    async fn wait(&self) {
        poll_fn(|context| {
            let mut waiting = self.waiting.lock().unwrap();
            if self.is_open.load(Ordering::Acquire) {
                return Poll::Ready(());
            }
            if !waiting.iter().any(|waker| waker.will_wake(context.waker())) {
                waiting.push(context.waker().clone());
            }
            Poll::Pending
        })
        .await;
    }

    fn open(&self) {
        self.is_open.store(true, Ordering::Release);
        for waker in self.waiting.lock().unwrap().drain(..) {
            waker.wake();
        }
    }
}

struct GatedReader {
    inner: HttpWasmAssetReader,
    gate: Arc<Gate>,
}

impl GatedReader {
    async fn pass(&self, path: &Path) {
        let path = path.to_string_lossy();
        if !MENU_FILES.iter().any(|start| path.starts_with(start)) {
            self.gate.wait().await;
        }
    }
}

impl AssetReader for GatedReader {
    async fn read<'a>(&'a self, path: &'a Path) -> Result<impl Reader + 'a, AssetReaderError> {
        self.pass(path).await;
        self.inner.read(path).await
    }

    async fn read_meta<'a>(&'a self, path: &'a Path) -> Result<impl Reader + 'a, AssetReaderError> {
        self.pass(path).await;
        self.inner.read_meta(path).await
    }

    async fn read_directory<'a>(
        &'a self,
        path: &'a Path,
    ) -> Result<Box<PathStream>, AssetReaderError> {
        self.inner.read_directory(path).await
    }

    async fn is_directory<'a>(&'a self, path: &'a Path) -> Result<bool, AssetReaderError> {
        self.inner.is_directory(path).await
    }
}

/// After a longer wait for the files the player has to begin the battle: nobody looks at a bar for
/// that long.
const LONG_WAIT: Duration = Duration::from_secs(8);

/// How far the page is with the files of the battles.
#[derive(Resource, Default)]
struct Delivery {
    gate: Arc<Gate>,
    stage: Stage,
    asked_at: Duration,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
enum Stage {
    #[default]
    Untouched,
    /// The page asks the player and downloads.
    Asked,
    /// Everything is there. The page keeps it for as long as the battle needs it.
    Held,
}

fn call(name: &str, value: &JsValue) {
    if let Some(window) = web_sys::window()
        && let Ok(function) = js_sys::Reflect::get(window.as_ref(), &name.into())
        && let Some(function) = function.dyn_ref::<js_sys::Function>()
    {
        let _ = function.call1(window.as_ref(), value);
    }
}

/// Shows what is saved for playing without a connection.
pub(crate) fn open_downloads() {
    call("rtsOpenDownloads", &0.into());
}

/// `window.rtsMatchDownload.status`: "downloading", "ready", "cancelled" or "error".
fn download_status() -> Option<String> {
    let window = web_sys::window()?;
    let download = js_sys::Reflect::get(window.as_ref(), &"rtsMatchDownload".into()).ok()?;
    js_sys::Reflect::get(&download, &"status".into())
        .ok()?
        .as_string()
}

/// Before the first battle the page has to fetch its files. Whoever refuses is back in the menu.
fn deliver_battle(
    time: Res<Time<Real>>,
    screen: Res<State<AppScreen>>,
    session: Res<OnlineSession>,
    mut delivery: ResMut<Delivery>,
    mut pause: ResMut<TacticalPause>,
    mut next: ResMut<NextState<AppScreen>>,
) {
    let needs_files = matches!(screen.get(), AppScreen::InMatch | AppScreen::OnlineLobby);
    match delivery.stage {
        Stage::Untouched if needs_files => {
            call("rtsPrepareMatch", &0.into());
            delivery.stage = Stage::Asked;
            delivery.asked_at = time.elapsed();
        }
        Stage::Asked => match download_status().as_deref() {
            Some("ready") => {
                delivery.gate.open();
                delivery.stage = Stage::Held;
                call("rtsAssetsDecoded", &0.into());
                let waited = time.elapsed() - delivery.asked_at;
                let is_own_battle =
                    *screen.get() == AppScreen::InMatch && !is_online_match(Some(&session));
                if waited > LONG_WAIT && is_own_battle {
                    *pause = TacticalPause::BeforeTheStart;
                }
            }
            Some("cancelled") => {
                delivery.stage = Stage::Untouched;
                next.set(AppScreen::MainMenu);
            }
            _ => {}
        },
        Stage::Held if *screen.get() == AppScreen::MainMenu => {
            call("rtsReleaseMatch", &0.into());
            delivery.stage = Stage::Untouched;
        }
        _ => {}
    }
}

/// Puts the page's field for the player's name where the game shows one, or takes it away.
pub(crate) fn lend_name_field(place: Option<&str>) {
    call("rtsNameField", &place.unwrap_or("null").into());
}

/// Something that the page keeps for the game.
fn noted(name: &str) -> Option<JsValue> {
    js_sys::Reflect::get(web_sys::window()?.as_ref(), &name.into()).ok()
}

/// What stands in that field since somebody has typed there.
pub(crate) fn typed_name() -> Option<String> {
    noted("rtsTypedName")?.as_string()
}

/// The room to which the address of the page leads, and whether the player was in it already and
/// only had to load the page anew.
pub(crate) fn room_in_address() -> Option<(String, bool)> {
    let search = web_sys::window()?.location().search().ok()?;
    let search = web_sys::UrlSearchParams::new_with_str(&search).ok()?;
    let is_back = noted("rtsIsBack").is_some_and(|is_back| is_back.is_truthy());
    Some((search.get("room")?, is_back))
}

/// Copies the address of the page, which leads to the room of its player.
pub(crate) fn copy_link() {
    call("rtsCopyLink", &0.into());
}

/// What this tab of the browser keeps under a name until it is closed: `new`, if there is nothing.
pub(crate) fn kept_in_tab(name: &str, new: String) -> String {
    let store = web_sys::window().and_then(|window| window.session_storage().ok()?);
    let Some(store) = store else {
        return new;
    };
    if let Ok(Some(kept)) = store.get_item(name) {
        return kept;
    }
    let _ = store.set_item(name, &new);
    new
}

fn mark_canvas(name: &str, value: &str) {
    let canvas = web_sys::window()
        .and_then(|window| window.document())
        .and_then(|document| document.get_element_by_id("bevy-canvas"));
    if let Some(canvas) = canvas
        && canvas.get_attribute(name).as_deref() != Some(value)
    {
        let _ = canvas.set_attribute(name, value);
    }
}

/// `?service=` in the address of the page names another place where rooms are listed. It is for
/// tests: only a port of this machine counts, so that no link leads players to a strange service.
pub(crate) fn local_service() -> Option<String> {
    let search = web_sys::window()?.location().search().ok()?;
    let service = web_sys::UrlSearchParams::new_with_str(&search)
        .ok()?
        .get("service")?;
    let port = service.strip_prefix("http://127.0.0.1:")?;
    port.parse::<u16>().is_ok().then_some(service)
}

/// The page shows its own progress until the menu is there. Tests read these marks as well.
fn tell_page(
    screen: Res<State<AppScreen>>,
    arrivals: Res<Arrivals>,
    battle: Res<MatchState>,
    pause: Res<TacticalPause>,
    session: Res<OnlineSession>,
    flow: Res<MatchFlow>,
) {
    let (done, total) = arrivals.count();
    mark_canvas("data-assets-done", &done.to_string());
    mark_canvas("data-assets-total", &total.to_string());
    mark_canvas("data-app-screen", &format!("{:?}", screen.get()));
    let clock = battle.clock as u32;
    mark_canvas("data-match", &format!("{:?} {clock}", battle.phase));
    mark_canvas("data-pause", &format!("{:?}", *pause));
    mark_canvas("data-room", session.room_code().unwrap_or_default());
    let (ready, people) = session.lobby.as_ref().map_or((0, 0), Lobby::attendance);
    mark_canvas("data-ready", &format!("{ready}/{people}"));
    let role = if session.is_host { "host" } else { "guest" };
    mark_canvas("data-role", role);
    let is_down = flow.is_behind_curtain();
    mark_canvas("data-curtain", if is_down { "down" } else { "up" });
    let is_ready = *screen.get() != AppScreen::AssetLoading;
    mark_canvas(
        "data-game-assets-ready",
        if is_ready { "true" } else { "false" },
    );
}

/// The language that was chosen on the page.
fn take_language(mut preferences: ResMut<Preferences>) {
    let root = web_sys::window()
        .and_then(|window| window.document())
        .and_then(|document| document.document_element());
    if let Some(language) = root.and_then(|root| root.get_attribute("lang")) {
        preferences.language = if language == "zh-CN" {
            Language::Zh
        } else {
            Language::En
        };
    }
}

fn give_language(preferences: Res<Preferences>, mut given: Local<Option<Language>>) {
    if given.replace(preferences.language) != Some(preferences.language) {
        let code = if preferences.language == Language::Zh {
            "zh-CN"
        } else {
            "en"
        };
        call("rtsSetLanguage", &code.into());
    }
}

/// With browser zoom the pixels that winit measures differ from those of the page. Picture and
/// pointer have to use the same.
fn fit_canvas(mut windows: Query<&mut Window, With<PrimaryWindow>>) {
    let Some(browser) = web_sys::window() else {
        return;
    };
    let canvas = browser
        .document()
        .and_then(|document| document.get_element_by_id("bevy-canvas"));
    let (Some(canvas), Ok(mut window)) = (canvas, windows.single_mut()) else {
        return;
    };
    let place = canvas.get_bounding_client_rect();
    let scale = ((browser.device_pixel_ratio() * 1000.0).round() / 1000.0) as f32;
    if place.width() <= 0.0 || place.height() <= 0.0 || !scale.is_finite() || scale <= 0.0 {
        return;
    }
    let width = (place.width() * scale as f64).round() as u32;
    let height = (place.height() * scale as f64).round() as u32;
    if window.resolution.scale_factor_override() != Some(scale) {
        window.resolution.set_scale_factor_override(Some(scale));
    }
    if (window.physical_width(), window.physical_height()) != (width, height) {
        window.resolution.set_physical_resolution(width, height);
    }
}

/// Has to come before the plugins of Bevy: the files of the game come through the gate.
pub(crate) fn install(app: &mut App) {
    save::on_page::install(app);
    let delivery = Delivery::default();
    let gate = delivery.gate.clone();
    app.register_asset_source(
        AssetSourceId::Default,
        AssetSourceBuilder::new(move || {
            let inner = HttpWasmAssetReader::new("assets");
            Box::new(GatedReader {
                inner,
                gate: gate.clone(),
            })
        }),
    )
    .insert_resource(delivery)
    .add_systems(Startup, take_language.after(restore_preferences))
    .add_systems(PreUpdate, fit_canvas)
    .add_systems(Update, (deliver_battle, tell_page, give_language));
}
