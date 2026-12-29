//! What the bodies of soldiers do, and how they go over from one movement into the next.

use super::*;

/// Seconds in which one stance goes over into another.
const CHANGE_SECONDS: f32 = 0.16;
/// Below this pace they do not lift their feet.
const STANDING_SPEED: f32 = 0.3;

#[derive(Component)]
pub(super) struct Soldier {
    stance: Stance,
    /// Seconds of the movement that have passed.
    at: f32,
    /// The picture from which the body comes, and the share of it that is still seen.
    left: u32,
    change: f32,
    /// Own number, 0..1, so that they do not all breathe at the same time.
    own: f32,
}

impl Soldier {
    pub(super) fn new(own: f32) -> Self {
        Self {
            stance: Stance::Idle,
            at: own * 10.0,
            left: 0,
            change: 0.0,
            own,
        }
    }

    pub(super) fn take(&mut self, stance: Stance, bones: &Bones) {
        if self.stance == stance {
            return;
        }
        if let Some(clip) = bones.clip(self.stance) {
            self.left = clip.at(self.at).nearest();
            self.change = 1.0;
        }
        self.stance = stance;
        self.at = match (stance, bones.clip(stance)) {
            (Stance::Idle | Stance::Aim, Some(clip)) => self.own * clip.seconds(),
            // Some begin with the left foot.
            (Stance::Run, Some(clip)) if self.own > 0.5 => clip.seconds() * 0.5,
            _ => 0.0,
        };
    }

    /// Goes on for `dt` seconds. `pace` is the speed of the movement.
    pub(super) fn go_on(&mut self, bones: &Bones, dt: f32, pace: f32) -> Between {
        let Some(clip) = bones.clip(self.stance) else {
            return Between::default();
        };
        self.at += dt * pace;
        self.change = (self.change - dt / CHANGE_SECONDS).max(0.0);
        let now = clip.at(self.at);
        if self.change == 0.0 {
            return now;
        }
        Between {
            first: now.nearest(),
            second: self.left,
            mix: self.change * self.change * (3.0 - 2.0 * self.change),
        }
    }

    /// Runs, aims or stands as its thing does. Returns whether it has put down a foot.
    pub(super) fn follow(
        &mut self,
        bones: &Bones,
        pose: &mut Pose,
        speed: f32,
        aims: bool,
        dt: f32,
    ) -> bool {
        let runs = speed > STANDING_SPEED;
        self.take(
            match (runs, aims) {
                (true, _) => Stance::Run,
                (_, true) => Stance::Aim,
                _ => Stance::Idle,
            },
            bones,
        );
        let clip = bones
            .clip(self.stance)
            .filter(|clip| runs && clip.way > 0.0);
        let pace = clip.map_or(1.0, |clip| speed / (clip.way / clip.seconds()));
        let steps = |at: f32| clip.map_or(0.0, |clip| (at / clip.seconds() * 2.0).floor());
        let before = steps(self.at);
        pose.bones = self.go_on(bones, dt, pace);
        steps(self.at) > before
    }
}

/// Those who were hit fall down.
pub(super) fn fall_down(
    time: Res<Time>,
    models: Res<Assets<Model>>,
    mut fallen: Query<(&mut Soldier, &mut Figure), With<Wreck>>,
) {
    for (mut soldier, mut figure) in &mut fallen {
        if let Some(bones) = models.get(&figure.model).and_then(|m| m.bones.as_ref()) {
            figure.pose.bones = soldier.go_on(bones, time.delta_secs(), 1.0);
        }
    }
}
