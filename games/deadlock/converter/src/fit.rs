//! Stands an avatar in a hero's rest pose and decides which bones of the hero move it.

use std::collections::HashMap;
use std::sync::Arc;

use glam::{Mat3, Mat4, Quat, Vec3};
use sona::HumanBone::{self, *};
use sona::instance::HEADS;
use sona::pose::Pose;
use sona::{Avatar, Basis, HUMAN_BONES, Instance, Rig};

use crate::Options;
use crate::hero::{Bone, human_bone};

const METERS_PER_INCH: f32 = 0.0254;
/// How far a turn of the torso spreads up and down, as a share of its length. Heroes turn at the waist, and wide clothes would
/// break there.
const SOFTNESS: f32 = 0.15;
/// Seconds between two steps of an avatar's springs.
const STEP: f32 = 1.0 / 60.0;

const SPINE: [HumanBone; 3] = [Spine, Chest, UpperChest];

/// Joints in the order they follow each other. An avatar can lack some of them.
const LIMBS: [&[HumanBone]; 5] = [
    &[Hips, Neck, Head],
    &[LeftShoulder, LeftUpperArm, LeftLowerArm, LeftHand],
    &[RightShoulder, RightUpperArm, RightLowerArm, RightHand],
    &[LeftUpperLeg, LeftLowerLeg, LeftFoot],
    &[RightUpperLeg, RightLowerLeg, RightFoot],
];
/// The first of the 15 finger joints of each hand. Thumb, index, middle, ring and little finger have three each.
const HANDS: [(HumanBone, HumanBone); 2] = [(LeftHand, LeftThumbMetacarpal), (RightHand, RightThumbMetacarpal)];

/// An avatar in the hero's rest pose.
pub struct Fitted {
    /// The skeleton of the hero, followed by new bones for what swings.
    pub bones: Vec<Bone>,
    /// Bones that hang from each other and swing, first ones first.
    pub swings: Vec<Vec<SwingJoint>>,
    /// Takes the vertices of every bone of the avatar from its own rest pose into this one.
    pub palette: Vec<Mat4>,
    /// What moves every bone of the avatar.
    pub owners: Vec<Owner>,
}

#[derive(Clone, Copy)]
pub struct SwingJoint {
    pub bone: usize,
    pub parent: Option<usize>,
    /// Share of the way back to its place that the joint moves in one step. None for the first joint, which stands still.
    pub pull: Option<f32>,
    pub drag: f32,
    pub gravity: f32,
    /// Distance from the first joint.
    pub reach: f32,
}

/// A segment of the avatar and the bones of the hero along it, which share its weight.
#[derive(Clone)]
pub struct Owner {
    from: Vec3,
    to: Vec3,
    /// Bones with the place on the segment where each is strongest, from 0 to 1.
    bones: Vec<(usize, f32)>,
    softness: f32,
}

impl Owner {
    fn one(bone: usize) -> Self {
        Self { from: Vec3::ZERO, to: Vec3::ZERO, bones: vec![(bone, 0.0)], softness: 0.0 }
    }

    /// The bones that move a vertex, with their shares. One bone can be there twice.
    pub fn shares(&self, place: Vec3) -> [(usize, f32); 4] {
        let at = self.at(place);
        let [[a, b], [c, d]] = [at - self.softness, at + self.softness].map(|at| self.around(at));
        [a, b, c, d].map(|(bone, share)| (bone, share / 2.0))
    }

    fn at(&self, place: Vec3) -> f32 {
        let along = self.to - self.from;
        (place - self.from).dot(along) / along.length_squared().max(1e-6)
    }

    /// The bones before and after a place on the segment.
    fn around(&self, at: f32) -> [(usize, f32); 2] {
        let after = self.bones.iter().position(|(_, center)| *center > at).unwrap_or(self.bones.len() - 1);
        let ((first, start), (second, end)) = (self.bones[after.saturating_sub(1)], self.bones[after]);
        let share = if end > start { ((at - start) / (end - start)).clamp(0.0, 1.0) } else { 0.0 };
        [(first, 1.0 - share), (second, share)]
    }
}

