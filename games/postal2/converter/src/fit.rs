//! Fits an avatar into the rest pose of a game skeleton, limb by limb.
//!
//! The game's animations carry the bone positions of its own characters, so the avatar's joints have to sit where
//! theirs do. Every limb is turned and stretched along its length to reach from joint to joint. All of this happens in
//! the space of the game's actor: X forward, Y right, Z up.

use glam::{Mat3, Mat4, Quat, Vec3};
use sona::model::Model;
use sona::{HUMAN_BONES, HumanBone};

use crate::skeletal::Skeleton;
use HumanBone::*;

pub struct Fit {
    /// For every bone of the avatar, what takes the vertices of the model to the game's rest pose.
    pub matrices: Vec<Mat4>,
    /// For every bone of the avatar, the bone of the game that moves it.
    pub bones: Vec<usize>,
    /// Height of the fitted avatar relative to the model, in game units per metre.
    pub tallness: f32,
}

/// Takes the engine's space to the space of the game's actor.
pub fn to_actor() -> Mat4 {
    Mat4::from_mat3(Mat3::from_cols(-Vec3::Y, Vec3::Z, Vec3::X))
}

/// Limbs that are stretched, with the joints they may reach to. The first one that both skeletons have counts.
const LIMBS: [(HumanBone, &[HumanBone]); 17] = [
    (Hips, &[Spine, Chest]),
    (Spine, &[Chest, UpperChest, Neck, Head]),
    (Chest, &[UpperChest, Neck, Head]),
    (UpperChest, &[Neck, Head]),
    (Neck, &[Head]),
    (LeftShoulder, &[LeftUpperArm]),
    (RightShoulder, &[RightUpperArm]),
    (LeftUpperArm, &[LeftLowerArm]),
    (RightUpperArm, &[RightLowerArm]),
    (LeftLowerArm, &[LeftHand]),
    (RightLowerArm, &[RightHand]),
    (LeftHand, &[LeftMiddleProximal, LeftIndexProximal, LeftRingProximal, LeftLittleProximal]),
    (RightHand, &[RightMiddleProximal, RightIndexProximal, RightRingProximal, RightLittleProximal]),
    (LeftUpperLeg, &[LeftLowerLeg]),
    (RightUpperLeg, &[RightLowerLeg]),
    (LeftLowerLeg, &[LeftFoot]),
    (RightLowerLeg, &[RightFoot]),
];

const STRETCH: std::ops::RangeInclusive<f32> = 0.4..=4.0;

type Joints = [Option<Vec3>; HUMAN_BONES];

