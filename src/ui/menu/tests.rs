//! Looks at every page as a person would, in every window and in both languages.

use bevy::input::touch::TouchPhase;

use super::*;
use crate::ui::stage::*;

/// Every page there is, with everything that it can show, and the battle with what lies over it.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Scene {
    Title,
    Campaign,
    Skirmish,
    /// Looking for rooms, without an answer, without a room, with some, at the door of one.
    Searching,
    NoService,
    NoRooms,
    RoomList,
    Knocking,
    /// In a room of one's own, alone and with a guest, and in that of somebody else.
    OwnRoom,
    FullRoom,
    OtherRoom,
    Settings,
    Keys,
    Credits,
    Battle,
    BattleMenu,
    /// What is asked before a battle is given away.
    Question,
    /// That of a match with other people, which nobody can stop.
    OnlineMenu,
    OnlineQuestion,
    BattleSettings,
    BattleKeys,
    Results,
    /// After a match with other people, whose room is still there.
    OnlineResults,
    LookingAround,
}

impl Scene {
    const PAGES: [Self; 14] = [
        Self::Title,
        Self::Campaign,
        Self::Skirmish,
        Self::Searching,
        Self::NoService,
        Self::NoRooms,
        Self::RoomList,
        Self::Knocking,
        Self::OwnRoom,
        Self::FullRoom,
        Self::OtherRoom,
        Self::Settings,
        Self::Keys,
        Self::Credits,
    ];
    /// What can lie over a battle.
    const OVER_BATTLE: [Self; 8] = [
        Self::BattleMenu,
        Self::Question,
        Self::OnlineMenu,
        Self::OnlineQuestion,
        Self::BattleSettings,
        Self::BattleKeys,
        Self::Results,
        Self::OnlineResults,
    ];
    /// The battle comes last: it is not left again.
    fn all() -> impl Iterator<Item = Self> {
        let battle = [Self::Battle].into_iter().chain(Self::OVER_BATTLE);
        let battle = battle.chain([Self::LookingAround]);
        Self::PAGES.into_iter().chain(battle)
    }

    fn open(self, stage: &mut Stage) {
        match self {
            Self::Title => stage.go(AppScreen::MainMenu),
            Self::Campaign => stage.go(AppScreen::CampaignMenu),
            Self::Skirmish => stage.go(AppScreen::SkirmishSetup),
            Self::Credits => stage.go(AppScreen::CreditsMenu),
            Self::Settings | Self::Keys => {
                stage.world().resource_mut::<MenuMemory>().shows_keys = self == Self::Keys;
                stage.go(AppScreen::OptionsMenu);
            }
            Self::Searching | Self::NoService | Self::NoRooms | Self::RoomList => {
                stage.go(AppScreen::OnlineLobby);
                let mut session = stage.world().resource_mut::<OnlineSession>();
                session.phase = OnlinePhase::Home;
                session.status.clear();
                session.rooms = match self {
                    Self::Searching => Rooms::Unknown,
                    Self::NoRooms => Rooms::Listed(Vec::new()),
                    Self::RoomList => Rooms::Listed(some_rooms()),
                    _ => Rooms::Unreachable,
                };
                // The next question for rooms would change the page.
                stage.frames(if self == Self::Searching { 1 } else { 3 });
            }
            Self::Knocking => {
                stage.go(AppScreen::OnlineLobby);
                let mut session = stage.world().resource_mut::<OnlineSession>();
                session.phase = OnlinePhase::Connecting;
                session.status = t("正在加入房间…", "Joining the room…").into();
                stage.frames(3);
            }
            Self::OwnRoom | Self::FullRoom | Self::OtherRoom => {
                stage.go(AppScreen::OnlineLobby);
                let mut lobby = Lobby::new("Commander Keen 7".into());
                if self != Self::OwnRoom {
                    lobby.seats[1].occupant = Occupant::Human {
                        player: 2,
                        name: "指挥官指挥官指挥".into(),
                        ready: self == Self::FullRoom,
                    };
                }
                let player = if self == Self::OtherRoom { 2 } else { 1 };
                let mut session = stage.world().resource_mut::<OnlineSession>();
                session.sit_in(lobby, player);
                stage.frames(3);
            }
            Self::OnlineResults => {
                Self::Results.open(stage);
                go_online(stage);
            }
            Self::Battle => stage.begin_battle(),
            Self::OnlineMenu => {
                Self::BattleMenu.open(stage);
                go_online(stage);
            }
            Self::Question => {
                Self::BattleMenu.open(stage);
                ask(stage, MenuAct::Leave);
            }
            Self::OnlineQuestion => {
                Self::OnlineMenu.open(stage);
                ask(stage, MenuAct::Surrender);
            }
            Self::BattleMenu | Self::BattleSettings | Self::BattleKeys => {
                stage.world().resource_mut::<OnlineSession>().phase = OnlinePhase::Home;
                stage.begin_battle();
                stage.world().resource_mut::<MatchMenuState>().visible = true;
                let mut memory = stage.world().resource_mut::<MenuMemory>();
                memory.shows_options = self != Self::BattleMenu;
                memory.shows_keys = self == Self::BattleKeys;
                stage.frames(3);
            }
            Self::Results | Self::LookingAround => {
                stage.world().resource_mut::<OnlineSession>().phase = OnlinePhase::Home;
                stage.begin_battle();
                let mut battle = stage.world().resource_mut::<MatchState>();
                battle.finish_if_not_set(MatchPhase::HumanVictory, "The enemy base is gone.");
                stage.frames(3);
                let mut menu = stage.world().resource_mut::<MatchMenuState>();
                menu.visible = self == Self::Results;
                stage.frames(3);
            }
        }
    }
}

