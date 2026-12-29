//! What the player has selected: by click, by frame, by kind, by group number.

use crate::*;

/// Two clicks on the same thing within this time select everybody of its kind on the screen.
const DOUBLE_CLICK_SECONDS: f32 = 0.35;

pub(crate) const GROUP_KEYS: [KeyCode; 9] = [
    KeyCode::Digit1,
    KeyCode::Digit2,
    KeyCode::Digit3,
    KeyCode::Digit4,
    KeyCode::Digit5,
    KeyCode::Digit6,
    KeyCode::Digit7,
    KeyCode::Digit8,
    KeyCode::Digit9,
];

#[derive(Component)]
pub(crate) struct Selected;

/// Groups the player has put on the number keys.
#[derive(Resource, Default)]
pub(crate) struct UnitGroups {
    pub(crate) slots: [Vec<Entity>; 9],
    last: Option<(usize, f32)>,
}

/// Something that changes the selection from outside the battlefield.
#[derive(Message, Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum SelectionRequest {
    Nothing,
    /// One thing, with the view on it.
    Visit(Entity),
    /// Only those of the selection that are of this kind.
    OnlyKind(&'static str),
    NextIdleWorker,
    /// All fighting units, or only those on the screen.
    Army {
        on_screen: bool,
    },
    /// The next building of this kind.
    Next(&'static str),
    Group(usize),
    SetGroup(usize),
    AddToGroup(usize),
}

pub(crate) type SelectionItem<'a> = (
    Entity,
    &'a Transform,
    &'a Footprint,
    &'a Team,
    &'a VisibilityState,
    Option<&'a Unit>,
    Option<&'a Structure>,
    Has<Selected>,
);

/// The last click on one thing: when, and on what.
#[derive(Default)]
pub(crate) struct LastClick(f32, Option<Entity>);

/// Clicks and frames on the battlefield. A touch that does not select becomes an order.
pub(crate) fn select_by_pointer(
    mut commands: Commands,
    time: Res<Time<Real>>,
    keyboard: Res<ButtonInput<KeyCode>>,
    visible_player: Res<VisiblePlayer>,
    command_mode: Res<CommandMode>,
    mut pointer: BattlePointer,
    mut last_click: Local<LastClick>,
    mut audio_feedback: ResMut<AudioFeedback>,
    things: Query<SelectionItem<'_>>,
) {
    let Some(team) = controlled_player_team(Some(&*visible_player)) else {
        select_only(&mut commands, &things, &[]);
        return;
    };
    if command_mode.has_pending_interaction() {
        return;
    }
    let shown = || {
        things
            .iter()
            .filter(|(_, _, _, _, visibility, ..)| visibility.visible)
    };
    let adds = keyboard.any_pressed([KeyCode::ShiftLeft, KeyCode::ShiftRight]);

    let mut chosen = Vec::new();
    if let Some(frame) = pointer.input.framed.take() {
        let inside = shown()
            .filter(|(_, transform, _, owner, ..)| {
                **owner == team
                    && pointer
                        .on_screen(transform.translation + Vec3::Y * 0.4)
                        .is_some_and(|at| frame.contains(at))
            })
            .collect::<Vec<_>>();
        let has_units = inside
            .iter()
            .any(|(_, _, _, _, _, unit, ..)| unit.is_some());
        chosen.extend(
            inside
                .iter()
                .filter(|(_, _, _, _, _, unit, ..)| unit.is_some() || !has_units)
                .map(|item| item.0),
        );
    } else if let Some(at) = pointer.input.click {
        let hit = pointer.pick(
            at,
            shown().map(|item| (item, item.1.translation, item.2.size())),
        );
        let is_own = hit.is_some_and(|(_, _, _, owner, ..)| *owner == team);
        let commands_units = things.iter().any(|(_, _, _, owner, _, unit, _, selected)| {
            selected && *owner == team && unit.is_some()
        });
        if pointer.input.is_finger && commands_units && !is_own {
            pointer.input.order = pointer.input.click.take();
            return;
        }
        pointer.input.click = None;
        let now = time.elapsed_secs();
        if let Some((entity, _, _, owner, _, unit, structure, selected)) = hit {
            let again = last_click.1 == Some(entity) && now - last_click.0 <= DOUBLE_CLICK_SECONDS;
            let whole_kind =
                again || keyboard.any_pressed([KeyCode::ControlLeft, KeyCode::ControlRight]);
            *last_click = LastClick(now, Some(entity));
            let kind = |unit: Option<&Unit>, structure: Option<&Structure>| {
                unit.map(|unit| unit.id)
                    .or(structure.map(|structure| structure.id))
            };
            let id = kind(unit, structure);
            if whole_kind && is_own && id.is_some() {
                chosen.extend(
                    shown()
                        .filter(|(_, transform, _, other, _, unit, structure, _)| {
                            *other == owner
                                && kind(*unit, *structure) == id
                                && pointer.on_screen(transform.translation).is_some()
                        })
                        .map(|item| item.0),
                );
            } else if adds && selected {
                commands.entity(entity).try_remove::<Selected>();
                return;
            } else {
                chosen.push(entity);
            }
        } else {
            *last_click = LastClick::default();
        }
    } else {
        return;
    }

    if adds {
        for entity in &chosen {
            commands.entity(*entity).try_insert(Selected);
        }
    } else {
        select_only(&mut commands, &things, &chosen);
    }
    greet(&mut audio_feedback, team, &things, &chosen);
}

