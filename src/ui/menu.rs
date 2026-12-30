//! The pages around the battles. Every screen of the game but the battle itself has a page. It
//! shows a plain description of its content and is built anew when that changes.

use std::time::Duration;

use super::*;

mod campaign;
mod curtain;
mod name;
mod online;
mod options;
mod pause;
mod results;
mod setup;
mod title;
pub(crate) use options::Setting;

/// What the controls of the pages do.
#[derive(Clone, Debug, PartialEq)]
pub(crate) enum MenuAct {
    Go(AppScreen),
    #[cfg_attr(
        target_arch = "wasm32",
        expect(dead_code, reason = "one closes the page")
    )]
    Quit,
    /// What the browser keeps for playing without a connection.
    #[cfg(target_arch = "wasm32")]
    Downloads,
    /// Goes on with the saved battle.
    Continue,
    /// Looks at a mission.
    Mission(usize),
    StartMission(usize),
    /// Changes the setup of a skirmish or of an online room.
    Setup(LobbyCommand),
    StartSkirmish,
    Online(OnlineRequest),
    /// One sign of the code of a room, or its last one away.
    Code(char),
    Uncode,
    /// Of the room, for the player to pass on.
    CopyLink,
    Set(Setting, f32),
    /// The options show the list of keys, or the settings.
    Keys(bool),
    // In a battle.
    /// Closes the page over the battlefield.
    Resume,
    Save(SaveRequest),
    Options(bool),
    Restart,
    Surrender,
    /// Out of the battle, and out of the room of an online match.
    Leave,
    /// After an online match, with everybody else.
    BackToRoom,
}

impl From<MenuAct> for Act {
    fn from(act: MenuAct) -> Self {
        Act::Menu(act)
    }
}

impl MenuAct {
    /// It gives away the battle that is going on, so the player is asked first.
    fn gives_battle_away(&self) -> bool {
        matches!(
            self,
            Self::Restart | Self::Surrender | Self::Leave | Self::Save(SaveRequest::Load)
        )
    }
}

/// What the pages remember.
#[derive(Resource)]
pub(crate) struct MenuMemory {
    /// The next skirmish.
    pub(crate) lobby: Lobby,
    mission: usize,
    /// The code of a room, as far as it is typed.
    code: String,
    has_copied_link: bool,
    /// The options are open over a battle.
    shows_options: bool,
    /// They show the list of keys.
    shows_keys: bool,
    /// What the player is asked about before it is done, and since when.
    question: Option<(MenuAct, Duration)>,
    /// The battle that the title offers to go on with, or why there is none.
    unfinished: Option<SaveGame>,
    save_problem: Option<String>,
    /// The player has saved a game.
    has_save: bool,
}

impl Default for MenuMemory {
    fn default() -> Self {
        Self {
            lobby: Lobby::skirmish(),
            mission: 0,
            code: String::new(),
            has_copied_link: false,
            shows_options: false,
            shows_keys: false,
            question: None,
            unfinished: None,
            save_problem: None,
            has_save: false,
        }
    }
}

#[cfg(test)]
impl MenuMemory {
    pub(super) fn close_options(&mut self) {
        self.shows_options = false;
    }
}

/// Sizes of the pages for this screen.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Paper {
    is_phone: bool,
    has_keys: bool,
    size: Vec2,
    margin: f32,
    /// Height of a button.
    button: f32,
    text: f32,
    gap: f32,
    /// A page is written anew in another language.
    language: Language,
}

impl Paper {
    fn of(screen: &Screen) -> Self {
        let Screen {
            is_phone,
            has_keys,
            size,
            language,
        } = *screen;
        if is_phone {
            Self {
                is_phone,
                has_keys,
                size,
                margin: 10.0,
                button: 38.0,
                text: 15.0,
                gap: 7.0,
                language,
            }
        } else {
            Self {
                is_phone,
                has_keys,
                size,
                margin: 40.0,
                button: 48.0,
                text: 18.0,
                gap: 12.0,
                language,
            }
        }
    }

