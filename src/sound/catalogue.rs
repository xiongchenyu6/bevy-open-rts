//! All sounds and spoken lines: their files, how loud they are and how many may be heard at once.

/// How a file is stored: short sounds need no decoder, long ones are packed.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Format {
    Wav,
    Ogg,
}

#[derive(Clone, Copy, Debug)]
pub(super) struct SoundDef {
    file: &'static str,
    /// Number of recordings. One of them is taken by chance, never the same twice in a row.
    pub(super) takes: usize,
    format: Format,
    pub(super) gain: f32,
    /// The pitch differs by up to this share.
    pub(super) spread: f32,
    /// Seconds from one start to the next.
    pub(super) gap: f32,
    /// How many may sound at the same time.
    pub(super) most: usize,
    /// Who gives way when everything sounds at once: the lower.
    pub(super) rank: u8,
    /// How far it carries beyond the edge of the view, 1 is usual.
    pub(super) carries: f32,
}

impl SoundDef {
    /// Path of a recording, counted from 0.
    pub(super) fn path(&self, take: usize) -> String {
        let ending = match self.format {
            Format::Wav => "wav",
            Format::Ogg => "ogg",
        };
        if self.takes == 1 {
            format!("sfx/{}.{ending}", self.file)
        } else {
            format!("sfx/{}_{}.{ending}", self.file, take + 1)
        }
    }

    const fn long(self) -> Self {
        Self {
            format: Format::Ogg,
            ..self
        }
    }

    const fn rank(self, rank: u8) -> Self {
        Self { rank, ..self }
    }

    const fn limit(self, gap: f32, most: usize) -> Self {
        Self { gap, most, ..self }
    }

    const fn carries(self, carries: f32) -> Self {
        Self { carries, ..self }
    }

    const fn steady(self) -> Self {
        Self {
            spread: 0.0,
            ..self
        }
    }
}

/// File, number of recordings and gain.
const fn sound(file: &'static str, takes: usize, gain: f32) -> SoundDef {
    SoundDef {
        file,
        takes,
        format: Format::Wav,
        gain,
        spread: 0.05,
        gap: 0.05,
        most: 4,
        rank: 1,
        carries: 1.0,
    }
}

/// A sound of the interface: always the same.
const fn sign(file: &'static str, takes: usize, gain: f32) -> SoundDef {
    sound(file, takes, gain).steady().limit(0.06, 2).rank(3)
}

/// A sound that goes on for as long as something works.
const fn hum(file: &'static str, gain: f32) -> SoundDef {
    sound(file, 1, gain).long().steady()
}

macro_rules! sounds {
    ($($sound:ident: $def:expr,)*) => {
        #[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
        pub(crate) enum Sound {
            $($sound),*
        }

        impl Sound {
            #[cfg(test)]
            pub(super) const ALL: &[Self] = &[$(Self::$sound),*];

            pub(super) const fn def(self) -> SoundDef {
                match self {
                    $(Self::$sound => $def),*
                }
            }
        }
    };
}