/// How Deadlock measures space.
fn basis() -> Basis {
    Basis { axes: Mat3::from_cols(Vec3::Z, Vec3::X, Vec3::Y), meters_per_unit: METERS_PER_INCH }
}

/// The hero's rest pose as the engine measures it, for a preview without a build.
pub fn rest(hero: &[Bone]) -> [Option<Mat4>; HUMAN_BONES] {
    human_rest(hero).1.map(|bone| bone.map(|bone| basis().import(bone)))
}

/// The hero's bones that stand for human ones, and where an avatar has to follow them.
fn human_rest(hero: &[Bone]) -> ([Option<usize>; HUMAN_BONES], [Option<Mat4>; HUMAN_BONES]) {
    let mut rest = [None; HUMAN_BONES];
    let mut game_bones = [None; HUMAN_BONES];
    for (i, bone) in hero.iter().enumerate() {
        if let Some(human) = human_bone(&bone.name) {
            game_bones[human as usize] = Some(i);
            // Every hero has its spine joints elsewhere and the toes in other shoes, so these stay as the avatar has them.
            let is_free = SPINE.contains(&human) || [LeftToes, RightToes].contains(&human);
            rest[human as usize] = (!is_free).then_some(bone.world);
        }
    }
    (game_bones, rest)
}

pub fn stand(avatar: &Arc<Avatar>, hero: &[Bone], options: &Options) -> Fitted {
    let model = &avatar.model;
    let (game_bones, rest) = human_rest(hero);
    let basis = basis();
    let mut rig = Rig::new(basis, &rest);
    rig.follow_joints = true;
    let rig = Arc::new(rig);
    // No time passes, so springs stay at rest.
    let stand = |pose: &Pose| -> Vec<Mat4> {
        let mut instance = Instance::new(avatar.clone(), rig.clone());
        instance.head = options.head.clamp(HEADS[0], HEADS[1]);
        instance.update(Some(pose), Mat4::IDENTITY, 0.0);
        instance.bones().iter().map(|bone| basis.exporter() * *bone).collect()
    };

    let mut pose: Pose = rest.map(|bone| bone.unwrap_or(Mat4::IDENTITY));
    turn_segments(avatar, &rest, &stand(&pose), &mut pose);
    let places = stand(&pose);
    let palette = places.iter().zip(&model.bones).map(|(place, bone)| *place * bone.rest.inverse()).collect();

    let mut fitted = Fitted { bones: hero.to_vec(), swings: Vec::new(), palette, owners: Vec::new() };
    fitted.add_swings(avatar, &places, &game_bones, options.swing);
    fitted
}

/// The engine lines up the arms. The hero's fingers rest half closed and its hands turned, so the avatar's must follow.
fn turn_segments(avatar: &Avatar, rest: &[Option<Mat4>; HUMAN_BONES], places: &[Mat4], pose: &mut Pose) {
    let human = |bone: HumanBone| Some((avatar.model.human[bone]?, rest[bone as usize]?));
    // The way from one joint to the next, in the avatar as it stands now and in the hero.
    let ways = |from: HumanBone, to: HumanBone| {
        let ((own_from, game_from), (own_to, game_to)) = (human(from)?, human(to)?);
        let bones = &avatar.model.bones;
        let offset = bones[own_from].rest.inverse().transform_point3(bones[own_to].rest.w_axis.truncate());
        let own = places[own_from].transform_vector3(offset).try_normalize()?;
        Some((own, (game_to.w_axis - game_from.w_axis).truncate().try_normalize()?))
    };
    let frame = |along: Vec3, across: Vec3| {
        let up = along.cross(across).normalize_or(Vec3::Z);
        Mat3::from_cols(along, up.cross(along), up)
    };
    for (hand, first) in HANDS {
        let finger = |finger: usize, joint: usize| HumanBone::ALL[first as usize + finger * 3 + joint];
        let mut turned = Quat::IDENTITY;
        if let [Some((own, game)), Some((own_index, game_index)), Some((own_ring, game_ring))] =
            [2, 1, 3].map(|knuckle| ways(hand, finger(knuckle, 0)))
        {
            let turn = frame(game, game_index - game_ring) * frame(own, own_index - own_ring).transpose();
            turned = Quat::from_mat3(&turn);
            pose[hand as usize] = Mat4::from_quat(turned) * pose[hand as usize];
        }
        for i in 0..5 {
            let mut turn = turned;
            for joint in 0..3 {
                // The last joint of a finger bends like the one before.
                if let Some((own, game)) = (joint < 2).then(|| ways(finger(i, joint), finger(i, joint + 1))).flatten() {
                    turn = Quat::from_rotation_arc(turn * own, game) * turn;
                }
                let bone = finger(i, joint) as usize;
                pose[bone] = Mat4::from_quat(turn) * pose[bone];
            }
        }
    }
    for (bone, matrix) in pose.iter_mut().enumerate() {
        matrix.w_axis = rest[bone].map_or(matrix.w_axis, |rest| rest.w_axis);
    }
}

