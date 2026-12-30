//! Which missions a player has won.

use crate::*;

const VERSION: u32 = 1;
const STORE: &str = "campaign";

#[derive(Serialize, Deserialize)]
struct Stored {
    version: u32,
    completed: Vec<String>,
}

#[derive(Resource, Default)]
pub(crate) struct CampaignProgress {
    /// Ids of missions.
    completed: Vec<String>,
    /// What is stored cannot be read, and must not be written over.
    is_locked: bool,
    /// What went wrong with keeping it.
    pub(crate) problem: Option<String>,
}

impl CampaignProgress {
    pub(crate) fn completed(&self, index: usize) -> bool {
        mission_by_index(index)
            .is_some_and(|mission| self.completed.iter().any(|id| id == mission.id))
    }

    pub(crate) fn unlocked(&self, index: usize) -> bool {
        index < CAMPAIGN_MISSIONS.len() && (index == 0 || self.completed(index - 1))
    }

    #[cfg(not(target_arch = "wasm32"))]
    pub(crate) fn with_missions_won(count: usize) -> Self {
        let won = CAMPAIGN_MISSIONS.iter().take(count);
        Self {
            completed: won.map(|mission| mission.id.to_string()).collect(),
            ..default()
        }
    }

    fn stored(storage: &mut Storage) -> Self {
        let (completed, problem) = match storage.read(STORE).map(|text| text.as_deref().map(decode))
        {
            Ok(None) => (Vec::new(), Ok(())),
            Ok(Some(Ok(completed))) => (completed, Ok(())),
            Ok(Some(Err(_))) => (Vec::new(), storage.set_aside(STORE)),
            Err(error) => (Vec::new(), Err(error)),
        };
        let is_locked = problem.is_err();
        let problem = problem.err().map(|error| {
            format!(
                "{}: {error}",
                t("无法读取战役进度", "Couldn't read your campaign progress")
            )
        });
        Self {
            completed,
            is_locked,
            problem,
        }
    }

    fn complete(&mut self, mission: &MissionDef, storage: &mut Storage) {
        if !self.completed.iter().any(|id| id == mission.id) {
            self.completed.push(mission.id.to_string());
        }
        if !self.is_locked {
            // Another victory in the same mission tries again if it did not work.
            let written = encode(&self.completed).and_then(|text| storage.write(STORE, &text));
            self.problem = written.err().map(|error| {
                format!(
                    "{}: {error}",
                    t("无法保存战役进度", "Couldn't save your progress")
                )
            });
        }
    }
}

fn encode(completed: &[String]) -> Result<String, String> {
    let stored = Stored {
        version: VERSION,
        completed: completed.to_vec(),
    };
    ron::to_string(&stored).map_err(|error| error.to_string())
}

fn decode(text: &str) -> Result<Vec<String>, String> {
    let stored: Stored = ron::from_str(text).map_err(|error| error.to_string())?;
    if stored.version == VERSION {
        Ok(stored.completed)
    } else {
        Err("another version".to_string())
    }
}

pub(crate) fn restore_campaign_progress(
    mut storage: ResMut<Storage>,
    mut progress: ResMut<CampaignProgress>,
) {
    *progress = CampaignProgress::stored(&mut storage);
}

/// Notes a won mission once.
pub(crate) fn record_campaign_completion(
    state: Res<MatchState>,
    active: Res<ActiveMission>,
    mut storage: ResMut<Storage>,
    mut progress: ResMut<CampaignProgress>,
    mut is_noted: Local<bool>,
) {
    let is_won = state.phase == MatchPhase::HumanVictory;
    if is_won
        && !*is_noted
        && let Some(mission) = active.def()
    {
        progress.complete(mission, &mut storage);
    }
    *is_noted = is_won;
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_victory_opens_the_next_mission() {
        let mut app = App::new();
        app.init_resource::<MatchState>()
            .insert_resource(ActiveMission(Some(0)))
            .init_resource::<Storage>()
            .init_resource::<CampaignProgress>()
            .add_systems(Update, record_campaign_completion);
        app.update();
        assert!(!app.world().resource::<CampaignProgress>().unlocked(1));
        app.world_mut().resource_mut::<MatchState>().phase = MatchPhase::HumanVictory;
        app.update();
        app.update();
        let progress = app.world().resource::<CampaignProgress>();
        assert!(progress.unlocked(1) && !progress.unlocked(2));
        assert_eq!(progress.completed, [CAMPAIGN_MISSIONS[0].id]);
        let mut storage = app.world().resource::<Storage>().clone();
        let next_time = CampaignProgress::stored(&mut storage);
        assert_eq!(next_time.completed, progress.completed);
    }

    #[test]
    fn whoever_played_the_first_public_version_keeps_their_progress() {
        let text = r#"(version:1,training_complete:true,completed:["hold_the_line"])"#;
        assert_eq!(decode(text), Ok(vec!["hold_the_line".to_string()]));
        assert_eq!(CAMPAIGN_MISSIONS[0].id, "hold_the_line");
    }

    #[test]
    fn progress_is_read_as_it_was_written_and_nothing_else_is() {
        let completed = vec![CAMPAIGN_MISSIONS[0].id.to_string()];
        assert_eq!(decode(&encode(&completed).unwrap()), Ok(completed));
        assert!(decode("(version:2,completed:[])").is_err());
        assert!(decode("damaged").is_err());
    }
}
