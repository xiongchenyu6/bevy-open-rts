//! Puts the game together: the rules with their order within a frame, and around them what a
//! player sees and hears.

use bevy::{
    asset::AssetMetaCheck,
    input::{
        keyboard::KeyboardInput,
        mouse::{MouseMotion, MouseWheel},
    },
    render::error_handler::{ErrorType, RenderError, RenderErrorHandler, RenderErrorPolicy},
    window::WindowResolution,
};

use crate::*;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum GameAppMode {
    /// In a window or on the canvas of a web page.
    Interactive,
    /// Only the rules.
    Headless,
}

#[derive(States, Default, Clone, Copy, Debug, Eq, Hash, PartialEq)]
pub(crate) enum AppScreen {
    #[default]
    AssetLoading,
    MainMenu,
    SkirmishSetup,
    OnlineLobby,
    CampaignMenu,
    OptionsMenu,
    CreditsMenu,
    InMatch,
    RestartingMatch,
}

/// A frame of a match.
#[derive(SystemSet, Clone, Copy, Debug, Eq, Hash, PartialEq)]
pub(crate) enum SimulationPhase {
    /// What the players want, and what it costs.
    UiAndManagement,
    BuildProcessing,
    /// Orders, movement and fire.
    Combat,
    /// The dead, the victory and what everybody sees.
    PostCombat,
}

pub fn run_game_app() {
    build_game_app(GameAppMode::Interactive).run();
    #[cfg(not(target_arch = "wasm32"))]
    finish_tasks();
}

/// Lets the connections of an online match close before the program ends. A task that outlives
/// the runtime of its network code brings the program down with a panic.
#[cfg(not(target_arch = "wasm32"))]
pub fn finish_tasks() {
    if bevy::tasks::IoTaskPool::try_get().is_none() {
        return;
    }
    for _ in 0..25 {
        bevy::tasks::tick_global_task_pools_on_main_thread();
        std::thread::sleep(std::time::Duration::from_millis(4));
    }
}

pub fn build_game_app(mode: GameAppMode) -> App {
    let mut app = App::new();
    match mode {
        GameAppMode::Headless => add_headless_plugins(&mut app),
        GameAppMode::Interactive => {
            #[cfg(target_arch = "wasm32")]
            web_delivery::install(&mut app);
            app.add_plugins(
                DefaultPlugins
                    .set(WindowPlugin {
                        primary_window: Some(Window {
                            title: "Open RTS".to_string(),
                            resolution: WindowResolution::new(1280, 720),
                            canvas: Some("#bevy-canvas".to_string()),
                            fit_canvas_to_parent: true,
                            prevent_default_event_handling: true,
                            ..default()
                        }),
                        exit_condition: bevy::window::ExitCondition::OnPrimaryClosed,
                        ..default()
                    })
                    .set(asset_plugin())
                    .set(log_plugin()),
            );
        }
    }
    add_match(&mut app);
    if mode == GameAppMode::Interactive {
        app.insert_resource(Storage::Player);
        add_presentation(&mut app);
        app.add_systems(
            Startup,
            (restore_preferences, restore_campaign_progress, restore_name),
        )
        .add_systems(PreUpdate, apply_preferences)
        .add_systems(Update, (keep_preferences, keep_name));
    }
    app
}

pub(crate) fn asset_plugin() -> AssetPlugin {
    AssetPlugin {
        meta_check: AssetMetaCheck::Never,
        ..default()
    }
}

/// ICU and the command queue repeat harmless warnings every frame.
pub(crate) fn log_plugin() -> bevy::log::LogPlugin {
    bevy::log::LogPlugin {
        filter: format!(
            "{},bevy_ecs::world::command_queue=error,icu_provider=error,icu_segmenter=error,\
             parley=error,rodio=off",
            bevy::log::DEFAULT_FILTER
        ),
        ..default()
    }
}

