//! Computer players.
//!
//! A computer player sees what its units and buildings see, pays what everybody pays and speaks to
//! the game in the same commands as a person. A few times in a few seconds it looks at its side
//! ([`Side`]) and decides about the base ([`base`]) and about fighting ([`army`]). What it has to
//! remember is in its [`Mind`].

use std::collections::HashMap;

use crate::*;

mod army;
mod base;
mod side;
use side::*;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub(crate) enum AiDifficulty {
    Beginner,
    Easy,
    Normal,
    Hard,
}

impl AiDifficulty {
    pub(crate) const ALL: [Self; 4] = [Self::Beginner, Self::Easy, Self::Normal, Self::Hard];

    pub(crate) fn label(self) -> &'static str {
        match self {
            Self::Beginner => t("新手", "Beginner"),
            Self::Easy => t("简单", "Easy"),
            Self::Normal => t("普通", "Normal"),
            Self::Hard => t("困难", "Hard"),
        }
    }

    fn skill(self) -> &'static Skill {
        match self {
            Self::Beginner => &Skill {
                pause: 2.4,
                workers: 3,
                refineries: 1,
                sites: 1,
                peace: 420.0,
                first_wave: 700.0,
                growth: 1.25,
                largest_wave: 4000.0,
                rest: 120.0,
                band: 3,
                training_pause: 26.0,
                guns: 1,
                tech: 0,
                tech_from: 0.0,
                guard: 0.0,
                powers: false,
                goes_out: false,
                measured_waves: 8,
                retreats: false,
            },
            Self::Easy => &Skill {
                pause: 1.7,
                workers: 4,
                refineries: 1,
                sites: 1,
                peace: 300.0,
                first_wave: 1500.0,
                growth: 1.25,
                largest_wave: 6500.0,
                rest: 75.0,
                band: 4,
                training_pause: 20.0,
                guns: 2,
                tech: 1,
                tech_from: 480.0,
                guard: 4.0,
                powers: false,
                goes_out: true,
                measured_waves: 4,
                retreats: false,
            },
            Self::Normal => &Skill {
                pause: 1.0,
                workers: 5,
                refineries: 2,
                sites: 2,
                peace: 220.0,
                first_wave: 3000.0,
                growth: 1.3,
                largest_wave: 11_000.0,
                rest: 35.0,
                band: 10,
                training_pause: 6.0,
                guns: 4,
                tech: 2,
                tech_from: 0.0,
                guard: 9.0,
                powers: true,
                goes_out: true,
                measured_waves: 0,
                retreats: true,
            },
            Self::Hard => &Skill {
                pause: 0.6,
                workers: 9,
                refineries: 3,
                sites: 3,
                peace: 240.0,
                first_wave: 6500.0,
                growth: 1.35,
                largest_wave: 20_000.0,
                rest: 15.0,
                band: 14,
                training_pause: 0.0,
                guns: 5,
                tech: 2,
                tech_from: 0.0,
                guard: 9.0,
                powers: true,
                goes_out: true,
                measured_waves: 0,
                retreats: true,
            },
        }
    }
}

/// How well a computer player plays. Nothing in here gives it more than a person has.
struct Skill {
    /// Seconds between two rounds of decisions.
    pause: f32,
    workers: usize,
    refineries: usize,
    /// Buildings it raises at the same time.
    sites: usize,
    /// It does not attack before this many seconds.
    peace: f32,
    /// Prices of the units of an attack, in ore: the first one, how they grow, and the limit.
    first_wave: f32,
    growth: f32,
    largest_wave: f32,
    /// Seconds between the end of an attack and the next one.
    rest: f32,
    /// The fewest units that attack together.
    band: usize,
    /// A building rests this long between two units.
    training_pause: f32,
    /// Defensive buildings.
    guns: usize,
    /// 0: neither radar nor aircraft, 1: both, 2: the laboratory too.
    tech: u8,
    /// None of that before this many seconds.
    tech_from: f32,
    /// What the army is worth before the next building is saved for: ore for every second so far.
    guard: f32,
    powers: bool,
    /// It scouts and takes neutral buildings and crates.
    goes_out: bool,
    /// So many attacks cost no more than planned, and until then it stops training when it has
    /// a little more than that. Later ones take everything it has, so that a match comes to an end.
    measured_waves: u32,
    /// It takes a beaten attack back.
    retreats: bool,
}

/// An army that cannot grow any more goes as it is after this many seconds.
const LONGEST_WAIT: f32 = 200.0;
const SMALLEST_WAVE: f32 = 700.0;

impl Skill {
    /// What the next attack should cost.
    fn next_wave(&self, mind: &Mind) -> f32 {
        let grown = self.first_wave * self.growth.powi(mind.waves as i32);
        grown.min(self.largest_wave) * mind.taste.patience
    }

    /// Whether the next attack costs no more than planned.
    fn holds_back(&self, waves: u32) -> bool {
        waves < self.measured_waves
    }

