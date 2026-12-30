//! Battles for tests: the real rules at a fixed pace, without a window. Most tests run only the
//! rules; [`Battle::whole_game`] has the interface and the view around them.

use std::{
    sync::{Condvar, Mutex},
    time::{Duration, Instant},
};

use bevy::{
    render::{RenderPlugin, settings::WgpuSettings, sync_world::SyncWorldPlugin},
    time::TimeUpdateStrategy,
};

use crate::*;

/// Seconds of one frame.
pub(crate) const FRAME: f32 = 1.0 / 30.0;
/// Screens of a desktop and of a phone.
pub(crate) const DESKTOP: UVec2 = UVec2::new(1280, 720);
pub(crate) const PHONE: UVec2 = UVec2::new(844, 390);
/// Whatever takes longer to load hangs.
const PATIENCE: Duration = Duration::from_secs(180);

pub(crate) const US: Team = Team::Player(0);
pub(crate) const THEM: Team = Team::Player(1);

pub(crate) fn at(x: f32, z: f32) -> Vec3 {
    Vec3::new(x, 0.0, z)
}

/// Two players who are enemies, on a map.
pub(crate) fn duel(
    map_id: Id,
    factions: [SkirmishFaction; 2],
    controllers: [SkirmishPlayerController; 2],
) -> MatchSetupSettings {
    let controllers = controllers.to_vec();
    let active_teams = vec![true, true];
    MatchSetupSettings {
        map_id,
        ai_difficulties: skirmish_ai_difficulties_from_controllers(&controllers),
        team_relations: skirmish_team_relations_from_team_ids(&active_teams, &[0, 1]),
        active_teams,
        player_factions: factions.to_vec(),
        player_color_slots: vec![0, 1],
        player_controllers: controllers,
        player_spawn_slots: vec![0, 1],
        ..default()
    }
}

/// All news since the battle began.
#[derive(Resource, Default)]
struct Heard(Vec<News>);

pub(crate) struct Battle {
    pub(crate) app: App,
    /// Seconds of one frame.
    frame: f32,
    /// Only the whole game has one.
    turn: Option<Turn>,
}

/// So many whole games run at the same time. Each of them reads all files of the game.
static TURNS: (Mutex<usize>, Condvar) = (Mutex::new(3), Condvar::new());

/// The right to run one of them. A test has to let go of a whole game before it begins the next.
struct Turn;

impl Turn {
    fn wait() -> Self {
        let left = TURNS.0.lock().unwrap();
        *TURNS.1.wait_while(left, |left| *left == 0).unwrap() -= 1;
        Self
    }
}

impl Drop for Turn {
    fn drop(&mut self) {
        *TURNS.0.lock().unwrap() += 1;
        TURNS.1.notify_one();
    }
}

impl Battle {
    pub(crate) fn start(settings: MatchSetupSettings) -> Self {
        let mut app = build_game_app(GameAppMode::Headless);
        app.insert_resource(TimeUpdateStrategy::ManualDuration(Duration::from_secs_f32(
            FRAME,
        )))
        .insert_resource(settings)
        .init_resource::<Heard>()
        .add_systems(
            Last,
            |mut news: MessageReader<News>, mut heard: ResMut<Heard>| {
                heard.0.extend(news.read().copied());
            },
        );
        app.world_mut()
            .resource_mut::<NextState<AppScreen>>()
            .set(AppScreen::InMatch);
        let mut battle = Self {
            app,
            frame: FRAME,
            turn: None,
        };
        battle.run(0.1);
        battle
    }

    /// The whole game with interface, view and sound, on its main menu. It draws nothing and so
    /// needs no graphics card. `frame` is the time that passes with every picture.
    pub(crate) fn whole_game(frame: f32) -> Self {
        Self::whole_game_with(DESKTOP, Storage::default(), frame)
    }

    /// The same on another screen, or for somebody who has played before.
    pub(crate) fn whole_game_with(screen: UVec2, storage: Storage, frame: f32) -> Self {
        let turn = Turn::wait();
        let no_card = WgpuSettings {
            backends: None,
            ..default()
        };
        let plugins = plugins_without_window(screen.x, screen.y)
            .disable::<bevy::log::LogPlugin>()
            .set(RenderPlugin {
                render_creation: no_card.into(),
                ..default()
            });
        let mut app = App::new();
        // Without a graphics card Bevy leaves out the plugin that the hooks of its components need.
        app.add_plugins((plugins, SyncWorldPlugin)).insert_resource(
            TimeUpdateStrategy::ManualDuration(Duration::from_secs_f32(frame)),
        );
        add_match(&mut app);
        add_presentation(&mut app);
        app.insert_resource(storage);
        app.world_mut().resource_mut::<Preferences>().master_volume = 0.0;
        app.finish();
        app.cleanup();
        let mut game = Self {
            app,
            frame,
            turn: Some(turn),
        };
        game.wait_for("the main menu", shot_is_ready);
        game
    }

