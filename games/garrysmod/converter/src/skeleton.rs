//! The skeleton that all human characters of the game share, and where an avatar's joints go in it.
//!
//! Everything here is in the space of Source model files: inches, Z up, facing -Y. Bones point along their own X.

use std::sync::Arc;

use glam::{EulerRot, Mat3, Mat4, Quat, Vec3};
use sona::HumanBone::{self, Chest, LeftUpperLeg, RightUpperLeg, UpperChest};
use sona::pose::Pose;
use sona::{Avatar, Basis, HUMAN_BONES, Instance, Rig};
use sona_native::settings::Height;

const METERS_PER_INCH: f32 = 0.0254;
const NONE: usize = usize::MAX;

pub const PELVIS: usize = 0;
pub const SPINE4: usize = 4;
pub const HEAD: usize = 6;
/// The bones from the pelvis to the head. Avatars often have fewer, so missing ones are placed in between.
const TORSO: [usize; 7] = [0, 1, 2, 3, 4, 5, HEAD];

/// Name, parent, human bone, place and turn (degrees) relative to the parent.
type Row = (&'static str, usize, &'static str, [f32; 3], [f32; 3]);

/// Rest pose of the game's male characters.
#[rustfmt::skip]
const VALVE_BIPED: [Row; 56] = [
    ("Bip01_Pelvis", NONE, "hips", [0.0, -0.534, 38.567], [90.0, 0.0, 0.0]),
    ("Bip01_Spine", 0, "spine", [0.0, 3.345, -2.982], [90.0, 4.94, 90.0]),
    ("Bip01_Spine1", 1, "", [4.018, 0.0, 0.0], [0.0, 0.0, -1.68]),
    ("Bip01_Spine2", 2, "chest", [3.519, 0.0, 0.0], [0.0, 0.0, 5.75]),
    ("Bip01_Spine4", 3, "upperChest", [8.943, 0.0, 0.0], [0.0, 0.0, 11.12]),
    ("Bip01_Neck1", 4, "neck", [3.307, 0.0, 0.0], [180.0, 0.0, 22.95]),
    ("Bip01_Head1", 5, "head", [3.594, 0.0, 0.0], [0.0, 0.0, 23.3]),
    ("forward", 6, "", [2.0, -3.0, 0.0], [-90.0, 0.0, -76.0]),
    ("Bip01_R_Clavicle", 4, "rightShoulder", [2.033, 1.001, -1.938], [84.4, 106.29, -11.38]),
    ("Bip01_R_UpperArm", 8, "rightUpperArm", [6.028, 0.0, 0.0], [93.94, -0.46, -33.62]),
    ("Bip01_R_Forearm", 9, "rightLowerArm", [11.693, 0.0, 0.0], [0.0, 0.0, -3.46]),
    ("Bip01_R_Hand", 10, "rightHand", [11.482, 0.0, 0.0], [-89.66, 6.11, 2.53]),
    ("Anim_Attachment_RH", 11, "", [2.676, -1.712, 0.0], [-90.0, 0.0, -90.0]),
    ("Bip01_R_Finger4", 11, "rightLittleProximal", [3.86, -0.133, 1.193], [27.45, -9.08, -50.37]),
    ("Bip01_R_Finger41", 13, "rightLittleIntermediate", [1.313, 0.0, 0.0], [0.0, -0.68, -25.19]),
    ("Bip01_R_Finger42", 14, "rightLittleDistal", [0.729, 0.0, 0.0], [0.0, -0.35, -14.0]),
    ("Bip01_R_Finger3", 11, "rightRingProximal", [3.942, 0.05, 0.431], [8.88, -4.54, -46.42]),
    ("Bip01_R_Finger31", 16, "rightRingIntermediate", [1.539, 0.0, 0.0], [0.0, -0.34, -14.2]),
    ("Bip01_R_Finger32", 17, "rightRingDistal", [1.196, 0.0, 0.0], [0.0, -0.55, -24.68]),
    ("Bip01_R_Finger2", 11, "rightMiddleProximal", [3.884, -0.05, -0.431], [-4.92, -1.51, -33.67]),
    ("Bip01_R_Finger21", 19, "rightMiddleIntermediate", [1.72, 0.0, 0.0], [0.0, -0.46, -21.0]),
    ("Bip01_R_Finger22", 20, "rightMiddleDistal", [1.209, 0.0, 0.0], [0.0, -0.26, -12.4]),
    ("Bip01_R_Finger1", 11, "rightIndexProximal", [3.86, -0.149, -1.331], [-20.31, 2.21, -30.48]),
    ("Bip01_R_Finger11", 22, "rightIndexIntermediate", [1.719, 0.0, 0.0], [0.0, -0.38, -20.8]),
    ("Bip01_R_Finger12", 23, "rightIndexDistal", [1.1, 0.0, 0.0], [0.0, -0.24, -14.0]),
    ("Bip01_R_Finger0", 11, "rightThumbMetacarpal", [0.806, -0.36, -1.318], [69.0, 38.6, -45.49]),
    ("Bip01_R_Finger01", 25, "rightThumbProximal", [1.79, 0.0, 0.0], [0.0, -0.36, 13.1]),
    ("Bip01_R_Finger02", 26, "rightThumbDistal", [1.207, 0.0, 0.0], [0.0, -0.55, 20.79]),
    ("Bip01_L_Clavicle", 4, "leftShoulder", [2.033, 1.001, 1.938], [-88.52, -106.29, -11.38]),
    ("Bip01_L_UpperArm", 28, "leftUpperArm", [6.028, 0.0, 0.0], [-90.51, 2.74, -33.53]),
    ("Bip01_L_Forearm", 29, "leftLowerArm", [11.693, 0.0, 0.0], [0.0, 0.0, -3.46]),
    ("Bip01_L_Hand", 30, "leftHand", [11.482, 0.0, 0.0], [90.14, -6.11, 2.53]),
    ("Anim_Attachment_LH", 31, "", [2.676, -1.712, 0.0], [90.0, 0.0, 90.0]),
    ("Bip01_L_Finger4", 31, "leftLittleProximal", [3.86, -0.142, -1.192], [-27.45, 8.72, -50.41]),
    ("Bip01_L_Finger41", 33, "leftLittleIntermediate", [1.313, 0.0, 0.0], [0.0, 0.55, -25.19]),
    ("Bip01_L_Finger42", 34, "leftLittleDistal", [0.729, 0.0, 0.0], [0.0, 0.28, -14.0]),
    ("Bip01_L_Finger3", 31, "leftRingProximal", [3.942, 0.047, -0.431], [-8.88, 4.2, -46.45]),
    ("Bip01_L_Finger31", 36, "leftRingIntermediate", [1.539, 0.0, 0.0], [0.0, 0.26, -14.2]),
    ("Bip01_L_Finger32", 37, "leftRingDistal", [1.196, 0.0, 0.0], [0.0, 0.42, -24.68]),
    ("Bip01_L_Finger2", 31, "leftMiddleProximal", [3.884, -0.047, 0.431], [4.92, 1.25, -33.68]),
    ("Bip01_L_Finger21", 39, "leftMiddleIntermediate", [1.72, 0.0, 0.0], [0.0, 0.32, -21.0]),
    ("Bip01_L_Finger22", 40, "leftMiddleDistal", [1.209, 0.0, 0.0], [0.0, 0.18, -12.4]),
    ("Bip01_L_Finger1", 31, "leftIndexProximal", [3.86, -0.138, 1.332], [20.31, -2.45, -30.47]),
    ("Bip01_L_Finger11", 42, "leftIndexIntermediate", [1.719, 0.0, 0.0], [0.0, 0.23, -20.8]),
    ("Bip01_L_Finger12", 43, "leftIndexDistal", [1.1, 0.0, 0.0], [0.0, 0.15, -14.0]),
    ("Bip01_L_Finger0", 31, "leftThumbMetacarpal", [0.806, -0.349, 1.321], [-69.15, -38.93, -45.22]),
    ("Bip01_L_Finger01", 45, "leftThumbProximal", [1.79, 0.0, 0.0], [0.0, 0.42, 13.09]),
    ("Bip01_L_Finger02", 46, "leftThumbDistal", [1.207, 0.0, 0.0], [0.0, 0.65, 20.79]),
    ("Bip01_R_Thigh", 0, "rightUpperLeg", [-3.89, 0.0, 0.0], [-90.0, 2.97, -90.3]),
    ("Bip01_R_Calf", 48, "rightLowerLeg", [17.848, 0.0, 0.0], [0.0, 0.0, 1.96]),
    ("Bip01_R_Foot", 49, "rightFoot", [16.525, 0.0, 0.0], [2.21, 2.34, -61.4]),
    ("Bip01_R_Toe0", 50, "rightToes", [6.879, 0.0, 0.0], [-4.66, -0.17, -33.48]),
    ("Bip01_L_Thigh", 0, "leftUpperLeg", [3.89, 0.0, 0.0], [-90.0, 2.97, -89.7]),
    ("Bip01_L_Calf", 52, "leftLowerLeg", [17.848, 0.0, 0.0], [0.0, 0.0, 1.96]),
    ("Bip01_L_Foot", 53, "leftFoot", [16.525, 0.0, 0.0], [-1.6, -2.34, -61.4]),
    ("Bip01_L_Toe0", 54, "leftToes", [6.879, 0.0, 0.0], [-0.42, -0.17, -33.48]),
];