/// Makes the battle one with other people. The player here is the host.
fn go_online(stage: &mut Stage) {
    let mut session = stage.world().resource_mut::<OnlineSession>();
    session.sit_in(Lobby::new("Commander Keen 7".into()), 1);
    session.phase = OnlinePhase::InMatch;
    stage.frames(3);
}

/// Asks what is asked before this is done, and waits until the question takes an answer.
fn ask(stage: &mut Stage, act: MenuAct) {
    stage.world().resource_mut::<MenuMemory>().question = Some((act, Duration::ZERO));
    stage.frames(9);
}

fn some_rooms() -> Vec<OpenRoom> {
    let room = |code: &str, host: &str, is_other_version| OpenRoom {
        code: code.into(),
        host: host.into(),
        people: 1,
        is_other_version,
    };
    vec![
        room("482BC0C8", "Commander Keen 7", false),
        room("5595BC06", "指挥官指挥官指挥", false),
        room("AB12CD34", "Falcon 35", true),
    ]
}

/// Opens every scene in every window and both languages.
fn visit(mut look: impl FnMut(&mut Stage, Scene, &str)) {
    for window in WINDOWS {
        for language in LANGUAGES {
            let mut stage = Stage::new(window, language);
            for scene in Scene::all() {
                scene.open(&mut stage);
                let place = format!("{scene:?} in {window:?}, {language:?}");
                look(&mut stage, scene, &place);
            }
        }
    }
}

#[test]
fn every_page_has_room_for_its_content() {
    for window in WINDOWS.into_iter().chain([[667, 375], [1280, 720]]) {
        for language in LANGUAGES {
            let mut stage = Stage::new(window, language);
            let screen = Rect::from_corners(Vec2::ZERO, stage.size);
            for scene in Scene::all() {
                scene.open(&mut stage);
                let place = format!("{scene:?} in {window:?}, {language:?}");
                for text in stage.seen::<Text>() {
                    assert!(is_in(text.frame, screen), "{place}: {text:?}");
                }
                for PageBox { frame, all, .. } in stage.boxes() {
                    assert!(is_in(frame, screen), "{place}: the box {frame:?}");
                    let out = all.iter().find(|part| !is_in(**part, frame));
                    assert_eq!(out, None, "{place}: it leaves the box {frame:?}");
                }
            }
        }
    }
}