    /// The space between the edge of a box and what is in it.
    fn pad(&self) -> Vec2 {
        if self.is_phone {
            vec2(12.0, 8.0)
        } else {
            Vec2::splat(16.0)
        }
    }

    /// The room below the bar at the top of a page.
    fn body(&self) -> Vec2 {
        let bar = self.button + self.gap;
        vec2(
            self.size.x - self.margin * 2.0,
            self.size.y - self.margin * 2.0 - bar,
        )
    }
}

/// The page of a screen.
#[derive(Component)]
struct Page(AppScreen);

/// What a page is built into.
#[derive(Component)]
struct PageBody;

/// The painting behind the pages.
#[derive(Component)]
struct Backdrop;

type BodyItem<'a, M> = (Entity, Option<&'a Shown<M>>);

fn has_page(screen: AppScreen) -> bool {
    !matches!(
        screen,
        AppScreen::AssetLoading | AppScreen::InMatch | AppScreen::RestartingMatch
    )
}

/// Puts up the page of the screen that has begun.
fn turn_page(
    mut commands: Commands,
    screen: Res<State<AppScreen>>,
    server: Res<AssetServer>,
    pages: Query<(Entity, &Page)>,
) {
    let screen = *screen.get();
    if pages.iter().any(|(_, page)| page.0 == screen) {
        return;
    }
    for (page, _) in &pages {
        commands.entity(page).despawn();
    }
    if !has_page(screen) {
        return;
    }
    let whole = Node {
        position_type: PositionType::Absolute,
        width: percent(100),
        height: percent(100),
        overflow: Overflow::clip(),
        ..default()
    };
    commands
        .spawn((Name::new("Page"), Page(screen), whole.clone()))
        .with_children(|page| {
            page.spawn((
                Backdrop,
                Node {
                    position_type: PositionType::Absolute,
                    ..default()
                },
                ImageNode::new(server.load(TITLE_ART)),
            ));
            // The title keeps the painting bright on the right, the other pages lie on a dark one.
            let dark = Color::srgb(0.012, 0.018, 0.026);
            let (left, right) = if screen == AppScreen::MainMenu {
                (0.90, 0.0)
            } else {
                (0.86, 0.72)
            };
            let shade = LinearGradient::to_right(vec![
                ColorStop::new(dark.with_alpha(left), percent(0)),
                ColorStop::new(dark.with_alpha(left * 0.75 + right * 0.25), percent(28)),
                ColorStop::new(dark.with_alpha(right), percent(62)),
            ]);
            page.spawn((whole.clone(), BackgroundGradient::from(shade)));
            page.spawn((PageBody, whole));
        });
}

pub(crate) const TITLE_ART: &str = "ui/title.jpg";
/// Width of the painting for its height.
const ART_SHAPE: f32 = 16.0 / 9.0;

/// The painting fills the screen and moves a little, like a held camera.
fn move_backdrop(
    time: Res<Time<Real>>,
    screen: Res<Screen>,
    mut backdrops: Query<&mut Node, With<Backdrop>>,
) {
    let t = time.elapsed_secs();
    for mut node in &mut backdrops {
        let zoom = 1.06 + 0.02 * (t * 0.11).sin();
        let height = screen.size.y.max(screen.size.x / ART_SHAPE) * zoom;
        let size = vec2(height * ART_SHAPE, height);
        let spare = size - screen.size;
        let drift = vec2(0.5 + 0.35 * (t * 0.07).sin(), 0.5 + 0.35 * (t * 0.09).cos());
        node.width = px(size.x);
        node.height = px(size.y);
        node.left = px(-spare.x * drift.x);
        node.top = px(-spare.y * drift.y);
    }
}

