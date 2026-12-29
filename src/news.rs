//! What a player is told: that a tank is ready, that the base burns, that there is no ore left.
//!
//! The simulation writes [`News`] about every team. [`tell_news`] turns what concerns the player
//! on this machine into a line, a place on the map, a sound and a voice.

use crate::*;

/// Something that happened to a team.
#[derive(Message, Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub(crate) struct News {
    pub(crate) team: Team,
    pub(crate) what: Happening,
    place: Option<[f32; 3]>,
}

impl News {
    pub(crate) fn new(team: Team, what: Happening) -> Self {
        Self {
            team,
            what,
            place: None,
        }
    }

    pub(crate) fn at(team: Team, what: Happening, place: Vec3) -> Self {
        Self {
            team,
            what,
            place: Some(place.to_array()),
        }
    }

    pub(crate) fn place(&self) -> Option<Vec3> {
        self.place.map(Vec3::from_array)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub(crate) enum Happening {
    TrainingStarted,
    UnitReady(#[serde(deserialize_with = "known_id")] Id),
    UnitLost,
    SiteStarted,
    SiteGivenUp,
    BuildingReady(#[serde(deserialize_with = "known_id")] Id),
    BuildingLost(#[serde(deserialize_with = "known_id")] Id),
    BuildingSold,
    RepairStarted,
    UnderAttack(Attacked),
    /// The team took a building from another one.
    Captured {
        #[serde(deserialize_with = "known_id")]
        building: Id,
        from: Team,
    },
    CrateFound(SupplyCrateEffect),
    Promoted {
        #[serde(deserialize_with = "known_id")]
        unit: Id,
        rank: u8,
    },
    /// A worker finds no more resources in its reach.
    NothingToMine,
    /// The reactors give less than the base needs.
    PowerLow,
    PowerBack,
    PowerCharging(SupportPowerKind),
    PowerReady(SupportPowerKind),
    PowerUsed(SupportPowerKind),
    /// A command could not be carried out.
    Refused(Refusal),
}

/// Who has been hit.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub(crate) enum Attacked {
    Base,
    Worker,
    Unit,
}

/// How a line is meant.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) enum Tone {
    #[default]
    Plain,
    Good,
    Bad,
    Alarm,
}

#[derive(Clone, Debug, PartialEq)]
pub(crate) struct LogLine {
    pub(crate) text: String,
    pub(crate) tone: Tone,
    pub(crate) place: Option<Vec3>,
    /// How often it was said in a row.
    pub(crate) count: u32,
    /// Seconds until it goes.
    pub(crate) left: f32,
}

pub(crate) const LINE_SECONDS: f32 = 6.5;
const MOST_LINES: usize = 5;
/// "Under attack" is said once in this time.
const ATTACK_SILENCE_SECONDS: f32 = 9.0;

/// The last lines, oldest first.
#[derive(Resource, Default)]
pub(crate) struct BattleLog {
    pub(crate) lines: VecDeque<LogLine>,
    /// Where something happened last.
    pub(crate) latest_place: Option<Vec3>,
    attack_silence: f32,
}

impl BattleLog {
    pub(crate) fn say(&mut self, tone: Tone, text: impl Into<String>, place: Option<Vec3>) {
        let text = text.into();
        self.latest_place = place.or(self.latest_place);
        let mut count = 1;
        // A line that is still there is said again instead of a second one.
        if let Some(i) = self.lines.iter().position(|line| line.text == text) {
            count += self.lines[i].count;
            self.lines.remove(i);
        }
        self.lines.push_back(LogLine {
            text,
            tone,
            place,
            count,
            left: LINE_SECONDS,
        });
        while self.lines.len() > MOST_LINES {
            self.lines.pop_front();
        }
    }
}

/// Lets lines run out, also while the battle is paused.
pub(crate) fn age_battle_log(time: Res<Time<Real>>, mut battle_log: ResMut<BattleLog>) {
    let seconds = time.delta_secs();
    battle_log.attack_silence = (battle_log.attack_silence - seconds).max(0.0);
    for line in &mut battle_log.lines {
        line.left -= seconds;
    }
    battle_log.lines.retain(|line| line.left > 0.0);
}

/// Space shows where something happened last.
pub(crate) fn focus_latest_news(
    keyboard: Res<ButtonInput<KeyCode>>,
    battle_log: Res<BattleLog>,
    bounds: Res<MapBounds>,
    mut camera: ResMut<RtsCamera>,
) {
    if keyboard.just_pressed(KeyCode::Space)
        && let Some(place) = battle_log.latest_place
    {
        camera.look_at(place, *bounds);
    }
}

pub(crate) fn tell_news(
    mut news: MessageReader<News>,
    visible_player: Option<Res<VisiblePlayer>>,
    relations: Res<TeamRelations>,
    factions: Res<PlayerFactions>,
    mut battle_log: ResMut<BattleLog>,
    mut cues: MessageWriter<Cue>,
) {
    let Some(player) = controlled_player_team(visible_player.as_deref()) else {
        news.clear();
        return;
    };
    for news in news.read() {
        let concern = if news.team == player {
            Concern::Own
        } else if relations.are_enemies(player, news.team) {
            Concern::Enemy
        } else {
            Concern::Ally
        };
        if matches!(news.what, Happening::UnderAttack(_)) && concern != Concern::Enemy {
            if battle_log.attack_silence > 0.0 {
                continue;
            }
            battle_log.attack_silence = ATTACK_SILENCE_SECONDS;
        }
        let name = |id: &str| entity_name(id, factions.faction(news.team));
        let Some(told) = tell(news.what, concern, player, &relations, name) else {
            continue;
        };
        if let Some((tone, text)) = told.line {
            battle_log.say(tone, text, news.place());
        } else if concern == Concern::Own {
            battle_log.latest_place = news.place().or(battle_log.latest_place);
        }
        if let Some(sound) = told.sound {
            cues.write(Cue::Sound(sound));
        }
        if let Some(voice) = told.voice {
            cues.write(Cue::Line(voice));
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Concern {
    Own,
    Ally,
    Enemy,
}

/// What a player reads and hears about something that happened to a team.
#[derive(Default)]
struct Told {
    line: Option<(Tone, String)>,
    sound: Option<Sound>,
    voice: Option<Line>,
}

impl Told {
    fn read(tone: Tone, text: impl Into<String>) -> Self {
        Self {
            line: Some((tone, text.into())),
            ..Self::default()
        }
    }

    /// A line about somebody or something.
    fn about(tone: Tone, text: &str, name: &str) -> Self {
        Self::read(tone, format!("{text}: {name}"))
    }

    fn heard(sound: Sound) -> Self {
        Self::default().with(sound)
    }

    fn with(self, sound: Sound) -> Self {
        Self {
            sound: Some(sound),
            ..self
        }
    }

    fn said(self, voice: Line) -> Self {
        Self {
            voice: Some(voice),
            ..self
        }
    }
}

fn tell(
    what: Happening,
    concern: Concern,
    player: Team,
    relations: &TeamRelations,
    name: impl Fn(&str) -> &'static str,
) -> Option<Told> {
    use Concern::{Ally, Enemy, Own};
    use Happening::*;
    use Tone::{Alarm, Bad, Good, Plain};

    let told = match (what, concern) {
        (TrainingStarted, Own) => Told::heard(Sound::Training).said(Line::Training),
        (UnitReady(id), Own) => Told::about(Plain, t("就绪", "Ready"), name(id))
            .with(Sound::Ready)
            .said(Line::UnitReady),
        (UnitLost, Own) => Told::default().said(Line::UnitLost),
        (SiteStarted, Own) => Told::heard(Sound::Place),
        (SiteGivenUp | BuildingSold, Own) => Told::heard(Sound::Sold),
        (BuildingReady(id), Own) => Told::about(Good, t("建造完成", "Completed"), name(id))
            .with(Sound::Ready)
            .said(Line::ConstructionComplete),
        (BuildingLost(id), Own) => {
            Told::about(Bad, t("失去", "Lost"), name(id)).said(Line::BuildingLost)
        }
        (RepairStarted, Own) => Told::heard(Sound::Order),
        (UnderAttack(Attacked::Base), Own) => {
            Told::read(Alarm, t("基地遭到攻击", "Base under attack"))
                .with(Sound::Alert)
                .said(Line::BaseUnderAttack)
        }
        (UnderAttack(Attacked::Worker), Own) => {
            Told::read(Alarm, t("工程车遭到攻击", "Workers under attack"))
                .with(Sound::Alert)
                .said(Line::MinersUnderAttack)
        }
        (UnderAttack(Attacked::Unit), Own) => {
            Told::read(Alarm, t("单位遭到攻击", "Units under attack")).said(Line::UnitUnderAttack)
        }
        (UnderAttack(Attacked::Base), Ally) => {
            Told::read(Alarm, t("盟友基地遭到攻击", "Ally under attack"))
                .with(Sound::Alert)
                .said(Line::AllyUnderAttack)
        }
        (Captured { building, .. }, Own) => {
            Told::about(Good, t("已占领", "Captured"), name(building))
                .with(Sound::Captured)
                .said(Line::BuildingCaptured)
        }
        (Captured { building, from }, Enemy) if relations.are_allied(from, player) => {
            Told::about(Bad, t("被敌人占领", "Taken by the enemy"), name(building))
                .with(Sound::Alert)
                .said(Line::BuildingLost)
        }
        (CrateFound(effect), Own) => Told::read(Good, effect.label())
            .with(Sound::Crate)
            .said(Line::CrateFound),
        (Promoted { unit, rank }, Own) => {
            let who = format!("{} ({})", name(unit), veterancy_rank_label(rank));
            Told::about(Good, t("晋升", "Promoted"), &who)
                .with(Sound::Promoted)
                .said(Line::UnitPromoted)
        }
        (NothingToMine, Own) => Told::read(Bad, t("附近没有资源了", "Nothing left to mine nearby"))
            .said(Line::OreExhausted),
        (PowerLow, Own) => Told::read(
            Alarm,
            t("电力不足：生产减速", "Low power: production slows down"),
        )
        .with(Sound::PowerDown)
        .said(Line::LowPower),
        (PowerBack, Own) => Told::read(Good, t("电力恢复", "Power restored"))
            .with(Sound::PowerUp)
            .said(Line::PowerRestored),
        (PowerCharging(power), Enemy) if power.is_superweapon() => {
            let text = t("敌方正在准备超级武器", "Enemy prepares a superweapon");
            Told::about(Alarm, text, power.label()).with(Sound::Alert)
        }
        (PowerReady(power), Own) => {
            let voice = if power.is_superweapon() {
                Line::SuperweaponReady
            } else {
                Line::PowerAvailable
            };
            Told::about(Good, t("支援就绪", "Ready"), power.label())
                .with(Sound::PowerReady)
                .said(voice)
        }
        (PowerReady(power), Enemy) if power.is_superweapon() => {
            let text = t("敌方超级武器就绪", "Enemy superweapon ready");
            Told::about(Alarm, text, power.label())
                .with(Sound::Alert)
                .said(Line::EnemySuperweaponReady)
        }
        // Powers are heard on the battlefield.
        (PowerUsed(power), Own | Ally) => Told::read(Plain, power.label()),
        (PowerUsed(power), Enemy) if power.is_superweapon() => {
            Told::about(Alarm, t("敌方超级武器来袭", "Incoming"), power.label())
                .said(Line::EnemySuperweaponLaunched)
        }
        (PowerUsed(power), Enemy) => Told::about(Alarm, t("敌方支援", "Enemy uses"), power.label())
            .said(Line::EnemyPowerUsed),
        (Refused(why), Own) => {
            let told = Told::read(Bad, why.text()).with(Sound::Error);
            match why {
                Refusal::NoOre => told.said(Line::NotEnoughOre),
                Refusal::NoCrystal => told.said(Line::NotEnoughCrystal),
                Refusal::Site(_) => told.said(Line::CannotBuildHere),
                _ => told,
            }
        }
        _ => return None,
    };
    Some(told)
}

/// Says who is out while the others fight on.
pub(crate) fn tell_defeats(
    battle: Res<MatchState>,
    visible_player: Res<VisiblePlayer>,
    relations: Res<TeamRelations>,
    mut before: Local<Vec<bool>>,
    mut battle_log: ResMut<BattleLog>,
    mut cues: MessageWriter<Cue>,
) {
    if battle.is_running() && before.len() == battle.alive.len() {
        for (index, _) in before
            .iter()
            .enumerate()
            .filter(|(index, was_alive)| **was_alive && !battle.alive[*index])
        {
            let team = Team::Player(index);
            if team == visible_player.team {
                continue;
            }
            let (tone, text) = if relations.are_enemies(visible_player.team, team) {
                (
                    Tone::Good,
                    t("一名敌人被击败", "An enemy has been defeated"),
                )
            } else {
                (Tone::Bad, t("一名盟友被击败", "An ally has been defeated"))
            };
            battle_log.say(tone, text, None);
            cues.write(Cue::Line(Line::PlayerDefeated));
        }
    }
    before.clone_from(&battle.alive);
}

#[cfg(test)]
mod tests {
    use super::*;

    fn hear(player: usize, news: &[News]) -> BattleLog {
        let mut app = App::new();
        app.add_message::<News>()
            .init_resource::<BattleLog>()
            .add_message::<Cue>()
            .init_resource::<PlayerFactions>()
            .insert_resource(VisiblePlayer::per_player(Team::Player(player)))
            .insert_resource(TeamRelations::default())
            .add_systems(Update, tell_news);
        for news in news {
            app.world_mut().write_message(*news);
        }
        app.update();
        app.world_mut().remove_resource::<BattleLog>().unwrap()
    }

    fn lines(log: &BattleLog) -> Vec<(&str, u32)> {
        log.lines
            .iter()
            .map(|line| (line.text.as_str(), line.count))
            .collect()
    }

    #[test]
    fn a_player_hears_only_what_concerns_them() {
        let ready = News::at(Team::Player(1), Happening::UnitReady("Tank"), Vec3::X);
        assert!(hear(0, &[ready]).lines.is_empty());
        assert_eq!(hear(1, &[ready]).latest_place, Some(Vec3::X));
        let strike = Happening::PowerUsed(SupportPowerKind::OrbitalStrike);
        assert_eq!(
            hear(0, &[News::new(Team::Player(1), strike)]).lines[0].tone,
            Tone::Alarm
        );
        assert_eq!(
            hear(1, &[News::new(Team::Player(1), strike)]).lines[0].tone,
            Tone::Plain
        );
    }

    #[test]
    fn the_same_line_is_counted_and_attacks_are_reported_once() {
        let poor = News::new(Team::Player(0), Happening::Refused(Refusal::NoOre));
        let hit = News::at(
            Team::Player(0),
            Happening::UnderAttack(Attacked::Base),
            Vec3::Z,
        );
        let log = hear(0, &[poor, hit, poor, hit, poor]);
        assert_eq!(
            lines(&log),
            [("Base under attack", 1), ("Not enough ore", 3)]
        );
    }
}