/// Number keys: select, with Ctrl set, with Shift add to it. Twice shows the group.
pub(crate) fn press_group_keys(
    keyboard: Res<ButtonInput<KeyCode>>,
    mut requests: MessageWriter<SelectionRequest>,
) {
    if keyboard.any_pressed([KeyCode::AltLeft, KeyCode::AltRight]) {
        return;
    }
    for (slot, key) in GROUP_KEYS.iter().enumerate() {
        if !keyboard.just_pressed(*key) {
            continue;
        }
        requests.write(
            if keyboard.any_pressed([KeyCode::ControlLeft, KeyCode::ControlRight]) {
                SelectionRequest::SetGroup(slot)
            } else if keyboard.any_pressed([KeyCode::ShiftLeft, KeyCode::ShiftRight]) {
                SelectionRequest::AddToGroup(slot)
            } else {
                SelectionRequest::Group(slot)
            },
        );
    }
}

#[allow(clippy::too_many_arguments)]
pub(crate) fn serve_selection_requests(
    mut commands: Commands,
    time: Res<Time<Real>>,
    visible_player: Res<VisiblePlayer>,
    bounds: Res<MapBounds>,
    pointer: BattlePointer,
    mut requests: MessageReader<SelectionRequest>,
    mut groups: ResMut<UnitGroups>,
    mut camera: ResMut<RtsCamera>,
    mut audio_feedback: ResMut<AudioFeedback>,
    mut last_worker: Local<Option<Entity>>,
    things: Query<SelectionItem<'_>>,
    idle: Query<(), (With<Unit>, IdleUnitOrderFilter, Without<OrderQueue>)>,
) {
    let Some(team) = controlled_player_team(Some(&*visible_player)) else {
        requests.clear();
        return;
    };
    let own = || things.iter().filter(|(_, _, _, owner, ..)| **owner == team);
    let place_of = |entity: Entity| things.get(entity).ok().map(|item| item.1.translation);
    for request in requests.read() {
        let mut focus = None;
        let chosen = match *request {
            SelectionRequest::Nothing => Vec::new(),
            SelectionRequest::Visit(entity) => {
                focus = place_of(entity);
                vec![entity]
            }
            SelectionRequest::OnlyKind(id) => own()
                .filter(|(_, _, _, _, _, unit, structure, selected)| {
                    *selected
                        && (unit.is_some_and(|unit| unit.id == id)
                            || structure.is_some_and(|structure| structure.id == id))
                })
                .map(|item| item.0)
                .collect(),
            SelectionRequest::NextIdleWorker => {
                let mut workers = own()
                    .filter(|(_, _, _, _, _, unit, ..)| unit.is_some_and(is_worker))
                    .map(|item| item.0)
                    .collect::<Vec<_>>();
                // Without an idle one a busy one has to do.
                if workers.iter().any(|worker| idle.contains(*worker)) {
                    workers.retain(|worker| idle.contains(*worker));
                }
                workers.sort_unstable();
                let next = workers
                    .iter()
                    .find(|worker| last_worker.is_none_or(|last| **worker > last))
                    .or(workers.first())
                    .copied();
                *last_worker = next;
                let Some(worker) = next else {
                    record_sound_audio_feedback(&mut audio_feedback, SoundEffectKind::Error);
                    continue;
                };
                focus = place_of(worker);
                vec![worker]
            }
            SelectionRequest::Army { on_screen } => own()
                .filter(|(_, transform, _, _, _, unit, ..)| {
                    unit.is_some_and(|unit| !is_worker(unit))
                        && (!on_screen || pointer.on_screen(transform.translation).is_some())
                })
                .map(|item| item.0)
                .collect(),
            SelectionRequest::Next(id) => {
                let mut buildings = own()
                    .filter(|(_, _, _, _, _, _, structure, _)| {
                        structure.is_some_and(|structure| structure.id == id)
                    })
                    .map(|item| (item.0, item.7))
                    .collect::<Vec<_>>();
                buildings.sort_unstable();
                let now = buildings.iter().position(|(_, selected)| *selected);
                let next = now.map_or(0, |now| (now + 1) % buildings.len());
                let Some((building, _)) = buildings.get(next).copied() else {
                    record_sound_audio_feedback(&mut audio_feedback, SoundEffectKind::Error);
                    continue;
                };
                focus = place_of(building);
                vec![building]
            }
            SelectionRequest::SetGroup(slot) | SelectionRequest::AddToGroup(slot) => {
                let mut group = own()
                    .filter(|item| item.7)
                    .map(|item| item.0)
                    .collect::<Vec<_>>();
                if matches!(request, SelectionRequest::AddToGroup(_)) {
                    let before = std::mem::take(&mut groups.slots[slot]);
                    group.extend(before.into_iter().filter(|entity| {
                        things
                            .get(*entity)
                            .is_ok_and(|item| *item.3 == team && !item.7)
                    }));
                }
                groups.slots[slot] = group;
                continue;
            }
            SelectionRequest::Group(slot) => {
                let group = groups.slots[slot]
                    .iter()
                    .copied()
                    .filter(|entity| things.get(*entity).is_ok_and(|item| *item.3 == team))
                    .collect::<Vec<_>>();
                groups.slots[slot].clone_from(&group);
                if group.is_empty() {
                    continue;
                }
                let now = time.elapsed_secs();
                if groups
                    .last
                    .is_some_and(|(last, at)| last == slot && now - at <= DOUBLE_CLICK_SECONDS)
                {
                    let places = group.iter().copied().filter_map(place_of);
                    focus = Some(places.sum::<Vec3>() / group.len() as f32);
                }
                groups.last = Some((slot, now));
                group
            }
        };
        select_only(&mut commands, &things, &chosen);
        greet(&mut audio_feedback, team, &things, &chosen);
        if let Some(focus) = focus {
            camera.look_at(focus, *bounds);
        }
    }
}