/// The frame of a page: at the top the way back, the name and `extra`, below it the content.
fn frame(
    parent: &mut ChildSpawnerCommands,
    paper: &Paper,
    title: &str,
    back: Option<Act>,
    extra: impl FnOnce(&mut ChildSpawnerCommands),
    content: impl FnOnce(&mut ChildSpawnerCommands),
) {
    let whole = Node {
        width: percent(100),
        height: percent(100),
        padding: UiRect::all(px(paper.margin)),
        ..column(paper.gap)
    };
    parent.spawn(whole).with_children(|page| {
        let bar = Node {
            height: px(paper.button),
            flex_shrink: 0.0,
            ..row(paper.gap)
        };
        page.spawn(bar).with_children(|bar| {
            if let Some(back) = back {
                let hint = Hint::new(t("返回", "Back")).key("Esc");
                Cell::new(back, Face::Sign(Glyph::Back), hint).draw(bar, paper.button, None);
            }
            bar.spawn(words(title, Letters::Title(paper.button * 0.80), ink::TEXT));
            bar.spawn(Node {
                flex_grow: 1.0,
                ..default()
            });
            extra(bar);
        });
        content(page);
    });
}

/// A long button.
pub(super) struct Bar<'a> {
    act: Act,
    glyph: Option<Glyph>,
    text: &'a str,
    /// Smaller words at its end.
    note: Option<(String, Color)>,
    kind: PlateKind,
    is_on: bool,
    is_lit: bool,
    hint: Option<Hint>,
}

impl<'a> Bar<'a> {
    pub(super) fn new(act: impl Into<Act>, glyph: impl Into<Option<Glyph>>, text: &'a str) -> Self {
        Self {
            act: act.into(),
            glyph: glyph.into(),
            text,
            note: None,
            kind: PlateKind::Button,
            is_on: true,
            is_lit: false,
            hint: None,
        }
    }

    /// The most important one of the page.
    pub(super) fn call(mut self) -> Self {
        self.kind = PlateKind::Call;
        self
    }

    fn on(mut self, is_on: bool) -> Self {
        self.is_on = is_on;
        self
    }

    fn lit(mut self, is_lit: bool) -> Self {
        self.is_lit = is_lit;
        self
    }

    fn note(mut self, note: impl Into<String>, colour: Color) -> Self {
        self.note = Some((note.into(), colour));
        self
    }

    fn hint(mut self, hint: Hint) -> Self {
        self.hint = Some(hint);
        self
    }

    pub(super) fn draw(self, parent: &mut ChildSpawnerCommands, width: Val, height: f32) {
        let node = Node {
            width,
            height: px(height),
            flex_shrink: 0.0,
            padding: UiRect::axes(px(height * 0.30), px(0)),
            ..row(height * 0.24)
        };
        let mut control = Control::new(self.act).on(self.is_on);
        control.hint = self.hint;
        // What cannot be pressed has no bright plate, so that its words can be read.
        let (kind, ink) = if self.is_on {
            (self.kind, ink::TEXT)
        } else {
            (PlateKind::Button, ink::MUTED)
        };
        let plate = Plate::new(kind).off(!self.is_on).lit(self.is_lit);
        parent.spawn((node, plate, control)).with_children(|bar| {
            if let Some(glyph) = self.glyph {
                bar.spawn(glyph_of(glyph, (height * 0.52).round(), ink));
            }
            bar.spawn(words(
                self.text,
                Letters::Strong((height * 0.50).round()),
                ink,
            ));
            if let Some((note, colour)) = self.note {
                bar.spawn(Node {
                    flex_grow: 1.0,
                    ..default()
                });
                bar.spawn(words(note, Letters::Plain((height * 0.34).round()), colour));
            }
        });
    }
}

/// One of several values.
struct Value {
    text: String,
    act: MenuAct,
    is_chosen: bool,
    /// What it means, if that is not clear.
    hint: Option<Hint>,
}

/// Several values of which one is chosen.
fn choice(
    parent: &mut ChildSpawnerCommands,
    height: f32,
    values: impl IntoIterator<Item = Value>,
    is_on: bool,
) {
    parent.spawn(row(3.0)).with_children(|line| {
        for value in values {
            let is_chosen = value.is_chosen;
            let node = Node {
                height: px(height),
                padding: UiRect::axes(px(height * 0.36), px(0)),
                align_items: AlignItems::Center,
                ..default()
            };
            let plate = Plate::new(PlateKind::Button)
                .lit(is_chosen)
                .off(!is_on && !is_chosen);
            let ink = if is_chosen { ink::GOLD } else { ink::TEXT };
            let mut control = Control::new(value.act).on(is_on);
            control.hint = value.hint;
            line.spawn((node, plate, control)).with_children(|cell| {
                let letters = Letters::Strong((height * 0.50).round());
                cell.spawn(words(value.text, letters, ink));
            });
        }
    });
}