impl Fit {
    /// The limbs become as thick as the torso asks for, but at most `thickest`, in game units per metre.
    pub fn new(model: &Model, skeleton: &Skeleton, thickest: f32) -> Self {
        let place = skeleton.place.matrix();
        let mut own: Joints = model.human.0.map(|bone| Some(at(to_actor() * model.bones[bone?].rest)));
        let mut theirs: Joints = [None; HUMAN_BONES];
        let mut game_bone = [0; HUMAN_BONES];
        for (i, bone) in skeleton.bones.iter().enumerate() {
            // Toes follow the foot. The Dude's shoes would pull those of a small foot too far out and into the ground.
            if let Some(human) = human_bone(&bone.name).filter(|bone| !matches!(bone, LeftToes | RightToes)) {
                theirs[human as usize] = Some(at(place * bone.rest));
                game_bone[human as usize] = i;
            }
        }
        // Only joints that both have can be matched.
        for (own, theirs) in own.iter_mut().zip(&mut theirs) {
            if own.is_none() || theirs.is_none() {
                (*own, *theirs) = (None, None);
            }
        }

        let length =
            |joints: &Joints, from: HumanBone, to: HumanBone| Some(joints[from as usize]?.distance(joints[to as usize]?));
        let limb = |bone: HumanBone| {
            let (_, ends) = LIMBS.iter().find(|(limb, _)| *limb == bone)?;
            own[bone as usize].and(ends.iter().copied().find(|end| own[*end as usize].is_some()))
        };
        // The torso tells how large the avatar should be. Heads and legs differ too much between avatars.
        let torso = [(Hips, Neck), (Hips, Head), (LeftUpperArm, LeftHand)];
        let ratio = |(from, to)| Some(length(&theirs, from, to)? / length(&own, from, to).filter(|length| *length > 0.01)?);
        let scale = torso.into_iter().find_map(ratio).unwrap_or(1.0).min(thickest);
        // The game's skeletons end with toes on the ground, and avatars stand at height zero.
        let ground = skeleton.bones.iter().map(|bone| at(place * bone.rest).z).fold(f32::INFINITY, f32::min);
        let height = |bone: HumanBone| {
            let (own, theirs) = (own[bone as usize]?.z, theirs[bone as usize]?.z - ground);
            (own > 0.01 && theirs > 0.0).then(|| theirs / own)
        };
        let tallness = height(Head).unwrap_or(scale);

        let (from, to) = (directions(&own), directions(&theirs));
        let driven = |bone: HumanBone| {
            let (own_place, their_place) = own[bone as usize].zip(theirs[bone as usize])?;
            let turn = match (from[bone as usize], to[bone as usize]) {
                (Some(from), Some(to)) => to * from.inverse(),
                _ => Quat::IDENTITY,
            };
            let end = limb(bone).or_else(|| finger_end(bone).filter(|end| own[*end as usize].is_some()));
            let mut along = end.map_or(Vec3::ZERO, |end| (own[end as usize].expect("checked") - own_place).normalize_or_zero());
            let mut reach = end.and_then(|end| Some(length(&theirs, bone, end)? / (length(&own, bone, end)?.max(1e-4) * scale)));
            if matches!(bone, LeftFoot | RightFoot) {
                // Feet reach from their joints down to the ground.
                (along, reach) = (Vec3::Z, height(bone).map(|height| height / scale));
            }
            let extra = reach.map_or(0.0, |reach| reach.clamp(*STRETCH.start(), *STRETCH.end()) - 1.0);
            let stretch = Mat3::IDENTITY + Mat3::from_cols(along * along.x, along * along.y, along * along.z) * extra;
            let turned = Mat4::from_quat(turn) * Mat4::from_mat3(stretch * scale);
            Some((Mat4::from_translation(their_place) * turned * Mat4::from_translation(-own_place) * to_actor(), turn))
        };

        let fallback = HumanBone::ALL.iter().find_map(|&bone| Some((driven(bone)?, game_bone[bone as usize])));
        let fallback = fallback.unwrap_or(((Mat4::from_scale(Vec3::splat(scale)) * to_actor(), Quat::IDENTITY), 0));
        let mut swings = vec![false; model.bones.len()];
        model.springs.iter().flat_map(|spring| &spring.joints).for_each(|joint| swings[joint.bone] = true);
        let mut fit = Self { matrices: Vec::new(), bones: Vec::new(), tallness };
        let mut turns: Vec<Quat> = Vec::new();
        for (i, bone) in model.bones.iter().enumerate() {
            let human = HumanBone::ALL.iter().copied().find(|&human| model.human[human] == Some(i));
            let own = human.and_then(|human| Some((driven(human)?, game_bone[human as usize])));
            let ((mut matrix, turn), game_bone) = own.unwrap_or_else(|| {
                bone.parent.map_or(fallback, |parent| ((fit.matrices[parent], turns[parent]), fit.bones[parent]))
            });
            if swings[i] && own.is_none() {
                // Ears and tails move along with a stretched limb, but keep their own shape.
                let joint = at(bone.rest);
                let place = Mat4::from_translation(matrix.transform_point3(joint));
                let shape = Mat4::from_scale_rotation_translation(Vec3::splat(scale), turn, Vec3::ZERO) * to_actor();
                matrix = place * shape * Mat4::from_translation(-joint);
            }
            fit.matrices.push(matrix);
            fit.bones.push(game_bone);
            turns.push(turn);
        }
        fit
    }
}

