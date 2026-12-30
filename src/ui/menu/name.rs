//! The field in which the player types a name. It lies beside the page and not in it: the page is
//! built anew when a room opens somewhere, and that must not take the letters away from somebody
//! who types. In the browser the letters are typed into a field of the page around the game, since
//! only that one opens the keyboard of a phone and writes Chinese.

use super::*;

#[derive(Component)]
pub(super) struct NameBox;

/// Where the name stands.
#[derive(Component)]
pub(super) struct NameLine;

fn letter_size(paper: &Paper) -> f32 {
    (paper.button * 0.50).round()
}

pub(super) fn show(
    mut commands: Commands,
    screen: Res<Screen>,
    session: Res<OnlineSession>,
    pages: Query<(Entity, &Page)>,
    boxes: Query<(Entity, &Shown<Paper>), With<NameBox>>,
) {
    let page = pages
        .iter()
        .find(|(_, page)| page.0 == AppScreen::OnlineLobby && session.phase == OnlinePhase::Home);
    let paper = Paper::of(&screen);
    let mut stands = false;
    for (old, shown) in &boxes {
        if page.is_some() && shown.0 == paper {
            stands = true;
        } else {
            commands.entity(old).despawn();
        }
    }
    let Some((page, _)) = page.filter(|_| !stands) else {
        return;
    };
    let place = Node {
        position_type: PositionType::Absolute,
        top: px(paper.margin),
        right: px(paper.margin),
        height: px(paper.button),
        padding: UiRect::left(px(paper.button * 0.30)),
        ..row(0.0)
    };
    let field = Node {
        width: px(if paper.is_phone { 170.0 } else { 226.0 }),
        height: percent(100),
        ..default()
    };
    let title = t("你的名字", "Your name");
    let hint = Hint::new(title).text(t(
        "其他玩家会在房间里看到它。",
        "The other players see it in the room.",
    ));
    commands.entity(page).with_children(|page| {
        let plate = Plate::new(PlateKind::Cell);
        let control = Control::new(Act::Nothing).hint(hint);
        page.spawn((NameBox, Shown(paper), place, plate, control))
            .with_children(|line| {
                line.spawn(words(title, Letters::Plain(paper.text), ink::MUTED));
                line.spawn((NameLine, field))
                    .with_children(|line| write_line(line, &paper, &session));
            });
    });
}

#[cfg(not(target_arch = "wasm32"))]
use in_game::write_line;
#[cfg(target_arch = "wasm32")]
use on_page::write_line;

#[cfg(not(target_arch = "wasm32"))]
pub(super) use in_game::take_name;
#[cfg(target_arch = "wasm32")]
pub(super) use on_page::take_name;

#[cfg(not(target_arch = "wasm32"))]
mod in_game {
    use bevy::{
        input_focus::InputFocus,
        text::{EditableText, TextCursorStyle, TextEdit},
    };

    use super::*;

    /// Stands there as long as nothing is typed.
    #[derive(Component)]
    pub(in crate::ui::menu) struct CallSign;

    pub(super) fn write_line(
        line: &mut ChildSpawnerCommands,
        paper: &Paper,
        session: &OnlineSession,
    ) {
        let size = letter_size(paper);
        // The letters stand in the middle of the line, and all of it can be clicked.
        let padding = UiRect::axes(
            px(paper.button * 0.30),
            px(((paper.button - size * 1.2) * 0.5).floor()),
        );
        let whole = Node {
            position_type: PositionType::Absolute,
            width: percent(100),
            height: percent(100),
            padding,
            ..default()
        };
        line.spawn((
            CallSign,
            Visibility::Hidden,
            whole.clone(),
            words(session.call_sign(), Letters::Strong(size), ink::TEXT),
        ));
        line.spawn((
            Typed(size),
            EditableText::new(&session.typed_name),
            TextColor(ink::TEXT),
            TextCursorStyle {
                color: ink::GOLD,
                selection_color: ink::GOLD.with_alpha(0.35),
                unfocused_selection_color: Color::NONE,
                selected_text_color: None,
            },
            Node {
                overflow: Overflow::clip(),
                ..whole
            },
        ));
    }