/// A box with a headline.
fn section(
    parent: &mut ChildSpawnerCommands,
    paper: &Paper,
    title: &str,
    node: Node,
    content: impl FnOnce(&mut ChildSpawnerCommands),
) {
    let pad = paper.pad();
    let node = Node {
        padding: UiRect::axes(px(pad.x), px(pad.y)),
        flex_direction: FlexDirection::Column,
        row_gap: px(pad.y * 0.7),
        ..node
    };
    parent
        .spawn((node, Plate::new(PlateKind::Page)))
        .with_children(|section| {
            if !title.is_empty() {
                section.spawn(words(title, Letters::Title(paper.text * 1.15), ink::GOLD));
            }
            content(section);
        });
}

/// Carries out what the player chooses on the pages.
#[allow(clippy::too_many_arguments)]
fn serve_menu(
    mut commands: Commands,
    time: Res<Time<Real>>,
    battle: Res<MatchState>,
    mut chosen: MessageReader<Chosen>,
    mut memory: ResMut<MenuMemory>,
    session: Res<OnlineSession>,
    mut lifecycle: ResMut<OnlineLifecycle>,
    mut settings: ResMut<MatchSetupSettings>,
    mut mission: ResMut<ActiveMission>,
    mut match_menu: ResMut<MatchMenuState>,
    mut preferences: ResMut<Preferences>,
    mut next: ResMut<NextState<AppScreen>>,
    mut asked: MessageWriter<OnlineRequest>,
    mut saves: MessageWriter<SaveRequest>,
    mut told: MessageWriter<TeamCommand>,
    mut exit: MessageWriter<AppExit>,
) {
    for Chosen { act, is_other, .. } in chosen.read() {
        let Act::Menu(act) = act else {
            continue;
        };
        let question = memory.question.take();
        let is_answer = question.is_some_and(|(asked, _)| asked == *act);
        if act.gives_battle_away() && battle.is_running() && !is_answer {
            memory.question = Some((act.clone(), time.elapsed()));
            continue;
        }
        match act.clone() {
            MenuAct::Go(screen) => next.set(screen),
            MenuAct::Quit => {
                exit.write(AppExit::Success);
            }
            #[cfg(target_arch = "wasm32")]
            MenuAct::Downloads => web_delivery::open_downloads(),
            MenuAct::Continue => {
                if let Some(save) = memory.unfinished.take() {
                    commands.insert_resource(TacticalPause::BeforeTheStart);
                    commands.queue(|world: &mut World| continue_from(world, save));
                }
            }
            MenuAct::Mission(index) => memory.mission = index,
            MenuAct::StartMission(index) => {
                if let Some(def) = mission_by_index(index) {
                    mission.0 = Some(index);
                    *settings = match_settings_for_mission(def);
                    next.set(AppScreen::InMatch);
                }
            }
            MenuAct::Setup(command) => {
                let is_online = session.phase == OnlinePhase::Lobby;
                let lobby = session.lobby.as_ref().filter(|_| is_online);
                let lobby = lobby.unwrap_or(&memory.lobby);
                let command = if *is_other {
                    lobby.reversed(command, is_online)
                } else {
                    command
                };
                if is_online {
                    asked.write(OnlineRequest::Lobby(command));
                } else {
                    memory.lobby.change(command);
                }
            }
            MenuAct::StartSkirmish => {
                if let Some(wanted) = memory.lobby.skirmish_settings() {
                    mission.0 = None;
                    *settings = wanted;
                    next.set(AppScreen::InMatch);
                }
            }
            MenuAct::Online(request) => {
                memory.has_copied_link = false;
                asked.write(request);
            }
            MenuAct::CopyLink => {
                #[cfg(target_arch = "wasm32")]
                web_delivery::copy_link();
                memory.has_copied_link = true;
            }
            MenuAct::Code(sign) if memory.code.len() < online::CODE_LENGTH => {
                memory.code.push(sign)
            }
            MenuAct::Code(_) => {}
            MenuAct::Uncode => {
                memory.code.pop();
            }
            MenuAct::Set(setting, share) => setting.set(&mut preferences, share),
            MenuAct::Keys(shows) => memory.shows_keys = shows,
            MenuAct::Resume => match_menu.visible = false,
            MenuAct::Save(request) => {
                saves.write(request);
                match_menu.visible = false;
            }
            MenuAct::Options(is_open) => memory.shows_options = is_open,
            MenuAct::Restart => next.set(AppScreen::RestartingMatch),
            MenuAct::Surrender => {
                match_menu.visible = false;
                told.write(TeamCommand {
                    team: settings.visible_player.team,
                    command: PlayerCommand::Surrender,
                });
            }
            MenuAct::BackToRoom => lifecycle.back_to_lobby = true,
            MenuAct::Leave if is_online_match(Some(&session)) => lifecycle.leave = true,
            MenuAct::Leave => next.set(if mission.0.is_some() {
                AppScreen::CampaignMenu
            } else {
                AppScreen::MainMenu
            }),
        }
    }
}

