//! Carries a pose from a game's skeleton to the avatar's skeleton.

use glam::{Mat3, Mat4, Quat, Vec3, Vec3Swizzles};

use crate::gait::Gait;
use crate::human::{HUMAN_BONES, HumanBone};
use crate::model::Model;
use HumanBone::*;

/// How a game measures space, relative to the engine (metres, Y up, facing +Z, right-handed).
#[derive(Clone, Copy, Debug)]
pub struct Basis {
    /// Columns are the game's X, Y and Z axes seen from the engine. A mirrored basis is fine.
    pub axes: Mat3,
    pub meters_per_unit: f32,
}

impl Basis {
    pub const ENGINE: Self = Self { axes: Mat3::IDENTITY, meters_per_unit: 1.0 };

    pub fn import(&self, game: Mat4) -> Mat4 {
        let turned = self.axes * Mat3::from_mat4(game) * self.axes.transpose();
        Mat4::from_mat3_translation(turned, self.axes * game.w_axis.truncate() * self.meters_per_unit)
    }

    pub fn export(&self, engine: Mat4) -> Mat4 {
        let turned = self.axes.transpose() * Mat3::from_mat4(engine) * self.axes;
        Mat4::from_mat3_translation(turned, self.axes.transpose() * engine.w_axis.truncate() / self.meters_per_unit)
    }

    /// Takes points from engine space to the game's space.
    pub fn exporter(&self) -> Mat4 {
        Mat4::from_mat3(self.axes.transpose() * (1.0 / self.meters_per_unit))
    }
}

/// The skeleton of a game's character in its rest pose, standing upright.
pub struct Rig {
    pub basis: Basis,
    /// Puts the avatar's joints where the game's are, instead of keeping the avatar's proportions.
    pub follow_joints: bool,
    rest: [Option<(Quat, Vec3)>; HUMAN_BONES],
}

/// Model-space matrices in the game's own space. Bones the rig does not have are ignored.
pub type Pose = [Mat4; HUMAN_BONES];

impl Rig {
    /// `rest` has a matrix for every bone the game animates. Rigs without elbows must rest with hanging arms.
    pub fn new(basis: Basis, rest: &[Option<Mat4>; HUMAN_BONES]) -> Self {
        Self { basis, follow_joints: false, rest: rest.map(|bone| bone.map(|bone| turn_and_place(basis.import(bone)))) }
    }

    fn turn(&self, pose: &Pose, bone: HumanBone) -> Option<Quat> {
        let (rest, _) = self.rest[bone as usize]?;
        Some(turn_and_place(self.basis.import(pose[bone as usize])).0 * rest.inverse())
    }

    fn direction(&self, from: HumanBone, to: HumanBone) -> Option<Vec3> {
        (self.rest[to as usize]?.1 - self.rest[from as usize]?.1).try_normalize()
    }
}

/// What a rig needs to drive one particular avatar.
pub struct Retarget {
    /// The avatar's rest rotation of every human bone, after its arms and legs were lined up with the rig's.
    aligned: [Quat; HUMAN_BONES],
    /// Where the avatar's hips are when it stands like that.
    hips: Option<Vec3>,
    /// Hip height of the avatar divided by the hip height of the rig.
    stride: f32,
    /// Total height of the rig divided by the total height of the avatar.
    pub fit: f32,
    /// Size of the avatar when joints follow the game: its torso is as long as the rig's. Heads and legs differ too much
    /// between avatars to tell how large the rest should be.
    size: f32,
    /// Size of every bone when joints follow the game. Limbs stretch along their length until they reach the next joint.
    sizes: [Mat3; HUMAN_BONES],
}

/// How far each human bone turned from the rig's rest pose. None for bones that nothing drives.
pub type Turns = [Option<Quat>; HUMAN_BONES];

/// Chains of bones that reach from joint to joint.
const LIMBS: [&[HumanBone]; 5] = [
    &[Hips, Spine, Chest, UpperChest, Neck, Head],
    &[LeftUpperArm, LeftLowerArm, LeftHand],
    &[RightUpperArm, RightLowerArm, RightHand],
    &[LeftUpperLeg, LeftLowerLeg, LeftFoot],
    &[RightUpperLeg, RightLowerLeg, RightFoot],
];