    /// Reads what is typed. Enter, Escape and a press elsewhere end it.
    #[allow(clippy::too_many_arguments)]
    pub(in crate::ui::menu) fn take_name(
        windows: Query<&Window, With<PrimaryWindow>>,
        keyboard: Res<ButtonInput<KeyCode>>,
        buttons: Res<ButtonInput<MouseButton>>,
        input: Res<PointerInput>,
        mut session: ResMut<OnlineSession>,
        mut focus: ResMut<InputFocus>,
        mut lines: Query<(Entity, &mut EditableText, &ComputedNode, &UiGlobalTransform)>,
        mut call_signs: Query<(&mut Visibility, &mut TextColor), With<CallSign>>,
        mut boxes: Query<&mut Plate, With<NameBox>>,
    ) {
        let Ok((line, mut text, node, place)) = lines.single_mut() else {
            return;
        };
        let typed = text.value().to_string();
        if !text.is_composing() && typed != session.typed_name {
            let name = fitted_name(&typed);
            if name != typed {
                text.editor_mut().set_text(&name);
                text.queue_edit(TextEdit::TextEnd(false));
            }
            session.typed_name = name;
        }
        let is_typing = focus.get() == Some(line);
        for (mut call_sign, mut colour) in &mut call_signs {
            call_sign.set_if_neq(if typed.is_empty() && !text.is_composing() {
                Visibility::Inherited
            } else {
                Visibility::Hidden
            });
            // It gives way to what is typed.
            colour.set_if_neq(TextColor(if is_typing { ink::FAINT } else { ink::TEXT }));
        }
        for mut plate in &mut boxes {
            if plate.is_lit != is_typing {
                plate.is_lit = is_typing;
            }
        }
        let scale = windows.single().map_or(1.0, |window| window.scale_factor());
        let is_over = (input.at).is_some_and(|at| node.contains_point(*place, at * scale));
        let is_done =
            keyboard.any_just_pressed([KeyCode::Enter, KeyCode::NumpadEnter, KeyCode::Escape]);
        if is_typing && (is_done || (buttons.just_pressed(MouseButton::Left) && !is_over)) {
            focus.clear();
        }
    }
}

#[cfg(target_arch = "wasm32")]
mod on_page {
    use super::*;

    /// The page writes it.
    pub(super) fn write_line(_: &mut ChildSpawnerCommands, _: &Paper, _: &OnlineSession) {}

    /// Lends the place of the field to the page and reads what is typed there.
    pub(in crate::ui::menu) fn take_name(
        windows: Query<&Window, With<PrimaryWindow>>,
        screen: Res<Screen>,
        mut session: ResMut<OnlineSession>,
        lines: Query<(&ComputedNode, &UiGlobalTransform), With<NameLine>>,
        mut lent: Local<Option<String>>,
    ) {
        let place = lines.single().ok().zip(windows.single().ok());
        let field = place.map(|((node, place), window)| {
            // In the pixels of the page.
            let pixel = window.scale_factor();
            let size = node.size / pixel;
            let corner = place.translation / pixel - size * 0.5;
            let typed = web_delivery::typed_name().map(|typed| fitted_name(&typed));
            if let Some(name) = typed.filter(|name| *name != session.typed_name) {
                session.typed_name = name;
            }
            let letters = letter_size(&Paper::of(&screen)) * size.y / Paper::of(&screen).button;
            serde_json::json!({
                "left": corner.x, "top": corner.y, "width": size.x, "height": size.y,
                "fontSize": letters,
                "name": session.typed_name,
                "callSign": session.call_sign(),
                "label": t("你的名字", "Your name"),
            })
            .to_string()
        });
        if *lent != field {
            web_delivery::lend_name_field(field.as_deref());
            *lent = field;
        }
    }
}