/// With a pixel for rounding.
fn is_in(part: Rect, whole: Rect) -> bool {
    let whole = whole.inflate(1.0);
    whole.contains(part.min) && whole.contains(part.max)
}

/// One box of the page at least is filled, and the others are as high as that one.
#[test]
fn a_page_is_not_higher_than_its_content() {
    visit(|stage, scene, place| {
        let is_filled = [
            Scene::Skirmish,
            Scene::Settings,
            Scene::Keys,
            Scene::Credits,
            Scene::BattleMenu,
            Scene::OnlineMenu,
            Scene::BattleSettings,
            Scene::BattleKeys,
            Scene::Results,
            Scene::OnlineResults,
        ];
        if is_filled.contains(&scene) {
            let waste = stage.boxes().iter().map(PageBox::waste).collect::<Vec<_>>();
            assert!(waste.iter().any(|waste| *waste < 2.5), "{place}: {waste:?}");
            // Map and seats fill their boxes both.
            let is_even = waste.iter().all(|waste| *waste < 32.0);
            assert!(is_even || scene != Scene::Skirmish, "{place}: {waste:?}");
        }
    });
}

/// What a press that goes through a page would change.
fn beneath(stage: &mut Stage) -> String {
    let world = stage.world();
    let mut selected = world.query_filtered::<Entity, With<Selected>>();
    let selected = selected.iter(world).count();
    let view = world.resource::<RtsCamera>().goal;
    let is_paused = world.resource::<TacticalPause>().is_on();
    let speed = world.resource::<MatchSpeed>().preset;
    let mode = world.resource::<CommandMode>();
    let has_plans = mode.attack_move
        || mode.patrol
        || mode.rally_point
        || mode.support_power.is_some()
        || mode.pending_structure_placement.is_some();
    format!("{view:?}, {selected} selected, {is_paused} {speed:?} {has_plans}")
}

#[test]
fn a_page_over_the_battle_takes_every_press_and_touch() {
    for window in WINDOWS {
        let mut stage = Stage::new(window, Language::En);
        Scene::Battle.open(&mut stage);
        let middles = |stage: &mut Stage| {
            let controls = stage.controls().into_iter();
            controls
                .map(|control| control.frame.center())
                .collect::<Vec<_>>()
        };
        // Every button of the battle, all over its map, and the ground.
        let mut below = middles(&mut stage);
        assert!(below.len() > 8, "{below:?}");
        let map = stage.find_map().expect("a battle has a map");
        for x in [0.1, 0.5, 0.9] {
            below.extend([0.1, 0.5, 0.9].map(|y| map.min + map.size() * Vec2::new(x, y)));
        }
        below.push(stage.size * 0.5);
        for scene in Scene::OVER_BATTLE {
            scene.open(&mut stage);
            let own = middles(&mut stage);
            assert!(!own.is_empty(), "{scene:?}");
            let before = beneath(&mut stage);
            for at in below.iter().chain(&own) {
                let place = format!("{scene:?} in {window:?}, pressed at {at}");
                // Let go of somewhere else, so that the page itself does nothing either.
                stage.point(*at);
                stage.mouse(MouseButton::Left, true);
                assert_eq!(beneath(&mut stage), before, "{place}");
                stage.point(Vec2::new(-9.0, -9.0));
                stage.mouse(MouseButton::Left, false);
                stage.finger(*at, TouchPhase::Started);
                stage.finger(*at, TouchPhase::Moved);
                assert_eq!(beneath(&mut stage), before, "{place}");
                stage.finger(*at, TouchPhase::Canceled);
                stage.frames(1);
                assert_eq!(beneath(&mut stage), before, "{place}");
                assert!(stage.pressed().is_empty(), "{place}: {:?}", stage.pressed());
            }
            for key in [
                KeyCode::KeyQ,
                KeyCode::F1,
                KeyCode::F2,
                KeyCode::F10,
                KeyCode::Space,
                KeyCode::Tab,
                KeyCode::ArrowLeft,
            ] {
                stage.key(key);
                assert_eq!(beneath(&mut stage), before, "{scene:?}: {key:?}");
            }
        }
    }
}

