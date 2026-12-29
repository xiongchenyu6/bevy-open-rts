//! What a player owns: ore, crystal and power, and what brings them in.

use crate::*;

mod crates;
mod harvest;
pub(crate) use crates::*;
pub(crate) use harvest::*;

/// Pace of production while there is not enough power.
pub(crate) const LOW_POWER_PRODUCTION_SPEED_MULTIPLIER: f32 = 0.5;
/// Defences that draw at least this much stop when power is short.
const POWERED_DEFENCE_DRAW: i32 = 30;

/// Pays its owner from time to time.
#[derive(Component, Clone, Copy)]
pub(crate) struct IncomeSource {
    pub(crate) ore: i32,
    pub(crate) crystal: i32,
    pub(crate) interval: f32,
    pub(crate) remaining: f32,
}

#[derive(Resource, Default)]
pub(crate) struct Economies {
    pub(crate) players: Vec<TeamEconomy>,
}

impl Economies {
    pub(crate) fn get(&self, team: Team) -> &TeamEconomy {
        let Some(index) = team.economy_index() else {
            panic!("neutral team has no economy");
        };
        self.players
            .get(index)
            .unwrap_or_else(|| panic!("player slot {} has no economy", index + 1))
    }

    pub(crate) fn get_mut(&mut self, team: Team) -> &mut TeamEconomy {
        let Some(index) = team.economy_index() else {
            panic!("neutral team has no economy");
        };
        if self.players.len() <= index {
            let start = STARTING_RESOURCES[STANDARD_STARTING_RESOURCES];
            self.players
                .resize_with(index + 1, || TeamEconomy::new(start.ore, start.crystal));
        }
        &mut self.players[index]
    }