impl Fitted {
    /// Without `swing`, what hangs from a bone moves along with it.
    fn add_swings(&mut self, avatar: &Avatar, places: &[Mat4], game_bones: &[Option<usize>; HUMAN_BONES], swing: bool) {
        let model = &avatar.model;
        let mut segments: HashMap<usize, Owner> = HashMap::new();
        for &bone in HumanBone::ALL {
            let on_hero = if SPINE.contains(&bone) { Hips } else { bone };
            if let (Some(own), Some(game)) = (model.human[bone], substitute(on_hero, game_bones)) {
                segments.insert(own, self.segment(avatar, on_hero, game, game_bones));
            }
        }
        // Spring joints become bones, and all other bones belong to the nearest one above them.
        let mut joints: HashMap<usize, (usize, usize)> = HashMap::new();
        for (i, spring) in model.springs.iter().enumerate().filter(|_| swing) {
            let swinging = spring.joints.iter().enumerate().filter(|(_, joint)| joint.tail != Vec3::ZERO);
            joints.extend(swinging.map(|(k, joint)| (joint.bone, (i, k))));
        }
        let pelvis = game_bones[Hips as usize].unwrap_or(0);
        let mut swings = vec![Vec::new(); model.springs.len()];
        for (i, bone) in model.bones.iter().enumerate() {
            let above = bone.parent.map_or_else(|| Owner::one(pelvis), |parent| self.owners[parent].clone());
            let spring = joints.get(&i).filter(|_| !segments.contains_key(&i));
            let owner = match (segments.remove(&i), spring) {
                (Some(segment), _) => segment,
                (None, Some(&(spring, joint))) => {
                    let settings = &model.springs[spring].joints[joint];
                    let (pull, drag, gravity) = settings.pushes();
                    let length = bone.rest.transform_vector3(settings.tail).length();
                    // The game counts gravity as itself, and the engine by how far it moves the end of a joint 60 times a second.
                    let end = SwingJoint {
                        bone: 0,
                        parent: None,
                        pull: Some(pull.clamp(0.05, 0.95)),
                        drag,
                        gravity: (-gravity.y * length / (9.8 * STEP * STEP)).clamp(0.0, 1.5),
                        reach: 0.0,
                    };
                    let tail = places[i].transform_vector3(settings.tail);
                    let above = above.around(above.at(places[i].w_axis.truncate()))[0].0;
                    Owner::one(self.add_joint(&mut swings[spring], &bone.name, places[i], tail, end, above))
                }
                (None, None) => above,
            };
            self.owners.push(owner);
        }
        swings.retain(|swing| !swing.is_empty());
        self.swings = swings;
    }