    /// What an army has to be worth to go, when it has been ready to go for some seconds: always
    /// less, in the end whoever is left, so that no match comes to a standstill.
    fn enough(&self, mind: &Mind, waited: f32) -> f32 {
        if waited > LONGEST_WAIT * 2.0 {
            return 1.0;
        }
        (self.next_wave(mind) * (1.0 - waited / LONGEST_WAIT)).max(SMALLEST_WAVE)
    }

    /// How many have to go together after that time.
    fn enough_units(&self, waited: f32) -> usize {
        match waited / LONGEST_WAIT {
            ..1.0 => self.band,
            1.0..2.0 => self.band.div_ceil(2),
            _ => 1,
        }
    }
}

/// A side that cannot win any more surrenders after so many seconds.
const LAST_HOPE_SECONDS: f32 = 8.0;

#[derive(Resource, Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub(crate) struct AiDifficultySettings {
    pub(crate) players: Vec<AiDifficulty>,
}

impl AiDifficultySettings {
    pub(crate) fn difficulty(&self, team: Team) -> AiDifficulty {
        team.economy_index()
            .and_then(|index| self.players.get(index).copied())
            .unwrap_or(AiDifficulty::Normal)
    }

    pub(crate) fn set_difficulty(&mut self, team: Team, difficulty: AiDifficulty) {
        if let Some(index) = team.economy_index() {
            if self.players.len() <= index {
                self.players.resize(index + 1, AiDifficulty::Normal);
            }
            self.players[index] = difficulty;
        }
    }
}

pub(crate) fn skirmish_ai_difficulties_from_controllers(
    controllers: &[SkirmishPlayerController],
) -> AiDifficultySettings {
    let mut settings = AiDifficultySettings::default();
    for (index, controller) in controllers.iter().copied().enumerate() {
        if let Some(difficulty) = controller.ai_difficulty() {
            settings.set_difficulty(Team::Player(index), difficulty);
        }
    }
    settings
}

pub(crate) fn active_ai_teams(
    controlled_team: Option<Team>,
    active_teams: Option<&ActiveTeams>,
) -> impl Iterator<Item = Team> + '_ {
    let team_count = active_teams.map(|active| active.0.len()).unwrap_or(0);
    player_teams(team_count)
        .filter(move |team| Some(*team) != controlled_team)
        .filter(move |team| team_is_active(*team, active_teams))
}

pub(crate) fn team_is_ai_controlled(
    team: Team,
    controlled_team: Option<Team>,
    setup: Option<&MatchSetupSettings>,
) -> bool {
    Some(team) != controlled_team
        && setup.is_some_and(|setup| {
            team.economy_index()
                .and_then(|index| setup.player_controllers.get(index))
                .is_some_and(|controller| matches!(controller, SkirmishPlayerController::Ai(_)))
        })
}

pub(crate) fn ai_controlled_teams<'a>(
    controlled_team: Option<Team>,
    active_teams: Option<&'a ActiveTeams>,
    setup: Option<&'a MatchSetupSettings>,
) -> impl Iterator<Item = Team> + 'a {
    active_ai_teams(controlled_team, active_teams)
        .filter(move |team| team_is_ai_controlled(*team, controlled_team, setup))
}

/// What a computer player is like in this match, so that no two matches go the same way.
#[derive(Clone, Copy, Debug)]
struct Taste {
    /// It attacks early with less, or late with more.
    patience: f32,
    seed: u32,
}

impl Default for Taste {
    fn default() -> Self {
        Self {
            patience: 1.0,
            seed: 0,
        }
    }
}

impl Taste {
    fn new(luck: u32, player: usize) -> Self {
        let seed = luck.wrapping_mul(97).wrapping_add(player as u32);
        Self {
            patience: 0.8 + 0.45 * roll(seed),
            seed,
        }
    }

    /// How much more or less than usual it makes of a kind of unit.
    fn liking(&self, id: &str) -> f32 {
        let start = self.seed ^ 0x5bd1_e995;
        let seed = id
            .bytes()
            .fold(start, |sum, byte| sum.wrapping_mul(31) ^ byte as u32);
        0.6 + 0.8 * roll(seed)
    }
}

/// A number between 0 and 1 for every seed.
fn roll(seed: u32) -> f32 {
    let mut n = seed.wrapping_add(0x9e37_79b9);
    n = (n ^ (n >> 16)).wrapping_mul(0x85eb_ca6b);
    n = (n ^ (n >> 13)).wrapping_mul(0xc2b2_ae35);
    ((n ^ (n >> 16)) >> 8) as f32 / 16_777_216.0
}

/// What computer players remember, one for each team.
#[derive(Resource, Default)]
pub(crate) struct AiDirector {
    minds: Vec<Mind>,
    /// Decides about their tastes.
    pub(crate) luck: u32,
}

