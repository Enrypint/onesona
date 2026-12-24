//! The skeleton that all human characters of the game share. Spines have more bones than an avatar needs.

use glam::Mat4;
use sona::HumanBone::{self, LeftShoulder, RightShoulder, UpperChest};
use sona_source::skeleton::{Biped, Bone, turned};

const NONE: usize = usize::MAX;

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

pub fn reference() -> Biped {
    let mut bones: Vec<Bone> = Vec::with_capacity(VALVE_BIPED.len());
    for (name, parent, _, place, turn) in VALVE_BIPED {
        let parent = (parent != NONE).then_some(parent);
        let local = Mat4::from_rotation_translation(turned(turn.map(f32::to_radians)), place.into());
        let world = parent.map_or(local, |parent| bones[parent].world * local);
        bones.push(Bone { name: format!("ValveBiped.{name}"), parent, world });
    }
    Biped { bones, human: VALVE_BIPED.iter().map(|(_, _, human, _, _)| HumanBone::from_name(human)).collect() }
}

/// The bones that first-person arms have: the arms and the chest they hang on.
pub fn arms(game: &Biped) -> Vec<usize> {
    let is_arm = |i: &usize| {
        let mut above = std::iter::successors(Some(*i), |&i| game.bones[i].parent);
        above.any(|i| matches!(game.human[i], Some(LeftShoulder | RightShoulder)))
    };
    (0..game.bones.len()).filter(|i| game.human[*i] == Some(UpperChest) || is_arm(i)).collect()
}
