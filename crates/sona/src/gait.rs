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
    pub airborne: bool,
}

/// Where the avatar is in its breath and its step. Changes of stance blend in.
#[derive(Default)]
pub struct Gait {
    time: f32,
    phase: f32,
    speed: f32,
    air: f32,
}

impl Gait {
    pub fn advance(&mut self, stance: Stance, dt: f32) {
        let ease = 1.0 - (-dt * 10.0).exp();
        self.speed += (stance.speed - self.speed) * ease;
        self.air += (if stance.airborne { 1.0 } else { 0.0 } - self.air) * ease;
        self.time += dt;
        // Steps get longer as well as quicker, so their rate grows slower than the speed.
        self.phase += 5.0 * self.speed.sqrt() * dt;
    }

    /// Turns the bones away from the rest pose. `arms` are the directions of the left and the right arm at rest.
    /// Returns how far the hips move up, as a share of their height.
    pub fn pose(&self, arms: [Option<Vec3>; 2], turns: &mut Turns) -> f32 {
        let [reach, bend] = self.stride();
        let elbow = (0.2 + 0.36 * self.speed).min(1.6);
        let breath = (self.time * 1.7).sin() * 0.02;

        turns[Spine as usize] = Some(Quat::from_rotation_x(bend * 0.12));
        turns[Chest as usize] = Some(Quat::from_rotation_x(bend * 0.12 + breath));
        turns[Head as usize] = Some(Quat::from_rotation_y((self.time * 0.4).sin() * 0.08));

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
        (2.0 * self.phase).cos() * 0.02 * reach - reach * 0.05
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
