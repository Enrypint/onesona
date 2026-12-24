//! The skeleton of a game's character, and where an avatar's joints go in it.
//!
//! Everything here is in the space of Source model files: inches, and in nearly all of them Z up and facing -Y.

use std::sync::Arc;

use glam::{EulerRot, Mat3, Mat4, Quat, Vec3};
use sona::HumanBone::{self, Chest, Head, Hips, LeftUpperArm, LeftUpperLeg, RightUpperArm, RightUpperLeg, UpperChest};
use sona::pose::Pose;
use sona::{Avatar, Basis, HUMAN_BONES, Instance, Rig};
use sona_native::settings::Height;

const METERS_PER_INCH: f32 = 0.0254;

#[derive(Clone)]
pub struct Bone {
    pub name: String,
    pub parent: Option<usize>,
    pub world: Mat4,
}

/// A character of the game in its rest pose.
#[derive(Clone)]
pub struct Biped {
    pub bones: Vec<Bone>,
    /// The human bone that each bone stands for.
    pub human: Vec<Option<HumanBone>>,
}

impl Biped {
    pub fn find(&self, human: HumanBone) -> Option<usize> {
        self.human.iter().position(|known| *known == Some(human))
    }

    /// The axes of the model file seen from the engine, where avatars have their left at +X and look along +Z.
    fn axes(&self) -> Mat3 {
        let place = |bone| Some(self.bones[self.find(bone)?].world.w_axis.truncate());
        let way = |from, to| nearest_axis(place(to)? - place(from)?);
        let up = way(Hips, Head).unwrap_or(Vec3::Z);
        let left = way(RightUpperLeg, LeftUpperLeg).or_else(|| way(RightUpperArm, LeftUpperArm)).unwrap_or(Vec3::X);
        Mat3::from_cols(left, up, left.cross(up)).transpose()
    }
}

/// An avatar's model standing in the game's rest pose.
pub struct Fitted {
    pub bones: Vec<Bone>,
    /// Takes the vertices of every bone of the avatar's model from its rest pose into this one.
    pub palette: Vec<Mat4>,
    /// Where every bone of the avatar's model ended up.
    pub places: Vec<Mat4>,
    /// The bone of the game that each bone of the avatar's model belongs to, if it is a human bone.
    pub biped: Vec<Option<usize>>,
    /// The human bone that each of the game's bones stands for.
    pub human: Vec<Option<HumanBone>>,
    pub pelvis: usize,
    pub head: usize,
}

/// Stands the avatar in the game's rest pose. Every bone keeps the turn it has in the game, so that the game's
/// animations fit, and only its place differs.
/// The game's character needs a pelvis and a head.
pub fn fit(avatar: &Arc<Avatar>, game: &Biped, height: Height, own_proportions: bool) -> Fitted {
    let model = &avatar.model;
    let reference = &game.bones;
    let [pelvis, head] = [Hips, Head].map(|bone| game.find(bone).expect("a pelvis and a head"));
    let upper_chest = model.human[UpperChest].is_some();
    let human = |i: usize| match game.human[i]? {
        UpperChest if !upper_chest => Some(Chest),
        Chest if !upper_chest => None,
        bone => Some(bone),
    };
    let mut rest = [None; HUMAN_BONES];
    for (i, bone) in reference.iter().enumerate() {
        if let Some(human) = human(i) {
            rest[human as usize] = Some(bone.world);
        }
    }

    let true_size = Basis { axes: game.axes(), meters_per_unit: METERS_PER_INCH };
    let game_size = || Instance::new(avatar.clone(), Arc::new(Rig::new(true_size, &rest))).game_scale();
    let size = if own_proportions && height == Height::Game { game_size() } else { 1.0 };
    let basis = Basis { meters_per_unit: METERS_PER_INCH / size, ..true_size };
    let mut rig = Rig::new(basis, &rest);
    rig.follow_joints = !own_proportions;
    let mut pose: Pose = rest.map(|bone| bone.unwrap_or(Mat4::IDENTITY));
    let rig = Arc::new(rig);
    // No time passes, so springs stay at rest.
    let stand = |pose: &Pose| {
        let mut instance = Instance::new(avatar.clone(), rig.clone());
        instance.update(Some(pose), Mat4::IDENTITY, 0.0);
        instance.bones().to_vec()
    };
    let globals = stand(&pose);
    // The engine lines up arms. The game's fingers rest half closed, so the avatar's have to follow them too.
    let mut curl = Mat4::IDENTITY;
    for (i, bone) in reference.iter().enumerate().filter(|(i, _)| game.human[*i].is_some_and(is_finger)) {
        let next = (i + 1..reference.len()).find(|&next| reference[next].parent == Some(i));
        let place = |i: usize| Some(basis.exporter().transform_point3(globals[model.human[human(i)?]?].w_axis.truncate()));
        // The last joint of a finger bends like the one before.
        if let Some((next, own)) = next.and_then(|next| Some((next, (place(next)? - place(i)?).try_normalize()?))) {
            // Bones of most games point along their own X.
            let (way, along) = ((reference[next].world.w_axis - bone.world.w_axis).truncate(), bone.world.x_axis.truncate());
            let way = way.try_normalize().filter(|way| way.dot(along) < 0.999).unwrap_or(along);
            curl = Mat4::from_quat(Quat::from_rotation_arc(own, way));
        }
        if let Some(human) = human(i) {
            pose[human as usize] = moved(curl * bone.world, bone.world.w_axis.truncate());
        }
    }

    let places: Vec<Mat4> = stand(&pose).iter().map(|global| basis.exporter() * *global).collect();
    let place = |bone: HumanBone| Some(places[model.human[bone]?].w_axis.truncate());
    let mut joints: Vec<Option<Vec3>> = (0..reference.len()).map(|i| place(human(i)?)).collect();
    // The game's thighs hang off the sides of the pelvis. The hips of an avatar can be anywhere near.
    if let [Some(left), Some(right)] = [LeftUpperLeg, RightUpperLeg].map(place) {
        joints[pelvis] = Some((left + right) / 2.0);
    }
    let mut biped = vec![None; model.bones.len()];
    (0..reference.len()).filter_map(|i| Some((i, model.human[human(i)?]?))).for_each(|(i, bone)| biped[bone] = Some(i));
    Fitted {
        bones: arrange(reference, joints, head),
        palette: places.iter().zip(&model.bones).map(|(place, bone)| *place * bone.rest.inverse()).collect(),
        places,
        biped,
        human: game.human.clone(),
        pelvis,
        head,
    }
}