impl Retarget {
    pub fn new(rig: &Rig, model: &Model) -> Self {
        let rest = |bone: HumanBone| model.human[bone].map(|i| turn_and_place(model.bones[i].rest));
        let mut aligned = [Quat::IDENTITY; HUMAN_BONES];
        for &bone in HumanBone::ALL {
            aligned[bone as usize] = rest(bone).map_or(Quat::IDENTITY, |(turn, _)| turn);
        }
        let straight = |from: HumanBone, to: HumanBone, otherwise: Option<Vec3>| {
            let avatar = (rest(to)?.1 - rest(from)?.1).try_normalize()?;
            Some(Quat::from_rotation_arc(avatar, rig.direction(from, to).or(otherwise)?))
        };
        for (upper, lower, hand, fingers) in [
            (LeftUpperArm, LeftLowerArm, LeftHand, LeftThumbMetacarpal as usize..=LeftLittleDistal as usize),
            (RightUpperArm, RightLowerArm, RightHand, RightThumbMetacarpal as usize..=RightLittleDistal as usize),
        ] {
            let hanging = rig.rest[lower as usize].is_none().then_some(Vec3::NEG_Y);
            let upper_turn = straight(upper, lower, hanging).unwrap_or(Quat::IDENTITY);
            let lower_turn = straight(lower, hand, hanging).unwrap_or(upper_turn);
            aligned[upper as usize] = upper_turn * aligned[upper as usize];
            for bone in [lower as usize, hand as usize].into_iter().chain(fingers) {
                aligned[bone] = lower_turn * aligned[bone];
            }
        }
        // Feet stay flat, and the hips move so that both stay on the ground.
        let mut hips = rest(Hips).map(|(_, place)| place);
        for [upper, lower, foot] in [[LeftUpperLeg, LeftLowerLeg, LeftFoot], [RightUpperLeg, RightLowerLeg, RightFoot]] {
            for (from, to) in [(upper, lower), (lower, foot)] {
                let Some(turn) = straight(from, to, None) else { continue };
                aligned[from as usize] = turn * aligned[from as usize];
                if let (Some(hips), Some((_, from)), Some((_, to))) = (&mut hips, rest(from), rest(to)) {
                    hips.y += ((to - from).y - (turn * (to - from)).y) / 2.0;
                }
            }
        }
        let ratio = |bone: HumanBone| {
            let (avatar, game) = (rest(bone)?.1.y, rig.rest[bone as usize]?.1.y);
            (avatar > 0.01 && game > 0.01).then(|| avatar / game)
        };
        let stride = ratio(Hips).unwrap_or(1.0);
        let fit = 1.0 / ratio(Head).unwrap_or(stride);

        let own_torso = rest(Hips).zip(rest(Neck)).map(|((_, hips), (_, neck))| hips.distance(neck));
        let game_torso = rig.rest[Hips as usize].zip(rig.rest[Neck as usize]).map(|((_, hips), (_, neck))| hips.distance(neck));
        let size = own_torso.zip(game_torso).filter(|(own, _)| *own > 0.01).map_or(fit, |(own, game)| game / own);

        // Keeps only the part of a direction that lies along `axis`.
        let along_axis = |axis: Vec3| Mat3::from_cols(axis * axis.x, axis * axis.y, axis * axis.z);
        let mut sizes = [Mat3::from_diagonal(Vec3::splat(size)); HUMAN_BONES];
        for limb in LIMBS {
            let joints: Vec<_> = limb.iter().filter_map(|&bone| Some((bone, rest(bone)?, rig.rest[bone as usize]?.1))).collect();
            for pair in joints.windows(2) {
                let [(bone, (turn, from), game_from), (_, (_, to), game_to)] = [pair[0], pair[1]];
                let along = turn.inverse() * (to - from);
                if let Some(axis) = along.try_normalize() {
                    let stretch = game_from.distance(game_to) / along.length();
                    sizes[bone as usize] += along_axis(axis) * (stretch - size);
                }
            }
        }
        // Feet reach from their joints down to the ground, and toes go with them.
        for (foot, toes) in [(LeftFoot, LeftToes), (RightFoot, RightToes)] {
            let Some(height) = ratio(foot) else { continue };
            for bone in [foot, toes] {
                let up = rest(bone).map_or(Vec3::ZERO, |(turn, _)| turn.inverse() * Vec3::Y);
                sizes[bone as usize] += along_axis(up) * (1.0 / height - size);
            }
        }
        Self { aligned, hips, stride, fit, size, sizes }
    }