fn add_headless_plugins(app: &mut App) {
    app.add_plugins((
        MinimalPlugins,
        bevy::state::app::StatesPlugin,
        asset_plugin(),
    ))
    .add_message::<MouseMotion>()
    .add_message::<MouseWheel>()
    .add_message::<KeyboardInput>()
    .init_resource::<ButtonInput<KeyCode>>()
    .init_resource::<ButtonInput<MouseButton>>()
    .init_resource::<Touches>();
}

/// Everything that is seen and heard.
pub(crate) fn add_presentation(app: &mut App) {
    app.insert_resource(ClearColor(Color::BLACK))
        .insert_resource(RenderErrorHandler(handle_render_error))
        .add_plugins((ViewPlugin, SoundPlugin, ui::UiPlugin));
}

fn handle_render_error(
    error: &RenderError,
    _main_world: &mut World,
    _render_world: &mut World,
) -> RenderErrorPolicy {
    match error.ty {
        ErrorType::Validation => RenderErrorPolicy::Ignore,
        ErrorType::DeviceLost | ErrorType::OutOfMemory | ErrorType::Internal => {
            RenderErrorPolicy::StopRendering
        }
    }
}

/// The rules of a match, and how to steer it.
pub(crate) fn add_match(app: &mut App) {
    app.init_state::<AppScreen>();
    add_resources(app);
    app.add_systems(
        OnEnter(AppScreen::InMatch),
        (
            apply_match_setup_settings,
            begin_match_from_setup,
            reset_mission_triggers,
            reset_ai_director,
            reset_weather,
            setup,
            apply_loaded_save,
            reset_replay_timeline,
        )
            .chain(),
    )
    .add_systems(OnEnter(AppScreen::RestartingMatch), advance_match_restart)
    .add_systems(
        OnExit(AppScreen::InMatch),
        (
            keep_left_battle,
            stop_match_flow_on_exit,
            reset_match_speed_on_exit,
            cleanup_match_scoped_entities,
        )
            .chain(),
    )
    .add_systems(
        Last,
        keep_left_battle.run_if(in_state(AppScreen::InMatch).and_then(on_message::<AppExit>)),
    );
    add_phases(app);
    add_online_scene(app);
}

fn add_resources(app: &mut App) {
    // How the match is set up.
    app.init_resource::<MatchSetupSettings>()
        .init_resource::<SelectedSkirmishMap>()
        .init_resource::<MapBounds>()
        .init_resource::<TerrainField>()
        .init_resource::<ActiveTeams>()
        .init_resource::<PlayerFactions>()
        .init_resource::<PlayerColorSlots>()
        .init_resource::<VisiblePlayer>()
        .init_resource::<TeamRelations>()
        .init_resource::<AiDifficultySettings>()
        .init_resource::<ActiveMission>()
        .init_resource::<CampaignProgress>();
    // Its state.
    app.insert_resource(MatchFlow {
        active: false,
        ..default()
    })
    .init_resource::<MatchState>()
    .init_resource::<NextSpawnId>()
    .init_resource::<Economies>()
    .init_resource::<BuildQueue>()
    .init_resource::<SupportCooldowns>()
    .init_resource::<Shots>()
    .init_resource::<KillCredits>()
    .init_resource::<NavGrid>()
    .init_resource::<AiDirector>()
    .init_resource::<MissionTriggerState>()
    .init_resource::<WeatherState>()
    .init_resource::<FogOfWar>()
    .add_message::<TeamCommand>()
    .add_message::<RolledOver>()
    .add_message::<Fired>()
    .add_message::<Struck>()
    .add_message::<Fell>()
    .add_message::<News>();
    // What the player of this machine does.
    app.init_resource::<Storage>()
        .init_resource::<Preferences>()
        .init_resource::<PointerInput>()
        .init_resource::<RtsCamera>()
        .init_resource::<CameraBookmarks>()
        .init_resource::<CommandMode>()
        .init_resource::<UnitGroups>()
        .init_resource::<TabSubgroupState>()
        .init_resource::<MatchMenuState>()
        .init_resource::<MatchSpeed>()
        .init_resource::<TacticalPause>()
        .init_resource::<BattleLog>()
        .add_message::<Cue>()
        .init_resource::<PendingLoadedSave>()
        .init_resource::<ReplayTimeline>()
        .add_message::<SelectionRequest>()
        .add_message::<OrderGiven>()
        .add_message::<SaveRequest>();
}