fn select_only(commands: &mut Commands, things: &Query<SelectionItem<'_>>, chosen: &[Entity]) {
    for (entity, .., selected) in things {
        match (chosen.contains(&entity), selected) {
            (true, false) => _ = commands.entity(entity).try_insert(Selected),
            (false, true) => _ = commands.entity(entity).try_remove::<Selected>(),
            _ => {}
        }
    }
}

/// The voice or the sound of those who have been selected.
fn greet(
    audio_feedback: &mut AudioFeedback,
    team: Team,
    things: &Query<SelectionItem<'_>>,
    chosen: &[Entity],
) {
    let own = chosen
        .iter()
        .filter_map(|entity| things.get(*entity).ok())
        .filter(|item| *item.3 == team)
        .collect::<Vec<_>>();
    let speaks = own.iter().any(|item| item.5.is_some_and(is_voice_unit));
    record_selection_audio_feedback(audio_feedback, !own.is_empty(), speaks);
}

/// The kinds of units in the full selection, while Tab goes through them one by one.
#[derive(Resource, Default)]
pub(crate) struct TabSubgroupState {
    full: Vec<Entity>,
    cursor: Option<usize>,
}

/// Everybody, the first kind, the second kind, ..., everybody.
fn next_kind(cursor: Option<usize>, kinds: usize) -> Option<usize> {
    let next = cursor.map_or(0, |cursor| cursor + 1);
    (next < kinds).then_some(next)
}