/// The human bone behind a name such as `MALE01 L Hand` or `Bip01 R Finger11`.
pub fn human_bone(name: &str) -> Option<HumanBone> {
    let name = name.split_once(' ')?.1.to_lowercase();
    let Some((side, digits)) = name.split_once(" finger") else { return HumanBone::guess(name.trim_end_matches('0')) };
    let mut digits = digits.chars().filter_map(|c| c.to_digit(10));
    let (finger, joint) = (digits.next()?, digits.next().unwrap_or(0));
    let first = if side == "l" { LeftThumbMetacarpal } else { RightThumbMetacarpal };
    (finger < 5 && joint < 3).then(|| HumanBone::ALL[first as usize + (finger * 3 + joint) as usize])
}

/// The next joint of the same finger.
fn finger_end(bone: HumanBone) -> Option<HumanBone> {
    let joint = (bone as usize).checked_sub(LeftThumbMetacarpal as usize)?;
    (joint % 3 < 2).then(|| HumanBone::ALL[bone as usize + 1])
}

/// Which way arms, legs and fingers point and face. Both skeletons stand upright, so the rest of the body needs no turn.
fn directions(joints: &Joints) -> [Option<Quat>; HUMAN_BONES] {
    let mut out = [None; HUMAN_BONES];
    let joint = |bone: HumanBone| joints[bone as usize];
    let toward = |from: HumanBone, to: HumanBone| (joint(to)? - joint(from)?).try_normalize();
    let mut set = |bone: HumanBone, along: Option<Vec3>, facing: Vec3| {
        out[bone as usize] = along.and_then(|along| {
            let side = along.cross(facing).try_normalize()?;
            Some(Quat::from_mat3(&Mat3::from_cols(along, side.cross(along), side)))
        });
    };
    for [upper, lower, foot] in [[LeftUpperLeg, LeftLowerLeg, LeftFoot], [RightUpperLeg, RightLowerLeg, RightFoot]] {
        set(upper, toward(upper, lower), Vec3::X);
        set(lower, toward(lower, foot), Vec3::X);
    }
    for [shoulder, upper, lower, hand, thumb] in [
        [LeftShoulder, LeftUpperArm, LeftLowerArm, LeftHand, LeftThumbMetacarpal],
        [RightShoulder, RightUpperArm, RightLowerArm, RightHand, RightThumbMetacarpal],
    ] {
        let knuckle = |finger: usize| HumanBone::ALL[thumb as usize + finger * 3];
        let knuckles: Vec<Vec3> = (1..5).filter_map(|finger| joint(knuckle(finger))).collect();
        // From the little finger to the index finger, which is forward for a hanging or an outstretched arm.
        let across = match knuckles[..] {
            [first, .., last] => (first - last).normalize_or(Vec3::X),
            _ => Vec3::X,
        };
        let along = [2, 1, 3, 4].into_iter().find_map(|finger| toward(hand, knuckle(finger))).or_else(|| toward(lower, hand));
        let bend = toward(upper, lower).zip(toward(lower, hand)).map(|(upper, lower)| lower - upper * lower.dot(upper));
        let elbow = bend.filter(|bend| bend.length() > 0.25).unwrap_or(across);
        set(shoulder, toward(shoulder, upper), Vec3::X);
        set(upper, toward(upper, lower), elbow);
        set(lower, toward(lower, hand), elbow);
        set(hand, along, across);
        for finger in 0..5 {
            let facing = if finger == 0 { along.unwrap_or(Vec3::X).cross(across) } else { across };
            let mut last = along;
            for bone in (0..3).map(|i| HumanBone::ALL[knuckle(finger) as usize + i]) {
                last = finger_end(bone).and_then(|end| toward(bone, end)).or(last);
                set(bone, last, facing);
            }
        }
    }
    out
}

fn at(matrix: Mat4) -> Vec3 {
    matrix.w_axis.truncate()
}