    /// Computes the model-space matrix of every bone. Without a pose the avatar moves by its own gait.
    pub fn apply(&self, rig: &Rig, model: &Model, pose: Option<&Pose>, gait: &Gait, globals: &mut Vec<Mat4>) -> Turns {
        let mut turns: Turns = [None; HUMAN_BONES];
        let hips = match pose {
            Some(pose) => {
                HumanBone::ALL.iter().for_each(|&bone| turns[bone as usize] = rig.turn(pose, bone));
                fold_blocky_limbs(rig, &mut turns);
                let hips = rig.rest[Hips as usize].zip(self.hips).map(|((_, rest), hips)| {
                    let place = rig.basis.import(pose[Hips as usize]).w_axis.truncate();
                    if rig.follow_joints { place } else { hips + (place - rest) * self.stride }
                });
                if [LeftUpperLeg, RightUpperLeg].iter().all(|&leg| rig.rest[leg as usize].is_none()) {
                    self.walk_below(rig, model, gait, hips, &mut turns);
                }
                hips
            }
            None => {
                let rest = |bone: HumanBone| model.human[bone].map(|i| turn_and_place(model.bones[i].rest));
                let arms = [(LeftUpperArm, LeftLowerArm), (RightUpperArm, RightLowerArm)];
                let arms = arms.map(|(upper, lower)| (rest(lower)?.1 - rest(upper)?.1).try_normalize());
                let lift = gait.pose(arms, &mut turns);
                // The gait starts from the avatar's own rest pose, not from the rig's.
                for &bone in HumanBone::ALL {
                    if let (Some(turn), Some((rest, _))) = (&mut turns[bone as usize], rest(bone)) {
                        *turn = *turn * rest * self.aligned[bone as usize].inverse();
                    }
                }
                rest(Hips).map(|(_, hips)| hips + Vec3::Y * hips.y * lift)
            }
        };

        let followed = pose.filter(|_| rig.follow_joints);
        let mut driven = vec![None; model.bones.len()];
        for &bone in HumanBone::ALL {
            if let (Some(turn), Some(i)) = (turns[bone as usize], model.human[bone]) {
                let place = match followed {
                    // The toes of a boot can be too far out for a small foot.
                    Some(pose) if !matches!(bone, Hips | LeftToes | RightToes) && rig.rest[bone as usize].is_some() => {
                        Some(rig.basis.import(pose[bone as usize]).w_axis.truncate())
                    }
                    _ => hips.filter(|_| bone == Hips),
                };
                let size = followed.map_or(Mat3::IDENTITY, |_| self.sizes[bone as usize]);
                driven[i] = Some((turn * self.aligned[bone as usize], place, size));
            }
        }
        // Ears and tails move along with a stretched limb, but keep their own shape.
        let mut springy = vec![false; model.bones.len()];
        if followed.is_some() {
            model.springs.iter().flat_map(|spring| &spring.joints).for_each(|joint| springy[joint.bone] = true);
        }
        let mut turned = vec![Quat::IDENTITY; model.bones.len()];
        globals.clear();
        for (i, bone) in model.bones.iter().enumerate() {
            let parent = bone.parent.map_or(Mat4::IDENTITY, |parent| globals[parent]);
            let mut global = parent * bone.local.matrix();
            let (scale, rest, _) = bone.rest.to_scale_rotation_translation();
            turned[i] = bone.parent.map_or(Quat::IDENTITY, |parent| turned[parent]);
            let shaped = springy[i].then(|| (turned[i] * rest, None, Mat3::from_diagonal(Vec3::splat(self.size))));
            if let Some((turn, place, size)) = driven[i].or(shaped) {
                turned[i] = turn * rest.inverse();
                let place = place.unwrap_or(global.w_axis.truncate());
                global = Mat4::from_rotation_translation(turn, place) * Mat4::from_mat3(size) * Mat4::from_scale(scale);
            }
            globals.push(global);
        }
        turns
    }

