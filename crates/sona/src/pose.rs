//! Carries a pose from a game's skeleton to the avatar's skeleton.

use std::f32::consts::{PI, TAU};
use std::ops::RangeInclusive;

use glam::{Mat3, Mat4, Quat, Vec3, Vec3Swizzles};

use crate::gait::Gait;
use crate::human::{HUMAN_BONES, HumanBone};
use crate::model::Model;
use crate::strike::Struck;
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
    /// Hands that follow keep their own shape and are only as long as the game's. Paws look crushed on the joints of fingers.
    pub own_hands: bool,
    rest: [Option<(Quat, Vec3)>; HUMAN_BONES],
}

/// Model-space matrices in the game's own space. Bones the rig does not have are ignored. Those that are not finite move by
/// themselves for now, as they do without a pose.
pub type Pose = [Mat4; HUMAN_BONES];

impl Rig {
    /// `rest` has a matrix for every bone the game animates. Rigs without elbows must rest with hanging arms.
    pub fn new(basis: Basis, rest: &[Option<Mat4>; HUMAN_BONES]) -> Self {
        Self {
            basis,
            follow_joints: false,
            own_hands: false,
            rest: rest.map(|bone| bone.map(|bone| turn_and_place(basis.import(bone)))),
        }
    }

    fn turn(&self, pose: &Pose, bone: HumanBone) -> Option<Quat> {
        let (rest, _) = self.rest[bone as usize].filter(|_| pose[bone as usize].is_finite())?;
        Some(turn_and_place(self.basis.import(pose[bone as usize])).0 * rest.inverse())
    }