    /// Adds the bone of a joint and one at its end, which the next joint takes over.
    fn add_joint(
        &mut self,
        swing: &mut Vec<SwingJoint>,
        name: &str,
        place: Mat4,
        tail: Vec3,
        end: SwingJoint,
        above: usize,
    ) -> usize {
        let from = place.w_axis.truncate();
        let turn = Quat::from_rotation_arc(Vec3::X, tail.normalize_or(Vec3::X));
        let is_here = |bone: &Bone| bone.parent == Some(above) && bone.world.w_axis.truncate().distance(from) < 0.01;
        let bone = match swing.iter().find(|joint| is_here(&self.bones[joint.bone])) {
            Some(joint) => joint.bone,
            None => {
                let bone = self.bones.len();
                self.bones.push(Bone { name: String::new(), parent: Some(above), world: Mat4::IDENTITY });
                let branched = swing.iter().find(|joint| joint.bone == above);
                let (parent, pull, reach) = branched.map_or((None, None, 0.0), |joint| (Some(above), end.pull, joint.reach));
                swing.push(SwingJoint { bone, parent, pull, reach, ..end });
                bone
            }
        };
        let name: String = name.chars().map(|c| if c.is_ascii_alphanumeric() { c } else { '_' }).collect();
        self.bones[bone] =
            Bone { name: format!("sona_{bone}_{name}"), parent: Some(above), world: Mat4::from_rotation_translation(turn, from) };
        let reach = swing.iter().find(|joint| joint.bone == bone).map_or(0.0, |joint| joint.reach) + tail.length();
        self.bones.push(Bone {
            name: format!("sona_{bone}_{name}_end"),
            parent: Some(bone),
            world: Mat4::from_rotation_translation(turn, from + tail),
        });
        swing.push(SwingJoint { bone: self.bones.len() - 1, parent: Some(bone), reach, ..end });
        bone
    }

    /// The bones of the hero from a human bone to the next one. Twisting bones share the weight of a limb: they come
    /// before the bone itself in upper limbs, which they hold back, and after it in lower limbs, where they lead to the hand.
    fn segment(&self, avatar: &Avatar, bone: HumanBone, game: usize, game_bones: &[Option<usize>; HUMAN_BONES]) -> Owner {
        let next = LIMBS.iter().find(|limb| limb.contains(&bone)).and_then(|limb| {
            let after = limb.iter().skip_while(|known| **known != bone).skip(1);
            after.filter(|next| avatar.model.human[**next].is_some()).find_map(|next| game_bones[*next as usize])
        });
        let Some(next) = next else { return Owner::one(game) };
        let joint = |i: usize| self.bones[i].world.w_axis.truncate();
        let (from, to) = (joint(game), joint(next));
        let at = |i: usize| (joint(i) - from).dot(to - from) / (to - from).length_squared().max(1e-6);

        let name = &self.bones[game].name;
        let is_twist = |i: &usize| self.bones[*i].name.strip_prefix(name).is_some_and(|rest| rest.starts_with("_TWIST"));
        let mut path: Vec<usize> = (0..self.bones.len()).filter(is_twist).collect();
        if !path.is_empty() {
            path.sort_by_key(|&i| &self.bones[i].name);
            path.insert(if name.contains("_upper_") { path.len() } else { 0 }, game);
            let share = 1.0 / path.len() as f32;
            let bones = path.into_iter().enumerate().map(|(i, bone)| (bone, (i as f32 + 0.5) * share));
            return Owner { from, to, bones: bones.collect(), softness: 0.0 };
        }
        path.push(next);
        path.extend(std::iter::successors(self.bones[next].parent, |&i| self.bones[i].parent).take_while(|&i| i != game));
        path.push(game);
        path.reverse();
        let bones = path.windows(2).map(|pair| (pair[0], (at(pair[0]) + at(pair[1])) / 2.0));
        Owner { from, to, bones: bones.collect(), softness: if bone == Hips { SOFTNESS } else { 0.0 } }
    }
}

/// The bone of the hero for a human bone. Heroes with fewer fingers lend the nearest one, or the hand.
fn substitute(bone: HumanBone, game_bones: &[Option<usize>; HUMAN_BONES]) -> Option<usize> {
    let of = |bone: usize| game_bones[bone];
    let place = |first: HumanBone| (bone as usize).checked_sub(first as usize).filter(|place| *place < 15);
    let Some((hand, first, place)) = HANDS.iter().find_map(|&(hand, first)| Some((hand, first as usize, place(first)?))) else {
        return of(bone as usize);
    };
    // A thumb has no neighbour that moves like it.
    let mut neighbours = (3..=place).rev().step_by(3).chain((place + 3..15).step_by(3)).filter(|_| place >= 3);
    of(bone as usize).or_else(|| neighbours.find_map(|place| of(first + place))).or_else(|| of(hand as usize))
}
