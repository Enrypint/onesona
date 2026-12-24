//! Finds the human bones in a skeleton by their names. Every studio names them in its own way, but always after the body.

use std::collections::HashMap;

use sona::HumanBone::{self, Chest, Head, Hips, Neck, Spine, UpperChest};

use crate::skeleton::Bone;

/// Words that say nothing about the part of the body.
const FILLERS: [&str; 6] = ["bip", "valve", "valvebiped", "jnt", "ajnt", "bone"];
/// What the bones of limbs are called, by the name of the human bone without its side.
const LIMBS: [(&str, &[&str]); 8] = [
    ("Shoulder", &["clavicle", "collar", "scapula", "scap"]),
    ("UpperArm", &["upper arm", "arm upper", "upperarm"]),
    ("LowerArm", &["fore arm", "forearm", "lower arm", "arm lower", "lowerarm", "elbow"]),
    ("Hand", &["hand", "wrist"]),
    ("UpperLeg", &["thigh", "upper leg", "leg upper", "hip"]),
    ("LowerLeg", &["calf", "shin", "knee", "lower leg", "leg lower"]),
    ("Foot", &["foot", "ankle"]),
    ("Toes", &["toe", "toes", "ball"]),
];
/// Fingers in the order in which Valve counts them.
const FINGERS: [(&str, &[&str]); 5] = [
    ("Thumb", &["thumb", "finger thumb"]),
    ("Index", &["index", "finger index"]),
    ("Middle", &["middle", "mid", "finger middle"]),
    ("Ring", &["ring", "finger ring"]),
    ("Little", &["pinky", "little", "finger pinky"]),
];

/// The human bone that each bone stands for. Bones come after their parents.
pub fn recognise(bones: &[Bone]) -> Vec<Option<HumanBone>> {
    let names: Vec<Name> = bones.iter().map(|bone| Name::new(&bone.name)).collect();
    let mut human = vec![None; bones.len()];
    // Rigs with a collarbone may call the upper arm a shoulder. All others mean the collarbone by it.
    let has = |words: &[&str]| names.iter().any(|name| name.side.is_some() && words.contains(&name.words.as_str()));
    let shoulder = if has(LIMBS[0].1) && !has(LIMBS[1].1) { "UpperArm" } else { "Shoulder" };

    let mut spine = Vec::new();
    let mut fingers: HashMap<String, usize> = HashMap::new();
    for (i, name) in names.iter().enumerate() {
        let words = name.words.as_str();
        let part = match name.side {
            None => {
                match words {
                    "pelvis" | "hips" | "hip" => human[i] = Some(Hips),
                    "spine" | "chest" => spine.push(i),
                    "neck" => human[i] = Some(Neck),
                    "head" => human[i] = Some(Head),
                    _ => {}
                }
                continue;
            }
            Some(_) if words == "shoulder" => shoulder.to_owned(),
            Some(_) => match LIMBS.iter().find(|(_, known)| known.contains(&words)) {
                Some((limb, _)) => (*limb).to_owned(),
                None => match name.finger() {
                    // The joints of a finger come in order.
                    Some(finger) => {
                        let count = fingers.entry(format!("{:?}{finger}", name.side)).or_default();
                        *count += 1;
                        let joints = if finger == "Thumb" {
                            ["Metacarpal", "Proximal", "Distal"]
                        } else {
                            ["Proximal", "Intermediate", "Distal"]
                        };
                        let Some(joint) = joints.get(*count - 1) else { continue };
                        format!("{finger}{joint}")
                    }
                    None => continue,
                },
            },
        };
        human[i] = HumanBone::from_name(&format!("{}{part}", name.side.unwrap_or_default()));
    }
    // The lowest part of the spine, the highest, and one in between.
    match spine.as_slice() {
        [] => {}
        [only] => human[*only] = Some(Spine),
        [first, last] => (human[*first], human[*last]) = (Some(Spine), Some(Chest)),
        [first, between @ .., last] => {
            human[*first] = Some(Spine);
            human[between[between.len() / 2]] = Some(Chest);
            human[*last] = Some(UpperChest);
        }
    }
    // The first bone with a role keeps it, because helpers hang below the real ones.
    for i in 0..human.len() {
        if human[i].is_some() && human[..i].contains(&human[i]) {
            human[i] = None;
        }
    }
    human
}

/// A name taken apart: `ValveBiped.Bip01_L_UpperArm` is the "upper arm" on the "left".
struct Name {
    side: Option<&'static str>,
    words: String,
    number: String,
}

