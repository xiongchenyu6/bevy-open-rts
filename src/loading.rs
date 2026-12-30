//! Waits for models, pictures and sounds. The game shows its main menu when the front of it has
//! arrived. A battle is laid out at once, but stays behind a curtain and does not begin before
//! everything in it can be drawn.

use bevy::{
    asset::LoadState,
    render::{MainWorld, RenderApp, render_resource::PipelineCache},
};

use crate::*;

/// Frames in a row without anything new that end the wait: the first pictures of things ask for
/// further ones.
const QUIET_FRAMES: u32 = 4;

/// What was asked for and is still on its way.
#[derive(Resource, Default)]
pub(crate) struct Arrivals {
    expected: Vec<UntypedHandle>,
    arrived: usize,
    quiet_frames: u32,
}

impl Arrivals {
    pub(crate) fn expect<A: Asset>(&mut self, handle: &Handle<A>) {
        let handle = handle.clone().untyped();
        if !self.expected.contains(&handle) {
            self.expected.push(handle);
        }
        self.quiet_frames = 0;
    }

    /// How much of it is here.
    pub(crate) fn share(&self) -> f32 {
        if self.expected.is_empty() {
            1.0
        } else {
            self.arrived as f32 / self.expected.len() as f32
        }
    }

    /// How many things are here, and how many there will be.
    #[cfg(target_arch = "wasm32")]
    pub(crate) fn count(&self) -> (usize, usize) {
        (self.arrived, self.expected.len())
    }

    fn is_complete(&self) -> bool {
        self.quiet_frames >= QUIET_FRAMES
    }
}

/// The graphics card has all programs it was asked for.
#[derive(Resource, Default)]
struct PipelinesReady(bool);

fn note_pipelines(mut main_world: ResMut<MainWorld>, cache: Res<PipelineCache>) {
    if let Some(mut ready) = main_world.get_resource_mut::<PipelinesReady>() {
        ready.0 = cache.waiting_pipelines().next().is_none();
    }
}

fn count_arrivals(
    server: Res<AssetServer>,
    pipelines: Res<PipelinesReady>,
    mut arrivals: ResMut<Arrivals>,
) {
    let is_here = |handle: &UntypedHandle| match server.get_load_state(handle) {
        // Made by the game itself, or missing: `bevy_asset` has written an error into the log.
        None | Some(LoadState::Failed(_)) => true,
        _ => server.is_loaded_with_dependencies(handle),
    };
    arrivals.arrived = arrivals
        .expected
        .iter()
        .filter(|handle| is_here(handle))
        .count();
    let is_quiet = arrivals.arrived == arrivals.expected.len() && pipelines.0;
    arrivals.quiet_frames = if is_quiet {
        arrivals.quiet_frames + 1
    } else {
        0
    };
}

/// Asks for the models of everybody who can appear in the match.
fn expect_battle(
    server: Res<AssetServer>,
    factions: Res<PlayerFactions>,
    teams: Res<ActiveTeams>,
    mut shelf: ResMut<ModelShelf>,
    mut arrivals: ResMut<Arrivals>,
    mut flow: ResMut<MatchFlow>,
) {
    flow.is_covered = true;
    let playing = teams
        .teams()
        .filter_map(|team| factions.faction(team))
        .collect::<Vec<_>>();
    let playing = SkirmishFaction::ALL
        .into_iter()
        .filter(|faction| playing.contains(faction));
    for faction in playing.map(Some).chain([None]) {
        for model in registry::models_of(faction) {
            arrivals.expect(&shelf.get(model, &server));
        }
    }
}

fn open_curtain(arrivals: Res<Arrivals>, mut flow: ResMut<MatchFlow>) {
    if flow.is_covered && arrivals.is_complete() {
        flow.is_covered = false;
    }
}

fn enter_menu(arrivals: Res<Arrivals>, mut next: ResMut<NextState<AppScreen>>) {
    if arrivals.is_complete() {
        next.set(AppScreen::MainMenu);
    }
}

pub(crate) struct LoadingPlugin;

impl Plugin for LoadingPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<Arrivals>()
            .init_resource::<PipelinesReady>()
            .add_systems(OnEnter(AppScreen::InMatch), expect_battle.after(setup))
            .add_systems(
                Update,
                (
                    count_arrivals,
                    enter_menu.run_if(in_state(AppScreen::AssetLoading)),
                    open_curtain.run_if(in_state(AppScreen::InMatch)),
                )
                    .chain()
                    .before(SimulationPhase::UiAndManagement),
            );
        match app.get_sub_app_mut(RenderApp) {
            Some(render_app) => {
                render_app.add_systems(ExtractSchedule, note_pipelines);
            }
            // Where nothing is drawn, nothing has to be there for it.
            None => {
                app.insert_resource(PipelinesReady(true));
            }
        }
    }
}