fn add_phases(app: &mut App) {
    let rules = || match_in_progress.and_then(online_match_is_authoritative);
    app.configure_sets(
        Update,
        (
            SimulationPhase::UiAndManagement.run_if(match_in_progress),
            SimulationPhase::BuildProcessing.run_if(rules()),
            SimulationPhase::Combat.run_if(rules()),
            SimulationPhase::PostCombat.run_if(in_state(AppScreen::InMatch)),
        )
            .chain(),
    )
    .add_systems(First, set_pace.before(bevy::time::TimeSystems))
    .add_systems(PreUpdate, read_pointer.after(bevy::input::InputSystems))
    .add_systems(
        Update,
        (
            press_save_keys.run_if(in_state(AppScreen::InMatch)),
            serve_save_requests,
        )
            .chain()
            .before(SimulationPhase::UiAndManagement),
    )
    .add_systems(
        Update,
        (
            (tactical_pause_hotkey, tick_weather).chain(),
            (
                structure_placement_input,
                fire_support_power,
                select_by_pointer,
                press_group_keys,
                serve_selection_requests,
                cycle_selection_subgroup,
                issue_orders,
            )
                .chain(),
            ai_director.run_if(online_match_is_authoritative),
            carry_out_commands.run_if(online_match_is_authoritative),
            (
                update_match_clock,
                run_mission_triggers,
                economy_tick,
                update_support_cooldowns,
                update_rally_point_targets,
            )
                .chain()
                .run_if(online_match_is_authoritative),
            record_moments,
        )
            .chain()
            .in_set(SimulationPhase::UiAndManagement),
    )
    // One can look around in a battle that is over as well.
    .add_systems(
        Update,
        (focus_latest_news, use_camera_bookmarks, steer_camera)
            .chain()
            .run_if(battlefield_is_open)
            .after(SimulationPhase::UiAndManagement)
            .before(SimulationPhase::BuildProcessing),
    )
    .add_systems(
        Update,
        (process_build_queue, finish_construction)
            .chain()
            .in_set(SimulationPhase::BuildProcessing),
    )
    .add_systems(
        Update,
        (
            (
                settle_new_entities_on_terrain,
                rebuild_nav_grid,
                step_out_of_walls,
                tick_recent_damage,
                expire_support_effects,
                project_shields,
                care_for_friends,
                update_manual_structure_repairs,
                recharge_faction_shields,
                demon_unit_regeneration,
                alliance_structure_field_repair,
                update_veterancy_regeneration,
            )
                .chain(),
            (
                update_capture_orders,
                update_garrison_orders,
                update_follow_orders,
                update_repair_orders,
                update_attack_move_and_patrol_orders,
                update_harvest_orders,
                update_construct_orders,
                progress_queued_orders,
                help_friends,
            )
                .chain(),
            (
                chase_attack_targets,
                step_aside,
                plan_ways,
                keep_together,
                move_units,
                crush_victims,
                collect_supply_crates,
            )
                .chain(),
            (fight, land_shots, advance_powers).chain(),
        )
            .chain()
            .in_set(SimulationPhase::Combat),
    )
    .add_systems(
        Update,
        (
            (
                blow_up_the_beaten.run_if(match_in_progress),
                bury_dead,
                apply_kill_credits,
            )
                .chain()
                .run_if(online_match_is_authoritative),
            (evaluate_match_end, check_mission_victory)
                .chain()
                .run_if(match_in_progress),
            (record_campaign_completion, forget_decided_battle),
            watch_power.run_if(match_in_progress),
            (tell_news, tell_fates.run_if(match_in_progress)),
            age_battle_log,
            update_visibility,
            update_fog_of_war,
        )
            .chain()
            .in_set(SimulationPhase::PostCombat),
    );
}