pub(crate) fn cycle_selection_subgroup(
    mut commands: Commands,
    keyboard: Res<ButtonInput<KeyCode>>,
    visible_player: Res<VisiblePlayer>,
    mut state: ResMut<TabSubgroupState>,
    selected: Query<(Entity, &Team), (With<Selected>, With<Unit>)>,
    units: Query<(&Team, &Unit)>,
) {
    if !keyboard.just_pressed(KeyCode::Tab) {
        return;
    }
    let Some(team) = controlled_player_team(Some(&*visible_player)) else {
        return;
    };
    let kind_of = |entity: Entity| {
        let (owner, unit) = units.get(entity).ok()?;
        (*owner == team).then_some(unit.id)
    };
    let current = selected
        .iter()
        .filter(|(_, owner)| **owner == team)
        .map(|(entity, _)| entity)
        .collect::<Vec<_>>();
    // A selection that is not part of the remembered one is a new one.
    if current.is_empty() || !current.iter().all(|entity| state.full.contains(entity)) {
        state.full = current;
        state.cursor = None;
    }
    state.full.retain(|entity| kind_of(*entity).is_some());
    let mut kinds = state
        .full
        .iter()
        .copied()
        .filter_map(kind_of)
        .collect::<Vec<_>>();
    kinds.sort_unstable();
    kinds.dedup();
    if kinds.len() < 2 {
        return;
    }
    state.cursor = next_kind(state.cursor, kinds.len());
    let kind = state.cursor.map(|cursor| kinds[cursor]);
    for entity in &state.full {
        if kind.is_none() || kind_of(*entity) == kind {
            commands.entity(*entity).try_insert(Selected);
        } else {
            commands.entity(*entity).try_remove::<Selected>();
        }
    }
}

#[cfg(test)]
mod tests {
    use bevy::ecs::system::RunSystemOnce;

    use super::*;

    #[test]
    fn tab_shows_each_kind_and_then_everybody() {
        assert_eq!(next_kind(None, 2), Some(0));
        assert_eq!(next_kind(Some(0), 2), Some(1));
        assert_eq!(next_kind(Some(1), 2), None);
    }

    fn world_with_units() -> (App, Vec<Entity>) {
        let mut app = App::new();
        app.init_resource::<UnitGroups>()
            .init_resource::<Time<Real>>()
            .init_resource::<MapBounds>()
            .init_resource::<RtsCamera>()
            .init_resource::<AudioFeedback>()
            .init_resource::<PointerInput>()
            .insert_resource(VisiblePlayer::per_player(Team::Player(0)))
            .add_message::<SelectionRequest>();
        let units = ["Worker", "Tank", "Tank"]
            .into_iter()
            .map(|id| {
                app.world_mut()
                    .spawn((
                        Unit::of(registry::entity(id).unwrap()),
                        Team::Player(0),
                        Transform::default(),
                        Footprint::disc(0.5),
                        VisibilityState { visible: true },
                    ))
                    .id()
            })
            .collect();
        (app, units)
    }

    fn ask(app: &mut App, request: SelectionRequest) -> Vec<Entity> {
        app.world_mut().write_message(request);
        app.world_mut()
            .run_system_once(serve_selection_requests)
            .unwrap();
        app.world_mut().clear_trackers();
        let mut selected = app.world_mut().query_filtered::<Entity, With<Selected>>();
        selected.iter(app.world()).collect()
    }

    #[test]
    fn the_army_leaves_workers_at_work() {
        let (mut app, units) = world_with_units();
        let army = ask(&mut app, SelectionRequest::Army { on_screen: false });
        assert_eq!(army, units[1..]);
    }

    #[test]
    fn a_group_comes_back_without_its_dead() {
        let (mut app, units) = world_with_units();
        app.world_mut().resource_mut::<UnitGroups>().slots[2] = units.clone();
        app.world_mut().despawn(units[1]);
        let group = ask(&mut app, SelectionRequest::Group(2));
        assert_eq!(group, [units[0], units[2]]);
    }
}
