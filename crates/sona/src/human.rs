//! The humanoid skeleton that connects avatars and games. Names and order follow VRM 1.0.

use crate::model::HumanMap;

macro_rules! human_bones {
    ($($bone:ident = $name:literal),* $(,)?) => {
        #[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
        #[repr(u8)]
        pub enum HumanBone { $($bone),* }

        impl HumanBone {
            pub const ALL: &[HumanBone] = &[$(HumanBone::$bone),*];

            pub const fn name(self) -> &'static str {
                match self { $(HumanBone::$bone => $name),* }
            }
        }
    };
}

human_bones! {
    Hips = "hips",
    Spine = "spine",
    Chest = "chest",
    UpperChest = "upperChest",
    Neck = "neck",
    Head = "head",
    LeftEye = "leftEye",
    RightEye = "rightEye",
    Jaw = "jaw",
    LeftUpperLeg = "leftUpperLeg",
    LeftLowerLeg = "leftLowerLeg",
    LeftFoot = "leftFoot",
    LeftToes = "leftToes",
    RightUpperLeg = "rightUpperLeg",
    RightLowerLeg = "rightLowerLeg",
    RightFoot = "rightFoot",
    RightToes = "rightToes",
    LeftShoulder = "leftShoulder",
    LeftUpperArm = "leftUpperArm",
    LeftLowerArm = "leftLowerArm",
    LeftHand = "leftHand",
    RightShoulder = "rightShoulder",
    RightUpperArm = "rightUpperArm",
    RightLowerArm = "rightLowerArm",
    RightHand = "rightHand",
    LeftThumbMetacarpal = "leftThumbMetacarpal",
    LeftThumbProximal = "leftThumbProximal",
    LeftThumbDistal = "leftThumbDistal",
    LeftIndexProximal = "leftIndexProximal",
    LeftIndexIntermediate = "leftIndexIntermediate",
    LeftIndexDistal = "leftIndexDistal",
    LeftMiddleProximal = "leftMiddleProximal",
    LeftMiddleIntermediate = "leftMiddleIntermediate",
    LeftMiddleDistal = "leftMiddleDistal",
    LeftRingProximal = "leftRingProximal",
    LeftRingIntermediate = "leftRingIntermediate",
    LeftRingDistal = "leftRingDistal",
    LeftLittleProximal = "leftLittleProximal",
    LeftLittleIntermediate = "leftLittleIntermediate",
    LeftLittleDistal = "leftLittleDistal",
    RightThumbMetacarpal = "rightThumbMetacarpal",
    RightThumbProximal = "rightThumbProximal",
    RightThumbDistal = "rightThumbDistal",
    RightIndexProximal = "rightIndexProximal",
    RightIndexIntermediate = "rightIndexIntermediate",
    RightIndexDistal = "rightIndexDistal",
    RightMiddleProximal = "rightMiddleProximal",
    RightMiddleIntermediate = "rightMiddleIntermediate",
    RightMiddleDistal = "rightMiddleDistal",
    RightRingProximal = "rightRingProximal",
    RightRingIntermediate = "rightRingIntermediate",
    RightRingDistal = "rightRingDistal",
    RightLittleProximal = "rightLittleProximal",
    RightLittleIntermediate = "rightLittleIntermediate",
    RightLittleDistal = "rightLittleDistal",
}

pub const HUMAN_BONES: usize = HumanBone::ALL.len();

impl HumanBone {
    pub fn from_name(name: &str) -> Option<Self> {
        Self::ALL.iter().copied().find(|bone| bone.name() == name)
    }

    /// Recognises the bone names used by Mixamo, Blender, Unity, VRChat, Unreal, Source and 3ds Max rigs.
    pub fn guess(name: &str) -> Option<Self> {
        let (side, rest) = split_side(name);
        let bone = match (side, rest.as_str()) {
            ("", "hips" | "hip" | "pelvis") => "hips",
            ("", "spine" | "spine01") => "spine",
            ("", "chest" | "spine1" | "spine02") => "chest",
            ("", "upperchest" | "spine2" | "spine03") => "upperChest",
            ("", "neck" | "neck1" | "neck01") => "neck",
            ("", "head" | "head1") => "head",
            ("", "jaw") => "jaw",
            ("", _) => return None,
            (_, "eye") => "Eye",
            (_, "upperleg" | "upleg" | "thigh") => "UpperLeg",
            (_, "lowerleg" | "leg" | "knee" | "calf" | "shin") => "LowerLeg",
            (_, "foot" | "ankle") => "Foot",
            (_, "toes" | "toe" | "toebase" | "toe0" | "ball") => "Toes",
            (_, "shoulder" | "clavicle") => "Shoulder",
            (_, "upperarm" | "arm") => "UpperArm",
            (_, "lowerarm" | "forearm" | "elbow") => "LowerArm",
            (_, "hand" | "wrist") => "Hand",
            (_, finger) => return Self::guess_finger(side, finger),
        };
        Self::from_name(&format!("{side}{bone}"))
    }