    /// The whole game at the start of a skirmish.
    pub(crate) fn whole_skirmish(screen: UVec2, frame: f32) -> Self {
        let mut game = Self::whole_game_with(screen, Storage::default(), frame);
        shot_start_match(&mut game.app, "crossfire").unwrap();
        game.wait_for("the battle", shot_match_runs);
        game
    }

    /// Where a piece of the interface is that can be pressed, by its name or the text on it.
    pub(crate) fn control(&mut self, name: &str) -> Option<Vec2> {
        shot_find_control(&mut self.app, name)
    }

    /// Clicks on it.
    pub(crate) fn click_on(&mut self, name: &str) {
        let place = self.control(name);
        self.click_at(place.unwrap_or_else(|| panic!("there is no {name:?}")));
    }

    pub(crate) fn click_at(&mut self, place: Vec2) {
        shot_move_pointer(&mut self.app, place);
        self.app.update();
        for is_down in [true, false] {
            shot_press_button(&mut self.app, MouseButton::Left, is_down);
            self.app.update();
        }
        // The interface is drawn anew in the next frame and laid out at its end.
        self.app.update();
        self.app.update();
    }

    /// Whether a text stands somewhere on the screen.
    pub(crate) fn says(&mut self, text: &str) -> bool {
        let world = self.app.world_mut();
        let mut texts = world.query::<(&Text, &InheritedVisibility)>();
        let mut texts = texts.iter(world);
        texts.any(|(own, visible)| visible.get() && own.0.contains(text))
    }

    /// Lets the game load until something is the case.
    pub(crate) fn wait_for(&mut self, what: &str, is_there: impl Fn(&App) -> bool) {
        let begin = Instant::now();
        while !is_there(&self.app) {
            assert!(begin.elapsed() < PATIENCE, "{what} does not come");
            self.app.update();
            std::thread::sleep(Duration::from_millis(1));
        }
    }

    /// Flat, empty ground, 96 m wide. Two people lead the teams [`US`] and [`THEM`]. Each has only
    /// a command center, far away in the north-west and in the south-east.
    pub(crate) fn on_open_ground(factions: [SkirmishFaction; 2]) -> Self {
        let people = [SkirmishPlayerController::Human; 2];
        let mut battle = Self::start(duel("crossfire", factions, people));
        let world = battle.app.world_mut();
        let mut things = world.query_filtered::<(Entity, Option<&Structure>), With<StableId>>();
        let others = things
            .iter(world)
            .filter(|(_, kind)| kind.is_none_or(|kind| kind.id != "CommandCenter"))
            .map(|(entity, _)| entity)
            .collect::<Vec<_>>();
        for entity in others {
            world.despawn(entity);
        }
        let mut homes = world.query_filtered::<(&Team, &mut Transform), With<Structure>>();
        for (team, mut place) in homes.iter_mut(world) {
            place.translation = if *team == US {
                at(-42.0, -42.0)
            } else {
                at(42.0, 42.0)
            };
        }
        world.insert_resource(TerrainField::default());
        battle.run(FRAME);
        battle
    }

    pub(crate) fn unit(&mut self, id: Id, team: Team, place: Vec3) -> Entity {
        let spawn = |In((id, team, place)): In<(Id, Team, Vec3)>,
                     mut commands: Commands,
                     mut next_id: ResMut<NextSpawnId>,
                     factions: Res<PlayerFactions>| {
            let faction = factions.faction(team);
            spawn_unit(&mut commands, &mut next_id, id, team, faction, place, 0, US)
        };
        let world = self.app.world_mut();
        world
            .run_system_cached_with(spawn, (id, team, place))
            .unwrap()
    }

    /// Its gate looks to the south.
    pub(crate) fn building(&mut self, id: Id, team: Team, place: Vec3) -> Entity {
        let spawn = |In((id, team, place)): In<(Id, Team, Vec3)>,
                     mut commands: Commands,
                     mut next_id: ResMut<NextSpawnId>,
                     factions: Res<PlayerFactions>| {
            let faction = factions.faction(team);
            let south = std::f32::consts::PI;
            spawn_structure(
                &mut commands,
                &mut next_id,
                id,
                team,
                faction,
                place,
                south,
                US,
            )
        };
        let world = self.app.world_mut();
        world
            .run_system_cached_with(spawn, (id, team, place))
            .unwrap()
    }

    /// Enough power for everything.
    pub(crate) fn power_plants(&mut self) {
        for (team, x) in [(US, -42.0), (THEM, 42.0)] {
            for i in 0..4 {
                self.building(
                    "PowerReactor",
                    team,
                    at(x, (i as f32 * 5.0 - 30.0) * -x.signum()),
                );
            }
        }
        self.run(FRAME);
    }

    pub(crate) fn deposit(&mut self, kind: ResourceKind, place: Vec3) -> Entity {
        let spawn = |In((kind, place)): In<(ResourceKind, Vec3)>,
                     mut commands: Commands,
                     mut next_id: ResMut<NextSpawnId>| {
            spawn_resource_node(&mut commands, &mut next_id, kind, 6000, place)
        };
        self.app
            .world_mut()
            .run_system_cached_with(spawn, (kind, place))
            .unwrap()
    }