#[test]
fn the_way_back_from_a_page_does_not_move_the_view() {
    for window in WINDOWS {
        let mut stage = Stage::new(window, Language::En);
        for (scene, back) in [
            (Scene::BattleSettings, MenuAct::Options(false)),
            (Scene::BattleKeys, MenuAct::Options(false)),
            (Scene::BattleMenu, MenuAct::Resume),
            (Scene::Results, MenuAct::Resume),
        ] {
            scene.open(&mut stage);
            let before = beneath(&mut stage);
            let place = stage.find(back).expect("there is a way back");
            stage.tap(place.center());
            stage.frames(3);
            assert_eq!(beneath(&mut stage), before, "{scene:?} in {window:?}");
        }
    }
}

#[test]
fn a_page_that_takes_the_whole_screen_hides_the_battle_display() {
    for window in [[1280, 800], [844, 390]] {
        let mut stage = Stage::new(window, Language::En);
        let is_phone = window[0] == 844;
        for (scene, is_seen) in [
            (Scene::Battle, true),
            // The small menu covers a phone, and only the middle of a larger screen.
            (Scene::BattleMenu, !is_phone),
            (Scene::BattleSettings, false),
            (Scene::BattleKeys, false),
            (Scene::Results, false),
            (Scene::LookingAround, true),
        ] {
            scene.open(&mut stage);
            let map = stage.find_map();
            assert_eq!(map.is_some(), is_seen, "{scene:?} in {window:?}");
        }
    }
}

#[test]
fn the_table_of_a_battle_that_is_over_comes_back_as_often_as_one_likes() {
    let mut stage = Stage::new([1280, 800], Language::En);
    let is_table = |stage: &mut Stage| stage.find(MenuAct::Leave).is_some();
    Scene::Results.open(&mut stage);
    assert!(is_table(&mut stage));
    stage.press(MenuAct::Resume);
    assert!(!is_table(&mut stage), "one looks at the battlefield");
    stage.key(KeyCode::Escape);
    assert!(is_table(&mut stage), "after Escape");
    stage.key(KeyCode::Escape);
    assert!(!is_table(&mut stage));
    stage.press(hud::HudAct::Menu);
    assert!(is_table(&mut stage), "after the button");
    let saves = [SaveRequest::Save, SaveRequest::Load].map(MenuAct::Save);
    for save in saves {
        assert_eq!(stage.find(save), None, "nothing is left to save");
    }
}

#[test]
fn one_can_look_around_after_the_battle() {
    let mut stage = Stage::new([1280, 800], Language::En);
    Scene::LookingAround.open(&mut stage);
    let view = |stage: &mut Stage| stage.world().resource::<RtsCamera>().goal.focus;
    let before = view(&mut stage);
    stage.hold_key(KeyCode::ArrowRight, true);
    stage.frames(10);
    stage.hold_key(KeyCode::ArrowRight, false);
    let after = view(&mut stage);
    assert!(after.x > before.x + 1.0, "{before} {after}");
    let map = stage.find_map().expect("the map stays");
    stage.click(map.min + map.size() * 0.8);
    assert!(view(&mut stage).distance(after) > 5.0);
}

/// The way between two frames, 0 when they touch.
fn way(a: Rect, b: Rect) -> f32 {
    let gap = (a.min - b.max).max(b.min - a.max).max(Vec2::ZERO);
    gap.length()
}