    fn has(&self, bone: HumanBone) -> bool {
        self.rest[bone as usize].is_some()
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
const FINGERS: [&[HumanBone]; 10] = [
    &[LeftHand, LeftMiddleProximal, LeftMiddleIntermediate, LeftMiddleDistal],
    &[RightHand, RightMiddleProximal, RightMiddleIntermediate, RightMiddleDistal],
    &[LeftThumbMetacarpal, LeftThumbProximal, LeftThumbDistal],
    &[LeftIndexProximal, LeftIndexIntermediate, LeftIndexDistal],
    &[LeftRingProximal, LeftRingIntermediate, LeftRingDistal],
    &[LeftLittleProximal, LeftLittleIntermediate, LeftLittleDistal],
    &[RightThumbMetacarpal, RightThumbProximal, RightThumbDistal],
    &[RightIndexProximal, RightIndexIntermediate, RightIndexDistal],
    &[RightRingProximal, RightRingIntermediate, RightRingDistal],
    &[RightLittleProximal, RightLittleIntermediate, RightLittleDistal],
];
/// Each hand with its knuckles, the middle one first and the outermost ones last, and all of its fingers.
const HANDS: [(HumanBone, [HumanBone; 4], RangeInclusive<usize>); 2] = [
    (
        LeftHand,
        [LeftMiddleProximal, LeftIndexProximal, LeftRingProximal, LeftLittleProximal],
        LeftThumbMetacarpal as usize..=LeftLittleDistal as usize,
    ),
    (
        RightHand,
        [RightMiddleProximal, RightIndexProximal, RightRingProximal, RightLittleProximal],
        RightThumbMetacarpal as usize..=RightLittleDistal as usize,
    ),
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
        if rig.own_hands {
            let places = |bone: HumanBone| Some((rest(bone)?.1, rig.rest[bone as usize]?.1));
            for (hand, [middle, index, ring, little], fingers) in HANDS {
                let across = places(index).zip(places(little).or(places(ring)));
                let Some(((wrist, knuckle), (from, to))) = places(hand).zip(places(middle)).zip(across) else { continue };
                // How the palm lies, from the way of the fingers and the row of the knuckles.
                let palm = |wrist: Vec3, knuckle: Vec3, from: Vec3, to: Vec3| {
                    let along = (knuckle - wrist).try_normalize()?;
                    let out = along.cross(to - from).try_normalize()?;
                    Some(Quat::from_mat3(&Mat3::from_cols(along, out.cross(along), out)))
                };
                let own = palm(wrist.0, knuckle.0, from.0, to.0);
                let Some((own, game)) = own.zip(palm(wrist.1, knuckle.1, from.1, to.1)) else { continue };
                let palm = game * own.inverse();
                for bone in [hand as usize].into_iter().chain(fingers.clone()) {
                    aligned[bone] = palm * rest(HumanBone::ALL[bone]).map_or(Quat::IDENTITY, |(turn, _)| turn);
                }
                for finger in FINGERS.iter().map(|chain| chain.strip_prefix(&[hand]).unwrap_or(chain)) {
                    let mut turn = Quat::IDENTITY;
                    for (i, &bone) in finger.iter().enumerate().filter(|(_, bone)| fingers.contains(&(**bone as usize))) {
                        let ways = finger.get(i + 1).and_then(|&next| places(bone).zip(places(next)));
                        let ways = ways.and_then(|(from, to)| {
                            Some(((palm * (to.0 - from.0)).try_normalize()?, (to.1 - from.1).try_normalize()?))
                        });
                        // The last joint of a finger goes on as the one before.
                        turn = ways.map_or(turn, |(own, game)| Quat::from_rotation_arc(own, game));
                        aligned[bone as usize] = turn * aligned[bone as usize];
                    }
                }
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
        // Hands are as large as the game's. Within limits, or they would not fit the arms.
        let mut widths = [size; HUMAN_BONES];
        for ((hand, knuckles, fingers), chain) in HANDS.into_iter().zip(FINGERS) {
            // Only the palm counts when the fingers go where the game's do.
            let chain = if rig.own_hands { chain } else { &chain[..2] };
            let length = |joints: &[HumanBone]| {
                let both = joints.iter().filter_map(|&bone| Some((rest(bone)?.1, rig.rest[bone as usize]?.1)));
                let both: Vec<_> = both.collect();
                let steps = both.windows(2).map(|pair| (pair[0].0.distance(pair[1].0), pair[0].1.distance(pair[1].1)));
                let (own, game) = steps.fold((0.0, 0.0), |sum, step| (sum.0 + step.0, sum.1 + step.1));
                (own > 0.001 && game > 0.001).then(|| game / own)
            };
            let width = length(chain).or_else(|| length(&[hand, knuckles[1]])).unwrap_or(size).clamp(size * 0.6, size * 1.5);
            widths[hand as usize] = width;
            widths[fingers].fill(width);
        }
        let mut sizes = widths.map(|width| Mat3::from_diagonal(Vec3::splat(width)));
        let fingers = FINGERS.iter().filter(|_| !rig.own_hands);
        for limb in LIMBS.iter().chain(fingers) {
            let joints: Vec<_> = limb.iter().filter_map(|&bone| Some((bone, rest(bone)?, rig.rest[bone as usize]?.1))).collect();
            for pair in joints.windows(2) {
                let [(bone, (turn, from), game_from), (_, (_, to), game_to)] = [pair[0], pair[1]];
                let along = turn.inverse() * (to - from);
                if let Some(axis) = along.try_normalize() {
                    let stretch = game_from.distance(game_to) / along.length();
                    sizes[bone as usize] += along_axis(axis) * (stretch - widths[bone as usize]);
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

    /// The size of the head, which stretched limbs do not change.
    pub fn head_size(&self, rig: &Rig) -> f32 {
        if rig.follow_joints { self.size } else { 1.0 }
    }

    /// Computes the model-space matrix of every bone. Without a pose the avatar moves by its own gait.
    /// Somebody who has `struck` a pose holds it.
    pub fn apply(
        &self,
        rig: &Rig,
        model: &Model,
        pose: Option<&Pose>,
        gait: &Gait,
        struck: Option<&Struck>,
        globals: &mut Vec<Mat4>,
    ) -> Turns {
        let pose = pose.filter(|_| struck.is_none());
        let (own, own_hips) = match pose {
            _ if let Some(struck) = struck => (self.count_from_rig(model, struck.turns), Some(struck.hips)),
            Some(pose) if HumanBone::ALL.iter().all(|&bone| !rig.has(bone) || pose[bone as usize].is_finite()) => {
                ([None; HUMAN_BONES], None)
            }
            _ => self.move_by_itself(model, gait),
        };
        let mut turns = own;
        let mut hips = own_hips;
        if let Some(pose) = pose {
            HumanBone::ALL.iter().for_each(|&bone| turns[bone as usize] = rig.turn(pose, bone));
            fold_blocky_limbs(rig, &mut turns);
            turn_forearms(rig, &mut turns);
            turns.iter_mut().zip(own).for_each(|(turn, own)| *turn = turn.or(own));
            if pose[Hips as usize].is_finite() {
                hips = rig.rest[Hips as usize].zip(self.hips).map(|((_, rest), hips)| {
                    let place = rig.basis.import(pose[Hips as usize]).w_axis.truncate();
                    if rig.follow_joints { place } else { hips + (place - rest) * self.stride }
                });
            }
            if [LeftUpperLeg, RightUpperLeg].iter().all(|&leg| !rig.has(leg)) {
                self.walk_below(rig, model, gait, hips, &mut turns);
            }
        }

        let followed = pose.filter(|_| rig.follow_joints);
        let mut driven = vec![None; model.bones.len()];
        for &bone in HumanBone::ALL {
            if let (Some(turn), Some(i)) = (turns[bone as usize], model.human[bone]) {
                let place = match followed {
                    // The toes of a boot can be too far out for a small foot, and every face has its eyes somewhere else.
                    Some(pose)
                        if !matches!(bone, Hips | LeftToes | RightToes | LeftEye | RightEye | Jaw)
                            && !(rig.own_hands && bone as usize >= LeftThumbMetacarpal as usize)
                            && rig.has(bone)
                            && pose[bone as usize].is_finite() =>
                    {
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

    /// How every bone turns while nothing drives it, and where the hips are then.
    fn move_by_itself(&self, model: &Model, gait: &Gait) -> (Turns, Option<Vec3>) {
        let mut turns: Turns = [None; HUMAN_BONES];
        let rest = |bone: HumanBone| model.human[bone].map(|i| turn_and_place(model.bones[i].rest));
        let arms = [(LeftUpperArm, LeftLowerArm), (RightUpperArm, RightLowerArm)];
        let arms = arms.map(|(upper, lower)| (rest(lower)?.1 - rest(upper)?.1).try_normalize());
        let lift = gait.pose(arms, &mut turns);
        let mut hips = rest(Hips).map(|(_, hips)| hips + Vec3::Y * hips.y * lift);
        let [fours, sitting] = gait.crouch();
        if fours > 0.01
            && let Some((crouched, place)) = crouch(model, gait, sitting)
        {
            for (turn, crouched) in turns.iter_mut().zip(crouched) {
                *turn = match (*turn, crouched) {
                    (None, None) => None,
                    (turn, crouched) => Some(turn.unwrap_or(Quat::IDENTITY).slerp(crouched.unwrap_or(Quat::IDENTITY), fours)),
                };
            }
            hips = hips.map(|hips| hips.lerp(place, fours));
        }
        (self.count_from_rig(model, turns), hips)
    }

    /// Takes turns that start from the avatar's own rest pose instead of the rig's.
    fn count_from_rig(&self, model: &Model, mut turns: Turns) -> Turns {
        for &bone in HumanBone::ALL {
            if let (Some(turn), Some(i)) = (&mut turns[bone as usize], model.human[bone]) {
                *turn = *turn * turn_and_place(model.bones[i].rest).0 * self.aligned[bone as usize].inverse();
            }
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
            let bends = [thigh_leans - corner(thigh, shin, reach), shin_leans + corner(shin, thigh, reach), 0.0];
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

/// Forearms turn along with the hands. A game leaves that to bones of its own, and without them the wrist would be wrung like a
/// towel. The elbow and the wrist take half of it each.
fn turn_forearms(rig: &Rig, turns: &mut Turns) {
    for (lower, hand) in [(LeftLowerArm, LeftHand), (RightLowerArm, RightHand)] {
        let (Some(arm), Some(end), Some(along)) = (turns[lower as usize], turns[hand as usize], rig.direction(lower, hand))
        else {
            continue;
        };
        let (axis, bend) = (arm * along, end * arm.inverse());
        let twist = 2.0 * bend.xyz().dot(axis).atan2(bend.w);
        let twist = (twist + PI).rem_euclid(TAU) - PI;
        turns[lower as usize] = Some(Quat::from_axis_angle(axis, twist / 2.0) * arm);
    }
}

/// The pose of an animal: hands and feet on the ground, the back level, or sloping down to the hips of somebody who sits. How
/// level depends on how long the arms and legs are. Returns the place of the hips, too.
fn crouch(model: &Model, gait: &Gait, sitting: f32) -> Option<(Turns, Vec3)> {
    let rest = |bone: HumanBone| model.human[bone].map(|i| model.bones[i].rest.w_axis.truncate());
    let middle = |left: HumanBone, right: HumanBone| Some((rest(left)? + rest(right)?) / 2.0);
    let (hips, leg, shoulder) = (rest(Hips)?, middle(LeftUpperLeg, RightUpperLeg)?, middle(LeftUpperArm, RightUpperArm)?);
    let [knee, ankle] = [middle(LeftLowerLeg, RightLowerLeg)?, middle(LeftFoot, RightFoot)?];
    let (thigh, shin) = (leg.distance(knee), knee.distance(ankle));
    let (upper, lower) = (rest(LeftUpperArm)?.distance(rest(LeftLowerArm)?), rest(LeftLowerArm)?.distance(rest(LeftHand)?));
    // Palms are about as thick as ankles are high.
    let ground = ankle.y.max(0.0);
    let arm = (upper + lower) * 0.97 + ground;
    let back = shoulder - leg;
    let long = back.yz().length().max(0.01);

    // Hips that are too high for the arms come down until the back is level.
    let standing = ((thigh + shin) * 0.88 + ground).min(arm + long * 0.15);
    let low = ((thigh - shin).abs() + 0.02 + ground).max((thigh + shin) * 0.3);
    let height = standing + (low - standing) * sitting + gait.breath() * long;
    let pitch = ((arm - height) / long).clamp(-0.3, 0.9).acos() - back.z.atan2(back.y);
    let body = Quat::from_rotation_x(pitch);

    let mut turns: Turns = [None; HUMAN_BONES];
    [Hips, Spine, Chest, UpperChest].into_iter().for_each(|bone| turns[bone as usize] = Some(body));
    turns[Neck as usize] = Some(Quat::from_rotation_x(pitch * 0.45));
    turns[Head as usize] = Some(Quat::from_rotation_x(0.05 + gait.breath()));

    for (leg, is_first) in [([LeftUpperLeg, LeftLowerLeg, LeftFoot], true), ([RightUpperLeg, RightLowerLeg, RightFoot], false)] {
        let [swing, lift] = gait.paw(is_first);
        let reach = ((height - ground) * (1.0 - lift)).clamp((thigh - shin).abs() + 0.01, thigh + shin);
        let bends = [swing - corner(thigh, shin, reach), swing + corner(shin, thigh, reach), swing.min(0.0)];
        leg.into_iter().zip(bends).for_each(|(bone, bend)| turns[bone as usize] = Some(Quat::from_rotation_x(bend)));
    }
    let shoulders = height + (body * back).y;
    for (arm, side, is_first) in
        [([LeftUpperArm, LeftLowerArm, LeftHand], 1.0, false), ([RightUpperArm, RightLowerArm, RightHand], -1.0, true)]
    {
        let Some(along) = rest(arm[0]).zip(rest(arm[1])).and_then(|(from, to)| (to - from).try_normalize()) else { continue };
        let [swing, lift] = gait.paw(is_first);
        let reach = ((shoulders - ground) * (1.0 - lift)).clamp((upper - lower).abs() + 0.01, upper + lower);
        // Elbows bend backwards.
        let bends = [swing + corner(upper, lower, reach), swing - corner(lower, upper, reach)];
        let down = Quat::from_rotation_arc(along, Vec3::NEG_Y);
        for (bone, bend) in arm.into_iter().zip(bends) {
            turns[bone as usize] = Some(Quat::from_rotation_x(bend) * down);
        }
        // The palm lies on the ground, and the fingers point forwards.
        let flat = Vec3::new(along.x, 0.0, along.z).try_normalize().unwrap_or(Vec3::X * side);
        let level = Quat::from_rotation_arc(along, flat);
        turns[arm[2] as usize] = Some(Quat::from_rotation_arc(flat, Vec3::Z) * level);
    }
    let place = Vec3::new(hips.x, height, -(body * back).z / 2.0) + body * (hips - leg);
    Some((turns, place))
}

/// The angle between the side `near` of a triangle and its side `reach`, which lies opposite of the corner between the others.
fn corner(near: f32, far: f32, reach: f32) -> f32 {
    ((near * near + reach * reach - far * far) / (2.0 * near * reach)).clamp(-1.0, 1.0).acos()
}

fn turn_and_place(matrix: Mat4) -> (Quat, Vec3) {
    let (_, turn, place) = matrix.to_scale_rotation_translation();
    (turn, place)
}