    pub(crate) fn run(&mut self, seconds: f32) {
        for _ in 0..(seconds / self.frame).round().max(1.0) as usize {
            self.app.update();
        }
    }

    /// Lets the battle go on until something is the case. Says how many seconds it took.
    pub(crate) fn until(
        &mut self,
        limit: f32,
        mut is_done: impl FnMut(&mut World) -> bool,
    ) -> Option<f32> {
        let frame = self.frame;
        (0..(limit / frame) as usize).find_map(|i| {
            self.app.update();
            is_done(self.app.world_mut()).then_some((i + 1) as f32 * frame)
        })
    }

    pub(crate) fn tell(&mut self, team: Team, command: PlayerCommand) {
        self.app
            .world_mut()
            .write_message(TeamCommand { team, command });
        self.run(FRAME);
    }

    /// Sends an army on an attack-move, like a player who points at the ground.
    pub(crate) fn march(&mut self, army: &[Entity], goal: Vec3) {
        let team = *self.get::<Team>(army[0]).expect("it is alive");
        let members = army.iter().map(|unit| {
            let (place, unit) = (self.get(*unit).unwrap(), self.get(*unit).unwrap());
            FormationMember::from_unit(place, unit)
        });
        let members = members.collect::<Vec<_>>();
        let (grid, bounds) = (self.resource::<NavGrid>(), *self.resource::<MapBounds>());
        let places = formation_places(&members, goal, grid, bounds);
        let orders = army.iter().zip(places);
        let orders = orders.map(|(unit, place)| (*unit, UnitQueuedOrder::AttackMove(place)));
        let (orders, queue) = (orders.collect(), false);
        self.tell(team, PlayerCommand::Orders { orders, queue });
    }

    pub(crate) fn order(&mut self, unit: Entity, order: UnitQueuedOrder) {
        self.order_with(unit, order, false);
    }

    /// Behind the orders that the unit already has.
    pub(crate) fn then(&mut self, unit: Entity, order: UnitQueuedOrder) {
        self.order_with(unit, order, true);
    }

    fn order_with(&mut self, unit: Entity, order: UnitQueuedOrder, queue: bool) {
        let team = *self.get::<Team>(unit).expect("it is alive");
        self.tell(
            team,
            PlayerCommand::Orders {
                orders: vec![(unit, order)],
                queue,
            },
        );
    }

    pub(crate) fn get<C: Component>(&self, thing: Entity) -> Option<&C> {
        self.app.world().get::<C>(thing)
    }

    pub(crate) fn place(&self, thing: Entity) -> Vec3 {
        self.get::<Transform>(thing)
            .expect("it is alive")
            .translation
    }

    /// 0 when it is gone.
    pub(crate) fn health(&self, thing: Entity) -> f32 {
        self.get::<Health>(thing)
            .map_or(0.0, |health| health.current)
    }

    pub(crate) fn is_alive(&self, thing: Entity) -> bool {
        self.health(thing) > 0.0
    }

    /// Units and buildings of a team of one kind.
    pub(crate) fn all(&mut self, team: Team, id: &str) -> Vec<Entity> {
        let world = self.app.world_mut();
        let mut things = world.query::<(Entity, &Team, Option<&Unit>, Option<&Structure>)>();
        things
            .iter(world)
            .filter(|(_, owner, unit, structure)| {
                **owner == team
                    && (unit.is_some_and(|unit| unit.id == id)
                        || structure.is_some_and(|structure| structure.id == id))
            })
            .map(|item| item.0)
            .collect()
    }

    pub(crate) fn economy(&mut self, team: Team) -> Mut<'_, TeamEconomy> {
        self.app
            .world_mut()
            .resource_mut::<Economies>()
            .map_unchanged(|economies| economies.get_mut(team))
    }

    pub(crate) fn resource<R: Resource>(&self) -> &R {
        self.app.world().resource::<R>()
    }

    pub(crate) fn heard(&self, team: Team, what: Happening) -> usize {
        self.news()
            .iter()
            .filter(|news| news.team == team && news.what == what)
            .count()
    }

    pub(crate) fn news(&self) -> &[News] {
        &self.resource::<Heard>().0
    }

    pub(crate) fn press(&mut self, key: KeyCode) {
        if self.turn.is_some() {
            // The whole game gets its keys from the window.
            for is_down in [true, false] {
                shot_press_key(&mut self.app, key, is_down);
                self.app.update();
            }
            return;
        }
        self.app
            .world_mut()
            .resource_mut::<ButtonInput<KeyCode>>()
            .press(key);
        self.run(FRAME);
        let mut keys = self.app.world_mut().resource_mut::<ButtonInput<KeyCode>>();
        keys.release(key);
        keys.clear();
    }
}