impl Name {
    fn new(name: &str) -> Self {
        let mut words: Vec<String> = Vec::new();
        let mut last = '_';
        for letter in name.rsplit('.').next().unwrap_or(name).chars() {
            let starts = letter.is_uppercase() && !last.is_uppercase() || letter.is_ascii_digit() != last.is_ascii_digit();
            if !letter.is_alphanumeric() {
                words.push(String::new());
            } else {
                if starts || words.is_empty() {
                    words.push(String::new());
                }
                words.last_mut().expect("pushed above").extend(letter.to_lowercase());
            }
            last = letter;
        }
        // Numbers only count behind a word that says something: `Bip01` is no first pelvis.
        let (mut side, mut kept, mut number) = (None, Vec::new(), String::new());
        for word in words.into_iter().filter(|word| !word.is_empty()) {
            match word.as_str() {
                "l" | "left" => side = Some("left"),
                "r" | "right" => side = Some("right"),
                filler if FILLERS.contains(&filler) => {}
                digits if digits.bytes().all(|byte| byte.is_ascii_digit()) => {
                    if !kept.is_empty() {
                        number.push_str(digits);
                    }
                }
                _ => kept.push(word),
            }
        }
        Self { side, words: kept.join(" "), number }
    }

    /// Valve counts fingers: `Finger21` is the second joint of the middle finger.
    fn finger(&self) -> Option<&'static str> {
        if self.words == "finger" {
            let digit = self.number.bytes().next()?.checked_sub(b'0')?;
            return FINGERS.get(usize::from(digit)).map(|(finger, _)| *finger);
        }
        FINGERS.iter().find(|(_, known)| known.contains(&self.words.as_str())).map(|(finger, _)| *finger)
    }
}

#[cfg(test)]
mod tests {
    use glam::Mat4;

    use super::*;

    fn roles(names: &[&str]) -> Vec<Option<&'static str>> {
        let bones: Vec<Bone> =
            names.iter().map(|name| Bone { name: (*name).into(), parent: None, world: Mat4::IDENTITY }).collect();
        recognise(&bones).into_iter().map(|human| human.map(HumanBone::name)).collect()
    }

    #[test]
    fn valves_own_names() {
        let names = ["Pelvis", "Spine", "Spine1", "Spine2", "Spine4", "Neck1", "Head1", "L_Clavicle", "L_UpperArm", "L_Forearm"];
        let found = ["hips", "spine", "", "chest", "upperChest", "neck", "head", "leftShoulder", "leftUpperArm", "leftLowerArm"];
        let names = names.map(|name| format!("ValveBiped.Bip01_{name}"));
        assert_eq!(roles(&names.each_ref().map(String::as_str)), found.map(|name| Some(name).filter(|name| !name.is_empty())));
        let hand =
            ["Bip01 R Hand", "Bip01_R_Finger0", "Bip01_R_Finger01", "Bip01_R_Finger2", "Bip01_R_Finger21", "Bip01_R_Finger22"];
        let found = ["rightHand", "rightThumbMetacarpal", "rightThumbProximal", "rightMiddleProximal", "rightMiddleIntermediate"];
        assert_eq!(roles(&hand)[..5], found.map(Some));
    }

    #[test]
    fn helpers_are_no_bones_of_the_body() {
        let helpers = [
            "weapon_bone",
            "L_weapon_bone",
            "attachment_armL_T",
            "attachment_bandage_legR",
            "Bip01_L_Foot_IK",
            "forward",
            "Bip01_R_Ulna",
        ];
        assert_eq!(roles(&helpers), [None; 7]);
    }

    #[test]
    fn names_of_other_studios() {
        let names = [
            "bip_pelvis",
            "bip_spine_0",
            "bip_spine_1",
            "bip_spine_2",
            "bip_collar_L",
            "bip_upperArm_L",
            "bip_lowerArm_L",
            "bip_hip_R",
            "bip_knee_R",
            "bip_index_0_L",
        ];
        let found = [
            "hips",
            "spine",
            "chest",
            "upperChest",
            "leftShoulder",
            "leftUpperArm",
            "leftLowerArm",
            "rightUpperLeg",
            "rightLowerLeg",
            "leftIndexProximal",
        ];
        assert_eq!(roles(&names), found.map(Some));
        let names = [
            "pelvis",
            "spine1",
            "L_scap_AJNT",
            "L_shoulder_AJNT",
            "L_elbow_AJNT",
            "L_wrist_AJNT",
            "R_hip_AJNT",
            "R_ankle_AJNT",
            "R_ball_AJNT",
        ];
        let found = [
            "hips",
            "spine",
            "leftShoulder",
            "leftUpperArm",
            "leftLowerArm",
            "leftHand",
            "rightUpperLeg",
            "rightFoot",
            "rightToes",
        ];
        assert_eq!(roles(&names), found.map(Some));
    }
}
