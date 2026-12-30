//! What happens when a control over the battlefield is pressed.

use super::*;

type OwnItem<'a> = (
    Entity,
    &'a Team,
    Option<&'a Unit>,
    Option<&'a Structure>,
    Option<&'a HoldPosition>,
    Option<&'a UnderConstruction>,
);

/// Everything a control can change.
#[derive(SystemParam)]
pub(super) struct Desk<'w, 's> {
    visible: Res<'w, VisiblePlayer>,
    queue: Res<'w, BuildQueue>,
    bounds: Res<'w, MapBounds>,
    own: Query<'w, 's, OwnItem<'static>, With<Selected>>,
    card: ResMut<'w, Card>,
    mode: ResMut<'w, CommandMode>,
    camera: ResMut<'w, RtsCamera>,
    menu: ResMut<'w, MatchMenuState>,
    pause: ResMut<'w, TacticalPause>,
    speed: ResMut<'w, MatchSpeed>,
    preferences: ResMut<'w, Preferences>,
    told: MessageWriter<'w, TeamCommand>,
    asked: MessageWriter<'w, SelectionRequest>,
}

pub(super) fn carry_out(mut chosen: MessageReader<Chosen>, mut desk: Desk) {
    for Chosen {
        act,
        is_other,
        many,
    } in chosen.read()
    {
        if let Act::Hud(act) = act {
            desk.do_act(*act, *is_other, *many);
        }
    }
}

impl Desk<'_, '_> {
    fn do_act(&mut self, act: HudAct, is_other: bool, many: bool) {
        // Whatever is pressed is an answer to the question whether to sell.
        let was_asked = std::mem::take(&mut self.mode.sell);
        match act {
            HudAct::AttackMove => self.mode.toggle(|mode| &mut mode.attack_move),
            HudAct::Patrol => self.mode.toggle(|mode| &mut mode.patrol),
            HudAct::Rally => self.mode.toggle(|mode| &mut mode.rally_point),
            HudAct::SkipSteps => self.preferences.first_steps = false,
            HudAct::Stop => self.tell_units(UnitAction::Stop),
            HudAct::Hold => self.tell_units(UnitAction::Hold),
            HudAct::Scatter => self.tell_units(UnitAction::Scatter),
            HudAct::Repair => self.tell_buildings(BuildingAction::Repair),
            HudAct::Sell if was_asked => self.tell_buildings(BuildingAction::Sell),
            HudAct::Sell => {
                self.mode.clear();
                self.mode.sell = true;
            }
            HudAct::Turn(page) => {
                self.mode.clear();
                self.card.page = page;
            }
            HudAct::Build(id) => {
                let is_same = self
                    .mode
                    .pending_structure_placement
                    .is_some_and(|plan| plan.id == id);
                self.mode.clear();
                if !is_same && !is_other {
                    self.mode.pending_structure_placement =
                        Some(PendingStructurePlacement::new(id));
                }
            }
            HudAct::Train(id) if is_other => self.cancel_last(id),
            HudAct::Train(id) => self.train(id, if many { card::MANY } else { 1 }),
            HudAct::Cancel(producer, index) => {
                self.tell(PlayerCommand::CancelTraining { producer, index });
            }
            HudAct::Power(power) => {
                let was_in_hand = self.mode.support_power == Some(power);
                self.mode.clear();
                self.mode.support_power = (!was_in_hand && !is_other).then_some(power);
            }
            HudAct::OnlyKind(id) => {
                self.asked.write(SelectionRequest::OnlyKind(id));
            }
            HudAct::Group(slot) => {
                self.asked.write(SelectionRequest::Group(slot));
            }
            HudAct::IdleWorker => {
                self.asked.write(SelectionRequest::NextIdleWorker);
            }
            HudAct::Army => {
                self.asked.write(SelectionRequest::Army {
                    on_screen: is_other || many,
                });
            }
            HudAct::Menu => self.menu.visible = !self.menu.visible,
            HudAct::Pause => self.pause.toggle(),
            HudAct::Speed => {
                *self.pause = TacticalPause::Off;
                self.speed.preset = if is_other {
                    self.speed.preset.slower()
                } else {
                    self.speed.preset.faster()
                };
            }
            HudAct::Look(place) => self.camera.look_at(place, *self.bounds),
            HudAct::TurnPlan => {
                if let Some(plan) = &mut self.mode.pending_structure_placement {
                    plan.turn(if is_other { 1 } else { -1 });
                }
            }
            HudAct::ConfirmPlan => {
                if let Some(plan) = &mut self.mode.pending_structure_placement {
                    plan.confirmed = true;
                }
            }
            HudAct::GiveUp if was_asked => {}
            HudAct::GiveUp if !self.mode.is_empty() => self.mode.clear(),
            HudAct::GiveUp if self.card.page != card::Page::Main => {
                self.card.page = card::Page::Main;
            }
            HudAct::GiveUp => {
                self.asked.write(SelectionRequest::Nothing);
            }
        }
    }

    fn team(&self) -> Option<Team> {
        controlled_player_team(Some(&*self.visible))
    }

    fn tell(&mut self, command: PlayerCommand) {
        if let Some(team) = self.team() {
            self.told.write(TeamCommand { team, command });
        }
    }

    /// The selected things of the player for which `accept` holds.
    fn chosen(&self, accept: impl Fn(&OwnItem) -> bool) -> Vec<Entity> {
        let team = self.team();
        self.own
            .iter()
            .filter(|item| Some(*item.1) == team && accept(item))
            .map(|item| item.0)
            .collect()
    }

    fn tell_units(&mut self, action: UnitAction) {
        self.mode.clear();
        let units = self.chosen(|item| item.2.is_some());
        if !units.is_empty() {
            self.tell(PlayerCommand::Units { units, action });
        }
    }

    fn tell_buildings(&mut self, action: BuildingAction) {
        let buildings = self.chosen(|item| item.3.is_some());
        if !buildings.is_empty() {
            self.tell(PlayerCommand::Buildings { buildings, action });
        }
    }

    /// The finished ones of the selected buildings that make `product`.
    fn makers(&self, product: registry::Id) -> Vec<Entity> {
        self.chosen(|(.., structure, _, site)| {
            structure.is_some_and(|structure| {
                structure_is_constructed(*site)
                    && registry::FACTION_DEFS
                        .iter()
                        .any(|faction| faction.can_produce(structure.id, product))
            })
        })
    }

    fn train(&mut self, product: registry::Id, count: usize) {
        let producers = self.makers(product);
        if !producers.is_empty() {
            self.tell(PlayerCommand::Train {
                producers,
                product,
                count,
            });
        }
    }

    /// Takes back the newest order for this product.
    fn cancel_last(&mut self, product: registry::Id) {
        let last = self
            .makers(product)
            .into_iter()
            .filter_map(|producer| {
                let jobs = self.queue.of(producer).collect::<Vec<_>>();
                let index = jobs.iter().rposition(|job| job.product == product)?;
                Some((producer, index, jobs.len()))
            })
            .max_by_key(|(_, _, length)| *length);
        if let Some((producer, index, _)) = last {
            self.tell(PlayerCommand::CancelTraining { producer, index });
        }
    }
}