    pub(crate) fn apply_starting_resources(&mut self, resources: StartingResources) {
        for economy in &mut self.players {
            *economy = TeamEconomy::new(resources.ore, resources.crystal);
        }
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub(crate) struct TeamEconomy {
    pub(crate) ore: i32,
    pub(crate) crystal: i32,
    pub(crate) power_used: i32,
    pub(crate) power_capacity: i32,
}

impl TeamEconomy {
    pub(crate) fn new(ore: i32, crystal: i32) -> Self {
        Self {
            ore,
            crystal,
            power_used: 0,
            power_capacity: 0,
        }
    }

    pub(crate) fn can_afford(&self, cost: registry::Cost) -> bool {
        self.ore >= cost.ore && self.crystal >= cost.crystal
    }

    pub(crate) fn spend(&mut self, cost: registry::Cost) -> bool {
        let can = self.can_afford(cost);
        if can {
            self.ore -= cost.ore;
            self.crystal -= cost.crystal;
        }
        can
    }

    pub(crate) fn refund(&mut self, cost: registry::Cost) {
        self.ore += cost.ore;
        self.crystal += cost.crystal;
    }

    pub(crate) fn low_power(&self) -> bool {
        self.power_used > self.power_capacity
    }
}

/// Counts power and pays income.
pub(crate) fn economy_tick(
    time: Res<Time>,
    mut economies: ResMut<Economies>,
    structures: Query<(&Structure, &Team, Option<&UnderConstruction>)>,
    mut income_sources: Query<(&Team, &mut IncomeSource, Option<&UnderConstruction>)>,
) {
    let mut power = vec![(0, 0); economies.players.len()];
    for (structure, team, under_construction) in &structures {
        let Some(index) = team.economy_index() else {
            continue;
        };
        if power.len() <= index {
            power.resize(index + 1, (0, 0));
        }
        match active_structure_power_delta(structure, under_construction).unwrap_or(0) {
            draw if draw < 0 => power[index].0 -= draw,
            supply => power[index].1 += supply,
        }
    }
    for (team, (used, capacity)) in player_teams(power.len()).zip(power) {
        let economy = economies.get_mut(team);
        economy.power_used = used;
        economy.power_capacity = capacity;
    }
    for (team, mut income, under_construction) in &mut income_sources {
        let can_pay =
            structure_is_constructed(under_construction) && team.economy_index().is_some();
        let (ore, crystal) = advance_income_source(&mut income, time.delta_secs(), can_pay);
        if ore != 0 || crystal != 0 {
            let economy = economies.get_mut(*team);
            economy.ore += ore;
            economy.crystal += crystal;
        }
    }
}

fn advance_income_source(income: &mut IncomeSource, seconds: f32, can_pay: bool) -> (i32, i32) {
    income.remaining -= seconds;
    let mut paid = (0, 0);
    while income.remaining <= 0.0 {
        if can_pay {
            paid.0 += income.ore;
            paid.1 += income.crystal;
        }
        income.remaining += income.interval.max(0.1);
    }
    paid
}

pub(crate) fn active_structure_power_delta(
    structure: &Structure,
    under_construction: Option<&UnderConstruction>,
) -> Option<i32> {
    structure_is_constructed(under_construction)
        .then(|| registry::entity(structure.id).map(|def| def.power_delta))
        .flatten()
}

/// Whether a building of this kind stands still because its owner lacks power.
fn is_starved(
    team: &Team,
    structure: Option<&Structure>,
    economies: &Economies,
    needs_power: impl Fn(&registry::EntityDef) -> bool,
) -> bool {
    team.economy_index().is_some()
        && economies.get(*team).low_power()
        && structure
            .and_then(|structure| registry::entity(structure.id))
            .is_some_and(needs_power)
}

pub(crate) fn powered_repair_offline(
    team: &Team,
    structure: Option<&Structure>,
    economies: &Economies,
) -> bool {
    is_starved(team, structure, economies, |def| {
        def.power_delta < 0 && def.aura_radius > 0.0
    })
}

/// Simple guns need no power, big ones do.
pub(crate) fn powered_combat_offline(
    team: &Team,
    structure: Option<&Structure>,
    economies: &Economies,
) -> bool {
    is_starved(team, structure, economies, |def| {
        def.power_delta <= -POWERED_DEFENCE_DRAW && def.weapon.is_some()
    })
}

/// Tells the player when the power runs low and when it is back.
pub(crate) fn watch_power(
    economies: Res<Economies>,
    visible_player: Res<VisiblePlayer>,
    mut was_low: Local<bool>,
    mut news: MessageWriter<News>,
) {
    let Some(player) = controlled_player_team(Some(&*visible_player)) else {
        return;
    };
    let is_low = economies.get(player).low_power();
    if is_low != *was_low {
        let what = if is_low {
            Happening::PowerLow
        } else {
            Happening::PowerBack
        };
        news.write(News::new(player, what));
    }
    *was_low = is_low;
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn income_is_paid_once_per_interval_and_only_to_an_owner() {
        let mut income = IncomeSource {
            ore: 50,
            crystal: 5,
            interval: 10.0,
            remaining: 10.0,
        };
        assert_eq!(advance_income_source(&mut income, 9.9, true), (0, 0));
        assert_eq!(advance_income_source(&mut income, 0.2, true), (50, 5));
        assert_eq!(advance_income_source(&mut income, 10.0, false), (0, 0));
    }

    #[test]
    fn big_guns_stop_without_power_and_small_ones_do_not() {
        let economies = Economies {
            players: vec![TeamEconomy {
                power_used: 40,
                ..TeamEconomy::new(0, 0)
            }],
        };
        let offline = |id: &'static str| {
            powered_combat_offline(&Team::Player(0), Some(&Structure { id }), &economies)
        };
        let guns = registry::ENTITY_DEFS
            .iter()
            .filter(|def| def.role == registry::EntityRole::Structure && def.weapon.is_some());
        for def in guns {
            assert_eq!(
                offline(def.id),
                def.power_delta <= -POWERED_DEFENCE_DRAW,
                "{}",
                def.id
            );
        }
    }
}
