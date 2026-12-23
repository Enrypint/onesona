//! The humanoid skeleton that connects avatars and games. Names and order follow VRM 1.0.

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

    /// Recognises the bone names used by Mixamo, Blender, Unity and VRChat rigs.
    pub fn guess(name: &str) -> Option<Self> {
        let lower = name.to_lowercase();
        let words: Vec<&str> =
            lower.rsplit(':').next()?.split(|c: char| !c.is_alphanumeric()).filter(|word| !word.is_empty()).collect();
        let joined = words.concat();
        let without = |side: &str| words.iter().filter(|word| **word != side).copied().collect::<String>();

        let (side, rest) = if let Some(rest) = joined.strip_prefix("left") {
            ("left", rest.to_owned())
        } else if let Some(rest) = joined.strip_prefix("right") {
            ("right", rest.to_owned())
        } else if words.contains(&"l") {
            ("left", without("l"))
        } else if words.contains(&"r") {
            ("right", without("r"))
        } else {
            ("", joined)
        };

        let bone = match (side, rest.as_str()) {
            ("", "hips" | "hip" | "pelvis") => "hips",
            ("", "spine") => "spine",
            ("", "chest" | "spine1") => "chest",
            ("", "upperchest" | "spine2") => "upperChest",
            ("", "neck") => "neck",
            ("", "head") => "head",
            ("", "jaw") => "jaw",
            ("", _) => return None,
            (_, "eye") => "Eye",
            (_, "upperleg" | "upleg" | "thigh") => "UpperLeg",
            (_, "lowerleg" | "leg" | "knee" | "calf" | "shin") => "LowerLeg",
            (_, "foot" | "ankle") => "Foot",
            (_, "toes" | "toe" | "toebase") => "Toes",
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
        let (finger, joint) = FINGERS.iter().find_map(|(prefix, finger)| Some((*finger, name.strip_prefix(prefix)?)))?;
        let joint = match (finger, joint) {
            ("Thumb", "metacarpal" | "1") => "Metacarpal",
            ("Thumb", "proximal" | "intermediate" | "2") => "Proximal",
            (_, "proximal" | "1") => "Proximal",
            (_, "intermediate" | "2") => "Intermediate",
            (_, "distal" | "3") => "Distal",
            _ => return None,
        };
        Self::from_name(&format!("{side}{finger}{joint}"))
    }
}

#[cfg(test)]
mod tests {
    use super::HumanBone::{self, *};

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
        ] {
            assert_eq!(HumanBone::guess(name), Some(bone), "{name}");
        }
        assert_eq!(HumanBone::guess("Tail.001"), None);
    }
}
