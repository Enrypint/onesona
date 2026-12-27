//! The engine's own movement, for avatars that get no pose: previews, and characters too unlike a human to copy.

use std::f32::consts::PI;

use glam::{Quat, Vec3};

use crate::human::HumanBone::*;
use crate::pose::Turns;

/// What an avatar without a pose is doing.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Stance {
    /// Metres per second along the ground. The avatar stands, walks or runs.
    pub speed: f32,
    pub posture: Posture,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Posture {
    #[default]
    Upright,
    Airborne,
    /// Like an animal, on hands and feet.
    OnFours,
    /// On the haunches, with the hands on the ground.
    Sitting,
}

impl Posture {
    pub const ALL: [Self; 4] = [Self::Upright, Self::Airborne, Self::OnFours, Self::Sitting];
}

/// Where the avatar is in its breath and its step. Changes of stance blend in.
#[derive(Default)]
pub struct Gait {
    time: f32,
    phase: f32,
    speed: f32,
    air: f32,
    fours: f32,
    sitting: f32,
}

impl Gait {
    pub fn advance(&mut self, stance: Stance, dt: f32) {
        let ease = 1.0 - (-dt * 10.0).exp();
        self.speed += (stance.speed - self.speed) * ease;
        let lean = |amount: &mut f32, wanted: bool| *amount += (if wanted { 1.0 } else { 0.0 } - *amount) * ease;
        lean(&mut self.air, stance.posture == Posture::Airborne);
        lean(&mut self.fours, matches!(stance.posture, Posture::OnFours | Posture::Sitting));
        lean(&mut self.sitting, stance.posture == Posture::Sitting);
        self.time += dt;
        // Steps get longer as well as quicker, so their rate grows slower than the speed.
        self.phase += 5.0 * self.speed.sqrt() * dt;
    }

    /// Turns the bones away from the rest pose. `arms` are the directions of the left and the right arm at rest.
    /// Returns how far the hips move up, as a share of their height.
    pub fn pose(&self, arms: [Option<Vec3>; 2], turns: &mut Turns) -> f32 {
        let [reach, bend] = self.stride();
        let elbow = (0.2 + 0.36 * self.speed).min(1.6);
        let breath = self.breath();

        // The hips go along with the leg that swings, the shoulders against it, and the head nods a little.
        let (side, step) = (reach * self.phase.sin(), reach * self.phase.cos());
        turns[Hips as usize] = Some(Quat::from_rotation_y(-0.16 * side) * Quat::from_rotation_z(0.07 * step));
        turns[Spine as usize] = Some(Quat::from_rotation_x(bend * 0.12));
        turns[Chest as usize] = Some(Quat::from_rotation_y(0.1 * side) * Quat::from_rotation_x(bend * 0.12 + breath));
        let nod = Quat::from_rotation_x(0.05 * reach * (2.0 * self.phase).sin()) * Quat::from_rotation_z(0.03 * step);
        turns[Head as usize] = Some(Quat::from_rotation_y((self.time * 0.4).sin() * 0.08) * nod);

        self.legs(turns);
        let hands = [(LeftUpperArm, LeftLowerArm, LeftHand, 1.0), (RightUpperArm, RightLowerArm, RightHand, -1.0)];
        for ((upper, lower, hand, side), rest) in hands.into_iter().zip(arms) {
            let Some(rest) = rest else { continue };
            let hanging = Vec3::new(side * (0.28 + breath), -1.0, 0.05);
            let flailing = Vec3::new(side, 0.1 + 0.2 * (self.time * 9.0 + side).sin(), 0.1);
            let turn = Quat::from_rotation_arc(rest, hanging.lerp(flailing, self.air).normalize());
            let swing = side * reach * 0.9 * self.phase.sin();
            turns[upper as usize] = Some(Quat::from_rotation_x(swing) * turn);
            turns[lower as usize] = Some(Quat::from_rotation_x(swing - elbow) * turn);
            turns[hand as usize] = turns[lower as usize];
        }
        (2.0 * self.phase).cos() * 0.03 * reach - reach * 0.05
    }

    /// How much the avatar is on its hands and feet, and how far it sits there.
    pub fn crouch(&self) -> [f32; 2] {
        [self.fours, self.sitting]
    }

    /// Where a hand or a foot of somebody on all fours is in its step: how far it swings, in radians, and how far it lifts, as a
    /// share of the limb. Opposite limbs step together.
    pub fn paw(&self, is_first: bool) -> [f32; 2] {
        let phase = self.phase + if is_first { 0.0 } else { PI };
        let reach = (0.3 * self.speed.sqrt()).min(0.7) * (1.0 - self.sitting);
        [reach * phase.sin(), reach * 0.3 * phase.cos().max(0.0)]
    }

    pub fn breath(&self) -> f32 {
        (self.time * 1.7).sin() * 0.02
    }

    /// Turns the legs away from the rest pose.
    pub fn legs(&self, turns: &mut Turns) {
        let [reach, bend] = self.stride();
        let legs = [(LeftUpperLeg, LeftLowerLeg, LeftFoot, 0.0, 1.0), (RightUpperLeg, RightLowerLeg, RightFoot, PI, 0.4)];
        for (upper, lower, foot, offset, tuck) in legs {
            let phase = self.phase + offset;
            let thigh = -reach * phase.sin() - self.air * 0.7 * tuck;
            let knee = bend * phase.cos().max(0.0).powf(1.5) + self.air * 1.2 * tuck;
            turns[upper as usize] = Some(Quat::from_rotation_x(thigh));
            turns[lower as usize] = Some(Quat::from_rotation_x(thigh + knee));
            turns[foot as usize] = Some(Quat::from_rotation_x((thigh + knee) * 0.5));
        }
    }

    /// How far thighs swing and knees bend.
    fn stride(&self) -> [f32; 2] {
        let ground = 1.0 - self.air;
        [(0.42 * self.speed.sqrt()).min(1.1) * ground, (0.72 * self.speed.sqrt()).min(1.8) * ground]
    }
}