#[test]
fn every_explanation_stands_right_at_its_control() {
    visit(|stage, scene, place| {
        let is_phone = stage.size.y < 500.0;
        let window = Rect::from_corners(Vec2::ZERO, stage.size);
        for control in stage.controls() {
            let Some(hint) = &control.what.hint else {
                continue;
            };
            // The menu of a battle lies over the display and explains only itself.
            let is_menu = matches!(
                scene,
                Scene::BattleMenu | Scene::Question | Scene::OnlineMenu | Scene::OnlineQuestion
            );
            if is_menu && !matches!(control.what.act, Act::Menu(_)) {
                continue;
            }
            let at = control.frame.center();
            if is_phone {
                stage.finger(at, TouchPhase::Started);
                stage.frames(12);
            } else {
                stage.point(at);
                stage.frames(8);
            }
            let tip = stage.find_tip();
            if is_phone {
                stage.finger(at, TouchPhase::Canceled);
                stage.frames(1);
            }
            let name = format!("{place}: {}", hint.title);
            let tip = tip.unwrap_or_else(|| panic!("{name}: it is not explained"));
            assert!(tip.intersect(control.frame).is_empty(), "{name}: covered");
            assert!(
                window.contains(tip.min) && window.contains(tip.max),
                "{name}"
            );
            // The command card keeps its buttons free, so there it stands beside the card.
            let reach = if scene == Scene::Battle { 260.0 } else { 14.0 };
            let way = way(tip, control.frame);
            assert!(way < reach * stage.size.y / 720.0 + 4.0, "{name}: {way} px");
        }
    });
}

#[test]
fn nobody_without_a_keyboard_is_told_about_keys() {
    let is_key = |text: &str| {
        [
            "Ctrl", "Esc", "F1", "F2", "F10", "Space", "空格", "Shift", "Tab",
        ]
        .into_iter()
        .chain(["ight-click", "右键", "Press Q", "mouse", "鼠标"])
        .chain(["arrow keys", "方向键", "wheel", "滚轮", "pointer", "指针"])
        .find(|key| text.contains(key))
    };
    for language in LANGUAGES {
        for window in [[844, 390], [1180, 820]] {
            let mut stage = Stage::new(window, language);
            // A tablet has as large a screen as a desk: the first touch tells.
            stage.finger(Vec2::splat(3.0), TouchPhase::Started);
            stage.finger(Vec2::splat(3.0), TouchPhase::Ended);
            for scene in Scene::all() {
                scene.open(&mut stage);
                let mut texts = stage
                    .seen::<Text>()
                    .into_iter()
                    .map(|text| text.what.0)
                    .collect::<Vec<_>>();
                for control in stage.controls() {
                    texts.extend(control.what.hint.map(|hint| hint.text));
                }
                for text in texts {
                    let key = is_key(&text);
                    assert_eq!(key, None, "{scene:?} in {window:?}: {text}");
                }
            }
        }
    }
}

#[test]
fn the_campaign_opens_at_the_first_mission_that_is_not_won() {
    let mut stage = Stage::new([1280, 800], Language::En);
    for won in 0..=CAMPAIGN_MISSIONS.len() {
        stage.go(AppScreen::MainMenu);
        let progress = CampaignProgress::with_missions_won(won);
        stage.world().insert_resource(progress);
        stage.go(AppScreen::CampaignMenu);
        let next = if won < CAMPAIGN_MISSIONS.len() {
            won
        } else {
            0
        };
        assert!(stage.find(MenuAct::StartMission(next)).is_some(), "{won}");
    }
}

#[test]
fn the_name_of_the_game_has_the_same_letters_in_both_languages() {
    let faces = LANGUAGES.map(|language| {
        let mut stage = Stage::new([1280, 800], language);
        let world = stage.world();
        let mut texts = world.query::<(&Text, &TextFont)>();
        let title = texts.iter(world).find(|(text, _)| text.0 == "OPEN RTS");
        let font = title.expect("the first page has a title").1;
        let FontSource::Handle(face) = &font.font else {
            panic!("{:?}", font.font);
        };
        (face.path().cloned(), font.font_size)
    });
    assert_eq!(faces[0], faces[1]);
    let page = std::fs::read_to_string("web/styles.css").unwrap();
    let own = faces[0].0.as_ref().unwrap().to_string();
    assert!(page.contains(&format!("font-weight: 600; src: url(./assets/{own})")));
}

