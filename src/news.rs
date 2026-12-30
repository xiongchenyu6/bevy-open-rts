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
    UnitLost(Option<Killer>),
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

/// Who has destroyed a unit.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub(crate) struct Killer {
    #[serde(deserialize_with = "known_id")]
    pub(crate) id: Id,
    pub(crate) team: Team,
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
/// Whoever loses so many units within so many seconds hears who did it and what helps, but not all
/// the time.
const HEAVY_LOSSES: usize = 6;
const LOSS_SECONDS: f32 = 14.0;
const LOSS_SILENCE_SECONDS: f32 = 45.0;

/// The last lines, oldest first.
#[derive(Resource, Default)]
pub(crate) struct BattleLog {
    pub(crate) lines: VecDeque<LogLine>,
    /// Where something happened last.
    pub(crate) latest_place: Option<Vec3>,
    attack_silence: f32,
    /// Units that fell lately: seconds since then, and who did it.
    losses: Vec<(f32, Killer)>,
    loss_silence: f32,
    /// How each team stood in the last frame.
    standings: Vec<Standing>,
}

#[derive(Clone, Copy)]
struct Standing {
    fate: Fate,
    /// It has no command center.
    is_exposed: bool,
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

    /// Notes a loss. Tells who has destroyed the most lately, when it was too many.
    fn mourn(&mut self, killer: Killer) -> Option<Killer> {
        self.losses.push((0.0, killer));
        if self.losses.len() < HEAVY_LOSSES || self.loss_silence > 0.0 {
            return None;
        }
        self.loss_silence = LOSS_SILENCE_SECONDS;
        let losses = std::mem::take(&mut self.losses);
        let count = |killer: Killer| losses.iter().filter(|loss| loss.1 == killer).count();
        (losses.iter().map(|loss| loss.1)).max_by_key(|killer| count(*killer))
    }
}