    fn guess_finger(side: &str, name: &str) -> Option<Self> {
        const FINGERS: [(&str, &str); 6] = [
            ("thumb", "Thumb"),
            ("index", "Index"),
            ("middle", "Middle"),
            ("ring", "Ring"),
            ("little", "Little"),
            ("pinky", "Little"),
        ];
        let name = name.strip_prefix("hand").unwrap_or(name);
        let is_finger = |name: &&str| FINGERS.iter().any(|(finger, _)| name.starts_with(finger));
        let name = name.strip_prefix('f').filter(is_finger).unwrap_or(name);
        // Some rigs count the fingers: `finger1` is the first bone of the index finger and `finger12` its last.
        if let Some(digits) = name.strip_prefix("finger").filter(|digits| digits.len() <= 2) {
            let mut digits = digits.bytes().map(|digit| digit.wrapping_sub(b'0') as usize);
            let finger = FINGERS.get(digits.next()?)?.1;
            let joints =
                if finger == "Thumb" { ["Metacarpal", "Proximal", "Distal"] } else { ["Proximal", "Intermediate", "Distal"] };
            return Self::from_name(&format!("{side}{finger}{}", joints.get(digits.next().unwrap_or(0))?));
        }
        let (finger, joint) = FINGERS.iter().find_map(|(prefix, finger)| Some((*finger, name.strip_prefix(prefix)?)))?;
        let joint = match (finger, joint) {
            ("Thumb", "metacarpal" | "1" | "01") => "Metacarpal",
            ("Thumb", "proximal" | "intermediate" | "2" | "02") => "Proximal",
            (_, "proximal" | "1" | "01") => "Proximal",
            (_, "intermediate" | "2" | "02") => "Intermediate",
            (_, "distal" | "3" | "03") => "Distal",
            _ => return None,
        };
        Self::from_name(&format!("{side}{finger}{joint}"))
    }
}

/// Words that programs and rigs put before every bone.
const PREFIXES: [&str; 9] = ["def", "bip", "bip01", "bip001", "valvebiped", "cc", "base", "j", "c"];

/// Splits a bone's name into `left`, `right` or nothing, and the rest in small letters.
fn split_side(name: &str) -> (&'static str, String) {
    let lower = name.to_lowercase();
    let words = lower.rsplit(':').next().unwrap_or_default().split(|c: char| !c.is_alphanumeric());
    let mut words: Vec<&str> = words.filter(|word| !word.is_empty()).collect();
    while words.len() > 1 && PREFIXES.contains(&words[0]) {
        words.remove(0);
    }
    let joined = words.concat();
    let without = |side: &str| words.iter().filter(|word| **word != side).copied().collect::<String>();
    if let Some(rest) = joined.strip_prefix("left") {
        ("left", rest.to_owned())
    } else if let Some(rest) = joined.strip_prefix("right") {
        ("right", rest.to_owned())
    } else if words.contains(&"l") {
        ("left", without("l"))
    } else if words.contains(&"r") {
        ("right", without("r"))
    } else {
        ("", joined)
    }
}

/// Finds the human bones of a skeleton by their names, and by their places where the names leave gaps.
pub fn recognise(bones: &[(&str, Option<usize>)]) -> HumanMap {
    use HumanBone::*;
    let mut human = HumanMap::default();
    let above = |bone: usize| std::iter::successors(Some(bone), |&bone| bones[bone].1).take(bones.len());
    for (i, (name, _)) in bones.iter().enumerate() {
        if let Some(bone) = HumanBone::guess(name) {
            human[bone].get_or_insert(i);
        }
    }

    // `Left leg` and `Left knee` are a thigh and a shin, but `LeftUpLeg` and `LeftLeg` are, too.
    for (upper, lower) in [(LeftUpperLeg, LeftLowerLeg), (RightUpperLeg, RightLowerLeg)] {
        let below =
            |bone: usize| (0..bones.len()).find(|&i| bones[i].1 == Some(bone) && HumanBone::guess(bones[i].0) == Some(lower));
        if human[upper].is_none()
            && let Some((leg, knee)) = human[lower].and_then(|leg| Some((leg, below(leg)?)))
        {
            (human[upper], human[lower]) = (Some(leg), Some(knee));
        }
    }
    for (i, (_, parent)) in bones.iter().enumerate() {
        fill_finger(&mut human, bones, i, *parent);
    }
    if human[Hips].is_none()
        && let (Some(left), Some(right)) = (human[LeftUpperLeg], human[RightUpperLeg])
    {
        human[Hips] = above(left).skip(1).find(|&bone| above(right).any(|other| other == bone));
        // Some rigs begin to count the spine at the hips.
        human[Spine] = human[Spine].filter(|spine| Some(*spine) != human[Hips]);
    }
    if let (Some(hips), Some(end), None) = (human[Hips], human[Neck].or(human[Head]), human[Spine])
        && above(end).any(|bone| bone == hips)
    {
        let mut spine: Vec<usize> = above(end).skip(1).take_while(|&bone| bone != hips).collect();
        spine.reverse();
        human[Spine] = spine.first().copied();
        human[Chest] = spine.get(1).copied();
        human[UpperChest] = spine.last().copied().filter(|_| spine.len() > 2);
    }
    human
}