    /// Legs that the game's character does not have walk by themselves. Their knees bend as far as the body is low.
    fn walk_below(&self, rig: &Rig, model: &Model, gait: &Gait, hips: Option<Vec3>, turns: &mut Turns) {
        let rest = |bone: HumanBone| model.human[bone].map(|i| model.bones[i].rest.w_axis.truncate());
        let (Some(hips), Some(own_hips), Some(body)) = (hips, rest(Hips), turns[Hips as usize]) else { return };
        let size = if rig.follow_joints { self.size } else { 1.0 };
        gait.legs(turns);
        for leg in [[LeftUpperLeg, LeftLowerLeg, LeftFoot], [RightUpperLeg, RightLowerLeg, RightFoot]] {
            let [Some(hip), Some(knee), Some(ankle)] = leg.map(rest) else { continue };
            if (body * Vec3::Y).y < 0.5 {
                // Who lies does not walk.
                leg.iter().for_each(|&bone| turns[bone as usize] = Some(body));
                continue;
            }
            // Seen from the side, since knees bend only forwards. A leg at rest can lean, and that counts, too.
            let side = |from: Vec3, to: Vec3| (from.yz().distance(to.yz()), (to.z - from.z).atan2(from.y - to.y));
            let ((thigh, thigh_leans), (shin, shin_leans)) = (side(hip, knee), side(knee, ankle));
            let height = hips.y / size + hip.y - own_hips.y - ankle.y;
            let reach = height.clamp((thigh - shin).abs() + 0.01, thigh + shin);
            let angle =
                |near: f32, far: f32| ((near * near + reach * reach - far * far) / (2.0 * near * reach)).clamp(-1.0, 1.0).acos();
            let bends = [thigh_leans - angle(thigh, shin), shin_leans + angle(shin, thigh), 0.0];
            let front = body * Vec3::Z;
            let heading = Quat::from_rotation_y(front.x.atan2(front.z));
            for (bone, bend) in leg.into_iter().zip(bends) {
                turns[bone as usize] = turns[bone as usize].map(|step| heading * Quat::from_rotation_x(bend) * step);
            }
        }
    }

    /// Where a bone of the avatar is and how far it turned from the rig's rest pose, in engine space.
    pub fn locate(&self, model: &Model, globals: &[Mat4], turns: &Turns, bone: HumanBone) -> Option<Mat4> {
        let (turn, place) = turn_and_place(globals[model.human[bone]?]);
        let turn = turns[bone as usize].unwrap_or(turn * self.aligned[bone as usize].inverse());
        Some(Mat4::from_rotation_translation(turn, place))
    }
}

/// Characters made of boxes have no elbows or knees, so their limbs bend with the swing instead.
fn fold_blocky_limbs(rig: &Rig, turns: &mut Turns) {
    for (upper, lower, end, is_leg) in [
        (LeftUpperLeg, LeftLowerLeg, LeftFoot, true),
        (RightUpperLeg, RightLowerLeg, RightFoot, true),
        (LeftUpperArm, LeftLowerArm, LeftHand, false),
        (RightUpperArm, RightLowerArm, RightHand, false),
    ] {
        let (Some(turn), None) = (turns[upper as usize], rig.rest[lower as usize]) else { continue };
        let down = turn * Vec3::NEG_Y;
        let swing = down.z.atan2(-down.y);
        let fold = if is_leg { (-swing).max(0.0) * 0.9 + swing.max(0.0) * 0.35 } else { -0.15 - swing.abs() * 0.35 };
        turns[lower as usize] = Some(turn * Quat::from_rotation_x(fold));
        turns[end as usize] = turns[lower as usize];
    }
}

fn turn_and_place(matrix: Mat4) -> (Quat, Vec3) {
    let (_, turn, place) = matrix.to_scale_rotation_translation();
    (turn, place)
}