/// The tests in real browsers see the game only as a picture, so they know places.
#[test]
fn the_browser_tests_press_where_the_buttons_are() {
    let first_room = some_rooms()[0].code.clone();
    let buttons = [
        (
            "Skirmish",
            Scene::Title,
            MenuAct::Go(AppScreen::SkirmishSetup),
        ),
        ("Online", Scene::Title, MenuAct::Go(AppScreen::OnlineLobby)),
        ("Start", Scene::Skirmish, MenuAct::StartSkirmish),
        (
            "Start",
            Scene::FullRoom,
            MenuAct::Online(OnlineRequest::StartMatch),
        ),
        (
            "Create room",
            Scene::NoRooms,
            MenuAct::Online(OnlineRequest::CreateRoom),
        ),
        (
            "First room",
            Scene::RoomList,
            MenuAct::Online(OnlineRequest::JoinRoom(first_room)),
        ),
        ("Copy link", Scene::OwnRoom, MenuAct::CopyLink),
        (
            "Join",
            Scene::NoRooms,
            MenuAct::Online(OnlineRequest::JoinRoom(String::new())),
        ),
        (
            "Ready",
            Scene::OtherRoom,
            MenuAct::Setup(LobbyCommand::Ready(true)),
        ),
        (
            "Leave",
            Scene::OtherRoom,
            MenuAct::Online(OnlineRequest::LeaveRoom),
        ),
        ("Surrender", Scene::OnlineMenu, MenuAct::Surrender),
        ("Yes", Scene::OnlineQuestion, MenuAct::Surrender),
        (
            "Back to the room",
            Scene::OnlineResults,
            MenuAct::BackToRoom,
        ),
    ];
    let script = std::fs::read_to_string("scripts/browser-smoke/game.mjs").unwrap();
    for (kind, window) in [("desk", [1280, 720]), ("phone", [844, 390])] {
        let (_, rest) = script.split_once(&format!("\n  {kind}: {{")).unwrap();
        let (_, rest) = rest.split_once("places: {").unwrap();
        let (list, _) = rest.split_once('}').unwrap();
        let mut stage = Stage::new(window, Language::En);
        let mut wrong = Vec::new();
        for (name, scene, act) in &buttons {
            let place = list.lines().find_map(|line| {
                let (key, place) = line.trim().split_once(": ")?;
                (key.trim_matches('"') == *name).then_some(place)
            });
            let Some(place) = place else {
                assert_eq!(kind, "phone", "{name} is missing");
                continue;
            };
            let place = place.trim_matches(|sign| " [],".contains(sign));
            let (x, y) = place.split_once(", ").unwrap();
            let at = Vec2::new(x.parse().unwrap(), y.parse().unwrap());
            scene.open(&mut stage);
            let frame = stage.find(act.clone()).expect(name);
            if !frame.inflate(-4.0).contains(at) {
                wrong.push(format!("{kind}, {name}: {:?}", frame.center()));
            }
        }
        assert!(wrong.is_empty(), "they are elsewhere: {}", wrong.join("; "));
    }
}

/// Escape and the letters of a room code belong to the name while it is typed.
#[cfg(not(target_arch = "wasm32"))]
#[test]
fn a_name_is_typed_into_its_field() {
    let mut stage = Stage::new([1280, 800], Language::En);
    Scene::NoRooms.open(&mut stage);
    let field = stage.find_name_field().expect("there is a field for it");
    stage.click(field.center());
    for letter in "Bea".chars() {
        stage.letter(letter);
    }
    let name = stage.world().resource::<OnlineSession>().name();
    assert_eq!(name, "Bea");
    assert_eq!(stage.world().resource::<MenuMemory>().code, "");
    stage.key(KeyCode::Escape);
    let screen = *stage.world().resource::<State<AppScreen>>().get();
    assert_eq!(
        screen,
        AppScreen::OnlineLobby,
        "the first one ends the typing"
    );
    stage.letter('b');
    assert_eq!(stage.world().resource::<MenuMemory>().code, "B");
}
