//! Soldiers have bones. Their movements are pictures of all bones which `tools/art/soldiers.py`
//! takes from the animation library; here they are read and put together.

use serde::Deserialize;

use crate::*;

/// How far the kick of a shot turns the upper body, and how far it pushes it back.
const KICK_ANGLE: f32 = 0.09;
const KICK_WAY_M: f32 = 0.03;
/// Numbers of a bone in a file: a quaternion and a shift.
const NUMBERS: usize = 7;
const SHIFTS_PER_METRE: f32 = 8192.0;

/// What the body of a soldier does.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "snake_case")]
pub(crate) enum Stance {
    #[default]
    Idle,
    Run,
    Aim,
    FallTurning,
    FallBackwards,
    Collapse,
}

/// The pictures of one movement.
#[derive(Clone, Debug, Deserialize)]
pub(crate) struct Clip {
    name: Stance,
    first: u32,
    frames: u32,
    /// Pictures in a second.
    pace: f32,
    loops: bool,
    /// Metres over the ground in one round.
    pub(crate) way: f32,
}

/// Two pictures and the share of the second one.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub(crate) struct Between {
    pub(crate) first: u32,
    pub(crate) second: u32,
    pub(crate) mix: f32,
}

impl Between {
    pub(crate) fn nearest(self) -> u32 {
        if self.mix < 0.5 {
            self.first
        } else {
            self.second
        }
    }
}

impl Clip {
    pub(crate) fn seconds(&self) -> f32 {
        self.frames as f32 / self.pace
    }

    /// The pictures that belong to this moment.
    pub(crate) fn at(&self, seconds: f32) -> Between {
        let last = self.frames - 1;
        let at = seconds.max(0.0) * self.pace;
        let at = if self.loops {
            at % self.frames as f32
        } else {
            at.min(last as f32)
        };
        let first = (at as u32).min(last);
        let second = match first == last {
            true if self.loops => 0,
            true => last,
            false => first + 1,
        };
        Between {
            first: self.first + first,
            second: self.first + second,
            mix: at - first as f32,
        }
    }
}

/// The bones of a model and everything they can do.
#[derive(Debug)]
pub(crate) struct Bones {
    /// Bones in one picture.
    count: usize,
    /// The bones from this one on are lifted with the weapon, about the waist.
    upper: usize,
    waist: Vec3,
    clips: Vec<Clip>,
    /// Turn and shift of all bones of all pictures.
    places: Vec<(Quat, Vec3)>,
}

/// `Bones` in the head of a model file.
#[derive(Clone, Deserialize)]
pub(crate) struct BonesHead {
    count: usize,
    upper: usize,
    waist: Vec3,
    pictures: usize,
    clips: Vec<Clip>,
}

impl BonesHead {
    pub(crate) fn bytes(&self) -> usize {
        self.pictures * self.count * NUMBERS * 2
    }

    pub(crate) fn read(&self, bytes: &[u8]) -> Bones {
        let numbers = (bytes.chunks_exact(2))
            .map(|pair| f32::from(i16::from_le_bytes([pair[0], pair[1]])))
            .collect::<Vec<_>>();
        let places = numbers.chunks_exact(NUMBERS).map(|n| {
            let turn = Quat::from_xyzw(n[0], n[1], n[2], n[3]).normalize();
            (turn, Vec3::new(n[4], n[5], n[6]) / SHIFTS_PER_METRE)
        });
        Bones {
            count: self.count,
            upper: self.upper,
            waist: self.waist,
            clips: self.clips.clone(),
            places: places.collect(),
        }
    }
}

impl Bones {
    pub(crate) fn clip(&self, stance: Stance) -> Option<&Clip> {
        self.clips.iter().find(|clip| clip.name == stance)
    }

    /// Everything as rows of four numbers for `figure.wgsl`: the waist and the first upper bone,
    /// then turn and shift of each bone.
    pub(crate) fn rows(&self) -> Vec<Vec4> {
        let bones =
            (self.places.iter()).flat_map(|(turn, shift)| [Vec4::from(*turn), shift.extend(0.0)]);
        std::iter::once(self.waist.extend(self.upper as f32))
            .chain(bones)
            .collect()
    }

    /// Row in which a picture begins.
    pub(crate) fn row(&self, picture: u32) -> f32 {
        (1 + picture as usize * self.count * 2) as f32
    }

    /// Where a bone takes what hangs on it; the same rules as `boned` in `figure.wgsl`.
    pub(crate) fn place(&self, bone: usize, pose: &Pose) -> (Quat, Vec3) {
        let of = |picture: u32| self.places[picture as usize * self.count + bone];
        let (first, second) = (of(pose.bones.first), of(pose.bones.second));
        let turn = first.0.lerp(second.0, pose.bones.mix);
        let shift = first.1.lerp(second.1, pose.bones.mix);
        if bone < self.upper {
            return (turn, shift);
        }
        let lift = Quat::from_rotation_x(pose.gun + pose.recoil * KICK_ANGLE);
        let back = Vec3::Z * pose.recoil * KICK_WAY_M;
        (lift * turn, lift * (shift - self.waist) + self.waist + back)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn clip(loops: bool) -> Clip {
        Clip {
            name: Stance::Run,
            first: 10,
            frames: 4,
            pace: 2.0,
            loops,
            way: 1.0,
        }
    }

    #[test]
    fn a_movement_that_goes_round_ends_where_it_begins() {
        let run = clip(true);
        assert_eq!(run.at(0.0).nearest(), 10);
        let end = run.at(1.75);
        assert_eq!((end.first, end.second, end.mix), (13, 10, 0.5));
        assert_eq!(run.at(run.seconds() + 0.5), run.at(0.5));
    }

    #[test]
    fn who_has_fallen_stays_down() {
        let fall = clip(false);
        assert_eq!(fall.at(1.5).nearest(), 13);
        assert_eq!(fall.at(60.0).nearest(), 13);
    }
}