/// Takes the bones of a finger in their order, whatever their numbers are. `first` may be where one starts.
fn fill_finger(human: &mut HumanMap, bones: &[(&str, Option<usize>)], first: usize, parent: Option<usize>) {
    const FINGERS: [(&str, &str); 6] = [
        ("thumb", "Thumb"),
        ("index", "Index"),
        ("middle", "Middle"),
        ("ring", "Ring"),
        ("little", "Little"),
        ("pinky", "Little"),
    ];
    let finger_of = |bone: usize| {
        let (side, rest) = split_side(bones[bone].0);
        let rest = rest.strip_prefix("hand").unwrap_or(&rest);
        let is_joint =
            !["metacarpal", "end", "tip", "nub"].iter().any(|word| rest.ends_with(word)) || rest.starts_with("thumbmeta");
        let finger = FINGERS.iter().find(|(word, _)| rest.starts_with(word)).filter(|_| is_joint && !side.is_empty())?;
        Some((side, finger.1))
    };
    let Some((side, finger)) = finger_of(first) else { return };
    if parent.is_some_and(|parent| finger_of(parent) == Some((side, finger))) {
        return;
    }
    let mut chain = vec![first];
    while let Some(next) = (0..bones.len()).find(|&i| bones[i].1 == chain.last().copied() && finger_of(i) == Some((side, finger)))
    {
        chain.push(next);
    }
    let joints = if finger == "Thumb" { ["Metacarpal", "Proximal", "Distal"] } else { ["Proximal", "Intermediate", "Distal"] };
    let joints = joints.map(|joint| HumanBone::from_name(&format!("{side}{finger}{joint}")).expect("every finger has these"));
    // Only where the names of the joints say nothing. A thumb may have just two of them.
    if chain.len() >= 2 && joints.iter().filter(|joint| human[**joint].is_some()).count() < chain.len().min(3) {
        for (i, joint) in joints.into_iter().enumerate() {
            human[joint] = chain.get(i).copied();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::HumanBone::{self, *};
    use super::recognise;

    #[test]
    fn guesses_common_rigs() {
        for (name, bone) in [
            ("mixamorig:LeftForeArm", LeftLowerArm),
            ("mixamorig:RightHandPinky2", RightLittleIntermediate),
            ("Upper Leg.L", LeftUpperLeg),
            ("shoulder_R", RightShoulder),
            ("Left wrist", LeftHand),
            ("Thumb Proximal.R", RightThumbProximal),
            ("Hips", Hips),
            ("ValveBiped.Bip01_L_Forearm", LeftLowerArm),
            ("Bip001 R Finger12", RightIndexDistal),
            ("DEF-upper_arm.L", LeftUpperArm),
            ("DEF-f_index.01.R", RightIndexProximal),
            ("spine_03", UpperChest),
            ("ball_l", LeftToes),
        ] {
            assert_eq!(HumanBone::guess(name), Some(bone), "{name}");
        }
        assert_eq!(HumanBone::guess("Tail.001"), None);
        assert_eq!(HumanBone::guess("DEF-upper_arm.L.001"), None);
    }

    #[test]
    fn finds_bones_by_their_place() {
        let bones = [
            ("DEF-spine", None),
            ("DEF-spine.001", Some(0)),
            ("DEF-spine.002", Some(1)),
            ("Neck", Some(2)),
            ("Head", Some(3)),
            ("Left leg", Some(0)),
            ("Left knee", Some(5)),
            ("Right leg", Some(0)),
            ("Right knee", Some(7)),
            ("L_IndexFinger0", Some(2)),
            ("L_IndexFinger1", Some(9)),
            ("L_IndexFinger2", Some(10)),
        ];
        let human = recognise(&bones);
        for (bone, place) in [
            (Hips, 0),
            (Spine, 1),
            (Chest, 2),
            (Head, 4),
            (LeftUpperLeg, 5),
            (LeftLowerLeg, 6),
            (RightUpperLeg, 7),
            (LeftIndexProximal, 9),
            (LeftIndexDistal, 11),
        ] {
            assert_eq!(human[bone], Some(place), "{bone:?}");
        }
        assert_eq!(human[UpperChest], None);
    }
}