sounds! {
    // Weapons.
    Bullet: sound("bullet", 3, 0.34).limit(0.045, 6).rank(0),
    Shell: sound("shell", 3, 0.62).limit(0.05, 5),
    Howitzer: sound("howitzer", 3, 0.80).long().limit(0.08, 4).rank(2).carries(1.6),
    Mortar: sound("mortar", 3, 0.70).long().limit(0.08, 4).carries(1.4),
    Rocket: sound("rocket", 3, 0.52).limit(0.06, 5),
    Flak: sound("flak", 3, 0.42).limit(0.05, 5).rank(0),
    Beam: sound("beam", 3, 0.55).limit(0.07, 4),
    Rail: sound("rail", 2, 0.75).long().limit(0.1, 3).rank(2).carries(1.4),
    Flame: hum("flame_loop", 0.62),
    Drill: hum("drill_loop", 0.60),
    Bomb: sound("bomb", 2, 0.45).long(),
    Bolt: sound("bolt", 3, 0.46).limit(0.05, 5),
    Arc: sound("arc", 3, 0.50).limit(0.06, 5),
    // Where shots land, and what falls.
    HitArmour: sound("hit_armour", 3, 0.20).limit(0.06, 4).rank(0),
    HitGround: sound("hit_ground", 3, 0.18).limit(0.06, 3).rank(0),
    HitEnergy: sound("hit_energy", 3, 0.30).limit(0.06, 4).rank(0),
    BlastSmall: sound("blast_small", 3, 0.52).limit(0.05, 6),
    BlastMid: sound("blast_mid", 3, 0.72).long().limit(0.06, 5).rank(2).carries(1.4),
    BlastBig: sound("blast_big", 3, 0.90).long().limit(0.1, 4).rank(3).carries(2.2),
    BlastHuge: sound("blast_huge", 2, 1.0).long().limit(0.3, 2).rank(4).carries(6.0),
    Collapse: sound("collapse", 3, 0.75).long().limit(0.15, 3).rank(2).carries(1.6),
    Crash: sound("crash", 2, 0.75).long().rank(2).carries(1.4),
    Down: sound("down", 3, 0.36).limit(0.09, 3),
    Splash: sound("splash", 2, 0.5).long(),
    // Machines.
    Tracks: hum("tracks_loop", 0.50),
    Wheels: hum("wheels_loop", 0.42),
    Cushion: hum("hover_loop", 0.45),
    Rotor: hum("rotor_loop", 0.52),
    Jet: hum("jet_loop", 0.50),
    Glider: hum("glider_loop", 0.45),
    Step: sound("step", 3, 0.42).limit(0.07, 4),
    Boots: sound("boots", 3, 0.16).limit(0.12, 3).rank(0),
    // Work.
    Place: sound("place", 3, 0.60).long().rank(2),
    Build: hum("build_loop", 0.42),
    Repair: hum("repair_loop", 0.40),
    Ore: sound("ore", 3, 0.26).limit(0.12, 4).rank(0),
    Unload: sound("unload", 2, 0.34).long().limit(0.3, 2),
    Gate: sound("gate", 2, 0.40).long().limit(0.4, 2),
    PowerDown: sign("power_down", 1, 0.75).long(),
    PowerUp: sign("power_up", 1, 0.65).long(),
    Crate: sign("crate", 1, 0.65).long(),
    Sold: sign("sold", 1, 0.65).long(),
    Captured: sign("captured", 1, 0.75).long(),
    // Support powers.
    Siren: sign("siren", 1, 0.70).long().limit(5.0, 1).rank(4),
    OrbitalCharge: sound("orbital_charge", 1, 0.75).long().rank(4).carries(4.0),
    OrbitalStrike: sound("orbital_strike", 1, 0.85).long().rank(4).carries(4.0),
    DoomLaunch: sound("doom_launch", 1, 0.80).long().rank(4).carries(6.0),
    DoomFall: sound("doom_fall", 1, 0.85).long().rank(4).carries(6.0),
    RiftOpen: sound("rift_open", 1, 0.85).long().rank(4).carries(4.0),
    Rift: hum("rift_loop", 0.65).carries(4.0),
    Emp: sound("emp", 1, 0.85).long().rank(4).carries(3.0),
    ShieldUp: sound("shield_up", 1, 0.70).long().rank(3).carries(2.0),
    Drums: sound("drums", 1, 0.80).long().rank(3).carries(3.0),
    Swarm: sound("swarm", 1, 0.65).long().rank(3).carries(2.0),
    Sweep: sound("sweep", 1, 0.60).long().rank(3).carries(6.0),
    Transport: sound("transport", 1, 0.75).long().rank(3).carries(3.0),
    // Interface.
    Touch: sign("ui_hover", 1, 0.22).limit(0.05, 1).rank(0),
    Press: sign("ui_press", 2, 0.55),
    Open: sign("ui_open", 1, 0.55),
    Close: sign("ui_close", 1, 0.50),
    Error: sign("ui_error", 1, 0.70).limit(0.25, 1),
    Select: sign("select", 2, 0.45),
    Order: sign("order", 3, 0.42),
    Attack: sign("attack", 2, 0.50),
    Rally: sign("rally", 1, 0.50),
    Training: sign("training", 1, 0.50),
    Ready: sign("ready", 1, 0.55).limit(0.4, 1),
    Promoted: sign("promoted", 1, 0.55).long().limit(0.8, 1),
    Alert: sign("alert", 1, 0.75).limit(2.0, 1).rank(4),
    PowerReady: sign("power_ready", 1, 0.70).long().limit(0.6, 1),
    Start: sign("start", 1, 0.80).long(),
    Message: sign("message", 1, 0.55).limit(0.3, 1),
    // Places and weather.
    Desert: hum("desert_loop", 0.36),
    Meadow: hum("meadow_loop", 0.36),
    Snow: hum("snow_loop", 0.36),
    Ash: hum("ash_loop", 0.40),
    Storm: hum("storm_loop", 0.60),
    Thunder: sound("thunder", 3, 0.70).long().limit(2.0, 2).rank(2).carries(9.0),
}