/// Escape goes one step back.
fn step_back(
    keyboard: Res<ButtonInput<KeyCode>>,
    typing: Typing,
    screen: Res<State<AppScreen>>,
    session: Res<OnlineSession>,
    in_hand: hud::InHand,
    battle: Res<MatchState>,
    flow: Res<MatchFlow>,
    mut memory: ResMut<MenuMemory>,
    mut match_menu: ResMut<MatchMenuState>,
    mut next: ResMut<NextState<AppScreen>>,
    mut asked: MessageWriter<OnlineRequest>,
    mut chosen: MessageWriter<Chosen>,
) {
    if !keyboard.just_pressed(KeyCode::Escape) || typing.is_on() {
        return;
    }
    match screen.get() {
        AppScreen::InMatch if flow.is_behind_curtain() => {}
        AppScreen::InMatch if memory.question.is_some() => memory.question = None,
        AppScreen::InMatch if memory.shows_options => memory.shows_options = false,
        AppScreen::InMatch if match_menu.visible => match_menu.visible = false,
        AppScreen::InMatch if battle.is_running() && !in_hand.is_empty() => {
            let act = hud::HudAct::GiveUp.into();
            chosen.write(Chosen {
                act,
                is_other: false,
                many: false,
            });
        }
        AppScreen::InMatch => match_menu.visible = true,
        AppScreen::OnlineLobby if session.phase != OnlinePhase::Home => {
            asked.write(OnlineRequest::LeaveRoom);
        }
        AppScreen::MainMenu | AppScreen::AssetLoading | AppScreen::RestartingMatch => {}
        _ => next.set(AppScreen::MainMenu),
    }
}

/// Pages are heard to open and to close.
fn sound_pages(
    screen: Res<State<AppScreen>>,
    match_menu: Res<MatchMenuState>,
    mut was_open: Local<bool>,
    mut cues: MessageWriter<Cue>,
) {
    let is_page = has_page(*screen.get()) && *screen.get() != AppScreen::MainMenu;
    let is_open = is_page || match_menu.visible;
    if std::mem::replace(&mut *was_open, is_open) != is_open {
        cues.write(Cue::Sound(if is_open { Sound::Open } else { Sound::Close }));
    }
}

/// The pages of a new battle are closed.
fn begin_anew(mut memory: ResMut<MenuMemory>) {
    memory.shows_options = false;
}

fn look_for_battle(mut storage: ResMut<Storage>, mut memory: ResMut<MenuMemory>) {
    let found = unfinished_battle(&mut storage);
    memory.save_problem = found.as_ref().err().cloned();
    memory.unfinished = found.unwrap_or_default();
}