/// Moves the bones of the reference to `joints` and finds a sensible place for those without one.
fn arrange(reference: &[Bone], mut joints: Vec<Option<Vec3>>, head: usize) -> Vec<Bone> {
    let height = |i: usize| reference[i].world.w_axis.z;
    // Avatars often have fewer bones between the pelvis and the head, so missing ones are placed in between.
    let mut torso: Vec<usize> = std::iter::successors(Some(head), |&bone| reference[bone].parent).collect();
    torso.reverse();
    let known: Vec<usize> = torso.iter().copied().filter(|&i| joints[i].is_some()).collect();
    for pair in known.windows(2) {
        let (from, to) = (joints[pair[0]].expect("known"), joints[pair[1]].expect("known"));
        for &i in torso.iter().skip_while(|bone| **bone != pair[0]).skip(1).take_while(|bone| **bone != pair[1]) {
            joints[i] = Some(from.lerp(to, (height(i) - height(pair[0])) / (height(pair[1]) - height(pair[0]))));
        }
    }
    let size = joints[head].map_or(1.0, |place| place.z / height(head));
    let mut bones: Vec<Bone> = Vec::with_capacity(reference.len());
    for (bone, joint) in reference.iter().zip(joints) {
        let place = joint.unwrap_or_else(|| match bone.parent {
            Some(parent) => {
                let offset = reference[parent].world.inverse().transform_point3(bone.world.w_axis.truncate());
                bones[parent].world.transform_point3(offset * size)
            }
            None => bone.world.w_axis.truncate(),
        });
        bones.push(Bone { world: moved(bone.world, place), ..bone.clone() });
    }
    bones
}

pub fn moved(world: Mat4, place: Vec3) -> Mat4 {
    Mat4 { w_axis: place.extend(1.0), ..world }
}

/// Place and turn (radians, as model files write them) of a bone relative to its parent.
pub fn local(bones: &[Bone], i: usize) -> (Vec3, Vec3) {
    let local = bones[i].parent.map_or(bones[i].world, |parent| bones[parent].world.inverse() * bones[i].world);
    let (_, turn, place) = local.to_scale_rotation_translation();
    let (z, y, x) = turn.to_euler(EulerRot::ZYX);
    (place, Vec3::new(x, y, z))
}

/// The turn that these angles mean in model files, in radians around X, Y and Z.
pub fn turned([x, y, z]: [f32; 3]) -> Quat {
    Quat::from_euler(EulerRot::ZYX, z, y, x)
}

pub fn is_finger(bone: HumanBone) -> bool {
    (HumanBone::LeftThumbMetacarpal as usize..=HumanBone::RightLittleDistal as usize).contains(&(bone as usize))
}

/// The axis, forwards or backwards, that is closest to a direction.
fn nearest_axis(way: Vec3) -> Option<Vec3> {
    let axis = [Vec3::X, Vec3::Y, Vec3::Z].into_iter().max_by(|a, b| way.dot(*a).abs().total_cmp(&way.dot(*b).abs()))?;
    (way.length() > 0.01).then(|| axis * way.dot(axis).signum())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_skeleton_says_where_it_looks() {
        let bone = |place: Vec3| Bone { name: String::new(), parent: None, world: Mat4::from_translation(place) };
        let human = vec![Some(Hips), Some(Head), Some(LeftUpperLeg), Some(RightUpperLeg)];
        // Z up and facing -Y, then Y up and facing -X.
        let usual = [Vec3::Z * 38.0, Vec3::new(0.3, -1.0, 64.0), Vec3::new(3.9, 0.1, 38.0), Vec3::new(-3.9, 0.1, 38.0)];
        let other = [Vec3::Y * 38.0, Vec3::new(-1.0, 64.0, 0.0), Vec3::new(0.0, 38.0, 3.9), Vec3::new(0.0, 38.0, -3.9)];
        for (places, forward) in [(usual, Vec3::NEG_Y), (other, Vec3::NEG_X)] {
            let biped = Biped { bones: places.map(bone).into(), human: human.clone() };
            assert_eq!(biped.axes() * forward, Vec3::Z);
            assert_eq!(biped.axes() * nearest_axis(places[2] - places[3]).unwrap(), Vec3::X);
        }
        let usual = Biped { bones: usual.map(bone).into(), human };
        assert_eq!(usual.axes(), Mat3::from_cols(Vec3::X, Vec3::NEG_Z, Vec3::Y));
    }
}