#[derive(Clone, Copy, Debug)]
pub(super) struct LineDef {
    pub(super) file: &'static str,
    /// The higher is said first.
    pub(super) rank: u8,
    /// Seconds until it may be said again.
    pub(super) silence: f32,
}

macro_rules! lines {
    ($($line:ident: $file:literal, $rank:literal, $silence:literal;)*) => {
        /// What the announcer says.
        #[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
        pub(crate) enum Line {
            $($line),*
        }

        impl Line {
            pub(super) const ALL: &[Self] = &[$(Self::$line),*];

            pub(super) const fn def(self) -> LineDef {
                match self {
                    $(Self::$line => LineDef { file: $file, rank: $rank, silence: $silence }),*
                }
            }
        }
    };
}

lines! {
    BattleBegins: "battle_begins", 5, 1.0;
    ConstructionComplete: "construction_complete", 2, 3.0;
    UnitReady: "unit_ready", 1, 5.0;
    Training: "training", 0, 4.0;
    NotEnoughOre: "not_enough_ore", 2, 5.0;
    NotEnoughCrystal: "not_enough_crystal", 2, 5.0;
    LowPower: "low_power", 3, 12.0;
    PowerRestored: "power_restored", 1, 12.0;
    BaseUnderAttack: "base_under_attack", 4, 12.0;
    UnitUnderAttack: "unit_under_attack", 2, 15.0;
    MinersUnderAttack: "miners_under_attack", 4, 12.0;
    AllyUnderAttack: "ally_under_attack", 2, 20.0;
    UnitLost: "unit_lost", 1, 12.0;
    BuildingLost: "building_lost", 3, 6.0;
    BuildingCaptured: "building_captured", 3, 3.0;
    UnitPromoted: "unit_promoted", 1, 12.0;
    CrateFound: "crate_found", 1, 3.0;
    PowerAvailable: "power_available", 2, 3.0;
    SuperweaponReady: "superweapon_ready", 4, 3.0;
    EnemySuperweaponReady: "enemy_superweapon_ready", 4, 5.0;
    EnemySuperweaponLaunched: "enemy_superweapon_launched", 5, 3.0;
    EnemyPowerUsed: "enemy_power_used", 3, 6.0;
    NewObjective: "new_objective", 4, 1.0;
    PlayerDefeated: "player_defeated", 3, 1.0;
    PlayerLeft: "player_left", 7, 1.0;
    EnemySurrenders: "enemy_surrenders", 7, 1.0;
    EnemyHeadquartersLost: "enemy_headquarters_lost", 4, 1.0;
    CannotBuildHere: "cannot_build_here", 2, 5.0;
    OreExhausted: "ore_exhausted", 2, 30.0;
    Victory: "victory", 6, 1.0;
    Defeat: "defeat", 6, 1.0;
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::BTreeSet;
    use std::path::Path;

    #[test]
    fn every_sound_has_its_files_and_no_file_is_left_over() {
        let folder = Path::new(env!("CARGO_MANIFEST_DIR")).join("assets");
        let named = Sound::ALL
            .iter()
            .flat_map(|sound| (0..sound.def().takes).map(|take| sound.def().path(take)))
            .collect::<BTreeSet<_>>();
        let there = std::fs::read_dir(folder.join("sfx"))
            .unwrap()
            .map(|file| format!("sfx/{}", file.unwrap().file_name().to_string_lossy()))
            .collect::<BTreeSet<_>>();
        assert_eq!(named, there);
    }
}