/// Lets lines run out, also while the battle is paused.
pub(crate) fn age_battle_log(time: Res<Time<Real>>, mut battle_log: ResMut<BattleLog>) {
    let seconds = time.delta_secs();
    battle_log.attack_silence = (battle_log.attack_silence - seconds).max(0.0);
    battle_log.loss_silence = (battle_log.loss_silence - seconds).max(0.0);
    battle_log.losses.retain_mut(|(age, _)| {
        *age += seconds;
        *age < LOSS_SECONDS
    });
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
        if let (Happening::UnitLost(Some(killer)), Concern::Own) = (news.what, concern)
            && let Some(worst) = battle_log.mourn(killer)
        {
            let own = factions.faction(player);
            let text = heavy_losses(worst.id, factions.faction(worst.team), own);
            battle_log.say(Tone::Bad, text, news.place());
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
        Self::read(tone, about(text, name))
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
        (UnitLost(_), Own) => Told::default().said(Line::UnitLost),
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
            let who = with_remark(name(unit), veterancy_rank_label(rank));
            Told::about(Good, t("晋升", "Promoted"), &who)
                .with(Sound::Promoted)
                .said(Line::UnitPromoted)
        }
        (NothingToMine, Own) => Told::read(Bad, t("附近没有资源了", "No resources left nearby"))
            .said(Line::OreExhausted),
        (PowerLow, Own) => Told::read(
            Alarm,
            t("电力不足：生产减速", "Low power: production slowed"),
        )
        .with(Sound::PowerDown)
        .said(Line::LowPower),
        (PowerBack, Own) => Told::read(Good, t("电力恢复", "Power restored"))
            .with(Sound::PowerUp)
            .said(Line::PowerRestored),
        (PowerCharging(power), Enemy) if power.is_superweapon() => {
            let text = t("敌方正在准备超级武器", "Enemy superweapon charging");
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
        (PowerUsed(power), Enemy) => {
            Told::about(Alarm, t("敌方支援", "Enemy support power"), power.label())
                .said(Line::EnemyPowerUsed)
        }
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

/// Who destroyed the most, and what the own faction has against that.
fn heavy_losses(
    killer: Id,
    theirs: Option<SkirmishFaction>,
    own: Option<SkirmishFaction>,
) -> String {
    let text = t("损失惨重，多数毁于", "Heavy losses, mostly to");
    let told = about(text, entity_name(killer, theirs));
    let armour = registry::entity(killer).map(|def| def.armour);
    let answer = own
        .zip(armour)
        .and_then(|(own, armour)| answer_to(armour, own));
    let Some(answer) = answer else {
        return told;
    };
    let hint = t("可用来对付", "Counter it with");
    let hint = about(hint, entity_name(answer, own));
    format!("{told}{}{hint}", t("。", ". "))
}

/// Says who is out of the match, and whose base lies open. What is so when a match begins is no
/// news: a saved one may go on in the middle of it.
pub(crate) fn tell_fates(
    battle: Res<MatchState>,
    visible_player: Res<VisiblePlayer>,
    relations: Res<TeamRelations>,
    mut battle_log: ResMut<BattleLog>,
    mut cues: MessageWriter<Cue>,
) {
    let player = visible_player.team;
    let teams = player_teams(battle.fates.len()).map(|team| Standing {
        fate: battle.fate(team),
        is_exposed: battle.is_exposed(team),
    });
    let now = teams.collect::<Vec<_>>();
    let before = std::mem::replace(&mut battle_log.standings, now.clone());
    for ((team, before), now) in player_teams(now.len()).zip(before).zip(now) {
        let is_enemy = relations.are_enemies(player, team);
        let told = if now.fate != before.fate && team != player {
            fate_told(now.fate, is_enemy)
        } else if now.is_exposed && !before.is_exposed {
            Some(opening_told(is_enemy, team == player))
        } else {
            None
        };
        let Some((tone, text, line)) = told else {
            continue;
        };
        battle_log.say(tone, text, None);
        // The last word says it too.
        let is_last = battle.ending.is_some() && now.fate == Fate::Beaten;
        if let Some(line) = line.filter(|_| !is_last) {
            cues.write(Cue::Line(line));
        }
    }
}

fn fate_told(fate: Fate, is_enemy: bool) -> Option<(Tone, &'static str, Option<Line>)> {
    let tone = if is_enemy { Tone::Good } else { Tone::Bad };
    let (text, line) = match (fate, is_enemy) {
        (Fate::Fights, _) => return None,
        (Fate::Beaten, true) => (
            t("一名敌人被击败", "An enemy has been defeated"),
            Line::PlayerDefeated,
        ),
        (Fate::Beaten, false) => (
            t("一名盟友被击败", "An ally has been defeated"),
            Line::PlayerDefeated,
        ),
        (Fate::Surrendered, true) => (
            t("敌人投降了", "The enemy surrenders"),
            Line::EnemySurrenders,
        ),
        (Fate::Surrendered, false) => (
            t("一名盟友投降了", "An ally has surrendered"),
            Line::PlayerDefeated,
        ),
        (Fate::Left, _) => (
            t("一名玩家已离开战斗", "A player has left the battle"),
            Line::PlayerLeft,
        ),
    };
    Some((tone, text, Some(line)))
}

/// A side has lost its command center and fights on.
fn opening_told(is_enemy: bool, is_own: bool) -> (Tone, &'static str, Option<Line>) {
    match (is_enemy, is_own) {
        (true, _) => (
            Tone::Good,
            t(
                "敌方指挥中心已被摧毁，其余建筑已显示在地图上",
                "Enemy command center destroyed. The rest of their base is revealed on your map",
            ),
            Some(Line::EnemyHeadquartersLost),
        ),
        (_, true) => (
            Tone::Alarm,
            t(
                "指挥中心已失去，敌人能看到你的所有建筑",
                "Command center lost. The enemy can see all your buildings",
            ),
            None,
        ),
        _ => (
            Tone::Bad,
            t(
                "盟友失去了指挥中心",
                "An ally has lost their command center",
            ),
            None,
        ),
    }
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
    fn heavy_losses_are_explained_once() {
        let lost = |id| {
            let killer = Killer {
                id,
                team: Team::Player(1),
            };
            News::at(Team::Player(0), Happening::UnitLost(Some(killer)), Vec3::X)
        };
        let few = [lost("BomberVTOL"); 5];
        assert!(hear(0, &few).lines.is_empty());
        let mut many = vec![lost("Tank"), lost("Tank")];
        many.extend([lost("BomberVTOL"); 12]);
        let log = hear(0, &many);
        assert_eq!(log.lines.len(), 1);
        let bomber = entity_name("BomberVTOL", None);
        assert!(log.lines[0].text.contains(bomber), "{:?}", log.lines[0]);
    }

    #[test]
    fn every_faction_has_an_answer_to_everything() {
        use registry::Armour::{Air, Heavy, Infantry, Light, Structure};
        for faction in SkirmishFaction::ALL {
            for armour in [Air, Heavy, Infantry, Light, Structure] {
                let answer = answer_to(armour, faction).and_then(registry::entity);
                let weapon = answer.and_then(|def| def.weapon).expect("a weapon");
                assert!(weapon.kind.against(armour) >= 0.8, "{faction:?} {armour:?}");
            }
        }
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

    #[test]
    fn who_comes_into_a_running_battle_hears_what_happens_from_then_on() {
        use Fate::{Beaten, Fights, Surrendered};
        let mut app = App::new();
        app.init_resource::<MatchState>()
            .init_resource::<BattleLog>()
            .add_message::<Cue>()
            .insert_resource(VisiblePlayer::per_player(Team::Player(0)))
            .insert_resource(TeamRelations::default())
            .add_systems(Update, tell_fates);
        let mut told = |fates: [Fate; 3]| {
            // It comes from the host, and nobody has looked at the bases here so far.
            app.world_mut().resource_mut::<MatchState>().fates = fates.into();
            app.update();
            let log = app.world().resource::<BattleLog>();
            log.lines
                .iter()
                .map(|line| line.text.clone())
                .collect::<Vec<_>>()
        };
        assert!(told([Fights, Fights, Beaten]).is_empty());
        assert!(told([Fights, Fights, Beaten]).is_empty());
        assert_eq!(
            told([Fights, Surrendered, Beaten]),
            ["The enemy surrenders"]
        );
    }
}