/// The menu over a battle opens or closes.
fn prepare_menu(storage: Res<Storage>, mut memory: ResMut<MenuMemory>) {
    memory.has_save = has_save_by_hand(&storage);
    memory.question = None;
}

/// Goes to the door of the room to which the address of the page leads, and in if the player was
/// there already.
#[cfg(target_arch = "wasm32")]
fn follow_link(
    mut memory: ResMut<MenuMemory>,
    mut next: ResMut<NextState<AppScreen>>,
    mut asked: MessageWriter<OnlineRequest>,
) {
    let room = web_delivery::room_in_address().filter(|(code, _)| online::is_code(code));
    if let Some((code, is_back)) = room {
        if is_back {
            asked.write(OnlineRequest::JoinRoom(code.clone()));
        }
        memory.code = code;
        next.set(AppScreen::OnlineLobby);
    }
}

/// What lies over the battle.
#[derive(SystemParam)]
pub(super) struct PageOver<'w> {
    screen: Res<'w, Screen>,
    menu: Res<'w, MatchMenuState>,
    memory: Res<'w, MenuMemory>,
    battle: Res<'w, MatchState>,
}

impl PageOver<'_> {
    /// It takes the whole screen: the options or the table of a battle that is over. On a phone
    /// even the small menu leaves only scraps of what is beneath.
    pub(super) fn is_full(&self) -> bool {
        let is_large =
            self.screen.is_phone || self.memory.shows_options || !self.battle.is_running();
        self.menu.visible && is_large
    }
}

/// When the battle is over its table comes up, and nothing on the battlefield is hidden any more.
pub(super) fn end_battle(
    battle: Res<MatchState>,
    mut was_running: Local<bool>,
    mut match_menu: ResMut<MatchMenuState>,
    mut memory: ResMut<MenuMemory>,
    mut visible: ResMut<VisiblePlayer>,
) {
    let is_running = battle.is_running();
    if std::mem::replace(&mut *was_running, is_running) && !is_running {
        match_menu.visible = true;
        memory.shows_options = false;
        *visible = VisiblePlayer::all_players(visible.team);
    }
}

pub(crate) struct MenuPlugin;

impl Plugin for MenuPlugin {
    fn build(&self, app: &mut App) {
        #[cfg(target_arch = "wasm32")]
        app.add_systems(OnExit(AppScreen::AssetLoading), follow_link);
        app.init_resource::<MenuMemory>()
            .add_plugins(curtain::CurtainPlugin)
            .add_systems(OnEnter(AppScreen::MainMenu), (begin_anew, look_for_battle))
            .add_systems(OnEnter(AppScreen::InMatch), begin_anew)
            .add_systems(OnEnter(AppScreen::CampaignMenu), campaign::go_on)
            .add_systems(
                Update,
                (
                    (
                        step_back,
                        serve_menu,
                        prepare_menu.run_if(resource_changed::<MatchMenuState>),
                    )
                        .chain()
                        .before(SimulationPhase::UiAndManagement),
                    (
                        turn_page,
                        (
                            title::show.run_if(in_state(AppScreen::MainMenu)),
                            title::show_credits.run_if(in_state(AppScreen::CreditsMenu)),
                            campaign::show.run_if(in_state(AppScreen::CampaignMenu)),
                            options::show.run_if(in_state(AppScreen::OptionsMenu)),
                            setup::show.run_if(in_state(AppScreen::SkirmishSetup)),
                            online::show.run_if(in_state(AppScreen::OnlineLobby)),
                            online::type_code.run_if(in_state(AppScreen::OnlineLobby)),
                        ),
                        (name::show, name::take_name).chain(),
                        (end_battle, pause::show, results::show)
                            .chain()
                            .run_if(in_state(AppScreen::InMatch)),
                        move_backdrop,
                        sound_pages,
                    )
                        .chain()
                        .after(SimulationPhase::PostCombat),
                ),
            );
    }
}

#[cfg(test)]
mod tests;