#[derive(Default)]
struct Mind {
    taste: Taste,
    next_round: f32,
    /// Attacks it has sent out so far.
    waves: u32,
    attack: Option<army::Attack>,
    /// When the last attack was over, or when it began to think.
    calm_since: Option<f32>,
    hopeless_since: Option<f32>,
    /// How many places it has searched for the last buildings of an enemy.
    searched: usize,
    /// Buildings of enemies it has seen and not seen fall.
    known: HashMap<Entity, Sighting>,
    scout: Option<Entity>,
    /// The next place for the scout.
    scouting: usize,
    /// When a building may start with its next unit.
    rested: HashMap<Entity, f32>,
}

/// What a saved match keeps of the computer players: their taste, their attacks and what they know.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub(crate) struct AiMemories {
    luck: u32,
    minds: Vec<Memories>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
struct Memories {
    waves: u32,
    attack: Option<army::AttackNote>,
    calm_since: Option<f32>,
    searched: usize,
    scouting: usize,
    known: Vec<StableId>,
}

impl AiMemories {
    pub(crate) fn is_sound(&self) -> bool {
        self.minds.len() <= MAX_SKIRMISH_LOBBY_SLOTS
            && self.minds.iter().all(|mind| {
                mind.calm_since.is_none_or(f32::is_finite)
                    && mind.attack.as_ref().is_none_or(army::AttackNote::is_sound)
            })
    }
}

impl AiDirector {
    pub(crate) fn memories(&self, name: impl Fn(Entity) -> Option<StableId>) -> AiMemories {
        let minds = self.minds.iter().map(|mind| {
            let known = mind.known.keys().filter_map(|building| name(*building));
            let mut known = known.collect::<Vec<_>>();
            known.sort_unstable();
            Memories {
                waves: mind.waves,
                attack: mind.attack.as_ref().map(|attack| attack.note(&name)),
                calm_since: mind.calm_since,
                searched: mind.searched,
                scouting: mind.scouting,
                known,
            }
        });
        AiMemories {
            luck: self.luck,
            minds: minds.collect(),
        }
    }

    /// The heads of the computer players in a match that goes on.
    pub(crate) fn recalled(
        memories: &AiMemories,
        world: &World,
        find: impl Fn(StableId) -> Option<Entity>,
    ) -> Self {
        let minds = memories.minds.iter().map(|mind| {
            let known = mind.known.iter().filter_map(|id| {
                let building = find(*id)?;
                Some((building, Sighting::of_building(world.entity(building))?))
            });
            Mind {
                waves: mind.waves,
                attack: mind.attack.as_ref().map(|note| note.attack(&find)),
                calm_since: mind.calm_since,
                searched: mind.searched,
                scouting: mind.scouting,
                known: known.collect(),
                ..default()
            }
        });
        Self {
            luck: memories.luck,
            minds: minds.collect(),
        }
    }

    /// For measuring: how many attacks each team has sent out, and how many units are left of the
    /// last one.
    #[cfg(not(target_arch = "wasm32"))]
    pub(crate) fn attacks(&self) -> impl Iterator<Item = (u32, usize)> {
        self.minds.iter().map(|mind| {
            let attack = mind.attack.as_ref();
            let units = attack.map_or(0, |attack| attack.units.len());
            (mind.waves, units)
        })
    }
}

/// Every match starts with an empty head and another taste.
pub(crate) fn reset_ai_director(time: Res<Time<Real>>, mut director: ResMut<AiDirector>) {
    *director = AiDirector {
        luck: time.elapsed().subsec_micros(),
        ..default()
    };
}

/// Lets every computer player think when it is its turn.
pub(crate) fn ai_director(
    time: Res<Time>,
    mut director: ResMut<AiDirector>,
    mut search: Local<NavSearch>,
    mut told: MessageWriter<TeamCommand>,
    senses: Senses,
) {
    for team in senses
        .teams()
        .into_iter()
        .filter(|team| senses.is_in(*team))
    {
        let index = team.index();
        while director.minds.len() <= index {
            // Not all of them in the same frame.
            let next_round = 0.3 + director.minds.len() as f32 * 0.17;
            director.minds.push(Mind {
                next_round,
                ..default()
            });
        }
        let taste = Taste::new(director.luck, index);
        let mind = &mut director.minds[index];
        mind.taste = taste;
        mind.next_round -= time.delta_secs();
        if mind.next_round > 0.0 {
            continue;
        }
        let skill = senses.difficulty(team).skill();
        mind.next_round = skill.pause;
        let side = senses.look(team, mind);
        if side.buildings.is_empty() && side.units.is_empty() {
            continue;
        }
        if !base::is_hopeless(&side, &senses) {
            mind.hopeless_since = None;
        } else if side.clock - *mind.hopeless_since.get_or_insert(side.clock) > LAST_HOPE_SECONDS {
            let command = PlayerCommand::Surrender;
            told.write(TeamCommand { team, command });
            continue;
        }
        let mut orders = base::decide(&side, mind, skill, &senses);
        orders.extend(army::decide(&side, mind, skill, &senses, &mut search));
        for command in orders {
            told.write(TeamCommand { team, command });
        }
    }
}

#[cfg(test)]
mod tests;