pub const BIPED_BONES: usize = VALVE_BIPED.len();

#[derive(Clone)]
pub struct Bone {
    pub name: String,
    pub parent: Option<usize>,
    pub world: Mat4,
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
}

pub fn reference() -> Vec<Bone> {
    let mut bones: Vec<Bone> = Vec::with_capacity(BIPED_BONES);
    for (name, parent, _, place, turn) in VALVE_BIPED {
        let parent = (parent != NONE).then_some(parent);
        let local = Mat4::from_rotation_translation(turned(turn.map(f32::to_radians)), place.into());
        let world = parent.map_or(local, |parent| bones[parent].world * local);
        bones.push(Bone { name: format!("ValveBiped.{name}"), parent, world });
    }
    bones
}

/// Stands the avatar in the game's rest pose. Every bone keeps the turn it has in the game, so that the game's
/// animations fit, and only its place differs.
pub fn fit(avatar: &Arc<Avatar>, height: Height, own_proportions: bool) -> Fitted {
    let model = &avatar.model;
    let reference = reference();
    let upper_chest = model.human[UpperChest].is_some();
    let human = |i: usize| match HumanBone::from_name(VALVE_BIPED[i].2)? {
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

    let true_size = Basis { axes: Mat3::from_cols(Vec3::X, Vec3::NEG_Z, Vec3::Y), meters_per_unit: METERS_PER_INCH };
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
    for (i, bone) in reference.iter().enumerate().filter(|(_, bone)| bone.name.contains("_Finger")) {
        let next = (i + 1..BIPED_BONES).find(|&next| reference[next].parent == Some(i));
        let place = |i: usize| Some(basis.exporter().transform_point3(globals[model.human[human(i)?]?].w_axis.truncate()));
        // The last joint of a finger bends like the one before.
        if let Some(own) = next.and_then(|next| (place(next)? - place(i)?).try_normalize()) {
            curl = Mat4::from_quat(Quat::from_rotation_arc(own, bone.world.x_axis.truncate()));
        }
        if let Some(human) = human(i) {
            pose[human as usize] = moved(curl * bone.world, bone.world.w_axis.truncate());
        }
    }

    let places: Vec<Mat4> = stand(&pose).iter().map(|global| basis.exporter() * *global).collect();
    let place = |bone: HumanBone| Some(places[model.human[bone]?].w_axis.truncate());
    let mut joints: Vec<Option<Vec3>> = (0..BIPED_BONES).map(|i| place(human(i)?)).collect();
    // The game's thighs hang off the sides of the pelvis. The hips of an avatar can be anywhere near.
    if let [Some(left), Some(right)] = [LeftUpperLeg, RightUpperLeg].map(place) {
        joints[PELVIS] = Some((left + right) / 2.0);
    }
    let mut biped = vec![None; model.bones.len()];
    (0..BIPED_BONES).filter_map(|i| Some((i, model.human[human(i)?]?))).for_each(|(i, bone)| biped[bone] = Some(i));
    Fitted {
        bones: arrange(&reference, joints),
        palette: places.iter().zip(&model.bones).map(|(place, bone)| *place * bone.rest.inverse()).collect(),
        places,
        biped,
    }
}

/// Moves the bones of the reference to `joints` and finds a sensible place for those without one.
fn arrange(reference: &[Bone], mut joints: Vec<Option<Vec3>>) -> Vec<Bone> {
    let height = |i: usize| reference[i].world.w_axis.z;
    let known: Vec<usize> = TORSO.into_iter().filter(|&i| joints[i].is_some()).collect();
    for pair in known.windows(2) {
        let (from, to) = (joints[pair[0]].expect("known"), joints[pair[1]].expect("known"));
        let between = &mut joints[pair[0] + 1..pair[1]];
        for (joint, i) in between.iter_mut().zip(pair[0] + 1..) {
            *joint = Some(from.lerp(to, (height(i) - height(pair[0])) / (height(pair[1]) - height(pair[0]))));
        }
    }
    let size = joints[HEAD].map_or(1.0, |head| head.z / height(HEAD));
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

fn turned([x, y, z]: [f32; 3]) -> Quat {
    Quat::from_euler(EulerRot::ZYX, z, y, x)
}
