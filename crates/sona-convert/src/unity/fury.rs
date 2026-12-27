//! VRCFury, a tool that many authors use. What it adds to an avatar, such as buttons, animators, and clothes on the bones of a
//! body, comes into being only when the avatar is uploaded.

use std::collections::HashMap;

use glam::DAffine3;
use sona::HumanBone;

use super::notes;
use super::yaml::Value;
use crate::scene::{Humans, Place, Scene};

/// Unity's order of the human bones without the fingers, which follow side by side.
const BONES: [&str; 24] = [
    "Hips",
    "LeftUpperLeg",
    "RightUpperLeg",
    "LeftLowerLeg",
    "RightLowerLeg",
    "LeftFoot",
    "RightFoot",
    "Spine",
    "Chest",
    "Neck",
    "Head",
    "LeftShoulder",
    "RightShoulder",
    "LeftUpperArm",
    "RightUpperArm",
    "LeftLowerArm",
    "RightLowerArm",
    "LeftHand",
    "RightHand",
    "LeftToes",
    "RightToes",
    "LeftEye",
    "RightEye",
    "Jaw",
];
const FINGERS: [&str; 5] = ["Thumb", "Index", "Middle", "Ring", "Little"];
const PARTS: [&str; 3] = ["Proximal", "Intermediate", "Distal"];
/// Parts can hold themselves when somebody edits the files.
const DEEPEST: usize = 16;

/// One thing that VRCFury does.
pub struct Fury {
    /// The component that it is written in, by its place among all of them.
    pub component: usize,
    pub node: usize,
    pub kind: String,
    /// Its settings. Parts of them have their kind as `class`, and things of the scene are nodes, as `node`.
    pub settings: Value,
}

/// Reads what a component does. `node_of` finds the things that it names by their numbers.
pub fn read(body: &Value, component: usize, node: usize, node_of: &dyn Fn(i64) -> Option<usize>) -> Vec<Fury> {
    let parts = body.get("references").get("RefIds").list().iter();
    let parts: HashMap<&str, &Value> = parts.map(|part| (part.get("rid").text(), part)).collect();
    let all = body.get("config").get("features").list().iter().chain([body.get("content")]);
    let all = all.filter(|part| parts.contains_key(part.get("rid").text())).map(|part| settled(part, &parts, node_of, 0));
    all.map(|settings| Fury { component, node, kind: settings.get("class").text().to_owned(), settings }).collect()
}

/// Puts nodes in the place of the numbers that name them.
pub fn with_nodes(value: &Value, node_of: &dyn Fn(i64) -> Option<usize>) -> Value {
    settled(value, &HashMap::new(), node_of, 0)
}

/// Puts the parts where they are named, and nodes in the place of numbers.
fn settled(value: &Value, parts: &HashMap<&str, &Value>, node_of: &dyn Fn(i64) -> Option<usize>, depth: usize) -> Value {
    if depth > DEEPEST {
        return Value::Map(Vec::new());
    }
    let settled = |value: &Value| settled(value, parts, node_of, depth + 1);
    match value {
        Value::Map(entries) => match parts.get(value.get("rid").text()) {
            Some(part) => {
                let kind = ("class".to_owned(), part.get("type").get("class").clone());
                let data = part.get("data").entries().iter().map(|(name, value)| (name.clone(), settled(value)));
                Value::Map([kind].into_iter().chain(data).collect())
            }
            None if value.has("fileID") && value.guid().is_empty() && !value.has("objRef") => {
                let node = node_of(value.id()).map(|node| ("node".to_owned(), Value::Text(node.to_string())));
                Value::Map(node.into_iter().collect())
            }
            None => Value::Map(entries.iter().map(|(name, value)| (name.clone(), settled(value))).collect()),
        },
        Value::List(list) => Value::List(list.iter().map(settled).collect()),
        text => text.clone(),
    }
}

impl Fury {
    pub fn is(&self, name: &str) -> bool {
        self.settings.get(name).text() == "1"
    }
}

/// The node that settled settings name.
pub fn node(value: &Value) -> Option<usize> {
    value.get("node").text().parse().ok()
}

/// The file that settings name. Newer versions of the tool keep more than one way to it.
pub fn file(value: &Value) -> &Value {
    let newer = value.get("objRef");
    if newer.guid().is_empty() { value } else { newer }
}

/// Hangs a piece of clothing on the bones of the body, as `ArmatureLink` says.
pub fn link(fury: &Fury, scene: &mut Scene, humans: &Humans) {
    let settings = &fury.settings;
    let Some(own) = node(settings.get("propBone")) else { return };
    let targets = settings.get("linkTo").list().iter().filter_map(|target| {
        let start = match target {
            target if target.get("useBone").text() == "1" => *humans.get(&bone(target.get("bone"))?)?,
            target => node(target.get("obj"))?,
        };
        let steps = target.get("offset").text().split('/').filter(|step| !step.is_empty());
        steps.into_iter().try_fold(start, |node, step| child(scene, node, step))
    });
    let older = || humans.get(&bone(settings.get("boneOnAvatar"))?).copied();
    let Some(target) = targets.collect::<Vec<_>>().first().copied().or_else(older) else { return };

    // Older versions name the way in which it is done. Two of them go through all bones, and one lets the skin decide.
    let is_worn = |scene: &Scene| scene.meshes.iter().any(|mesh| mesh.joints.iter().any(|(joint, _)| *joint == own));
    let is_deep = match settings.get("linkMode").text() {
        _ if settings.has("recursive") => fury.is("recursive"),
        "0" | "1" => true,
        "2" | "3" => false,
        _ => is_worn(scene),
    };
    let aligns =
        |axis: &str| if settings.has(axis) { fury.is(axis) } else { is_deep && settings.get("keepBoneOffsets2").text() != "1" };
    let [moves, turns, scales] = ["alignPosition", "alignRotation", "alignScale"].map(aligns);

    let suffix = settings.get("removeBoneSuffix").text();
    let mut pairs = vec![(own, target)];
    for i in 0.. {
        let Some(&(own, target)) = pairs.get(i).filter(|_| is_deep) else { break };
        let children = (0..scene.nodes.len()).filter(|&node| scene.nodes[node].parent == Some(own) && node != target);
        let twin = |node: usize| {
            let name = &scene.nodes[node].name;
            child(scene, target, &if suffix.is_empty() { name.clone() } else { name.replace(suffix, "") })
        };
        let twins: Vec<_> = children.filter_map(|node| Some((node, twin(node).filter(|twin| *twin != node)?))).collect();
        pairs.extend(twins);
    }
    let worlds = scene.worlds(false);
    for (own, target) in pairs {
        let mut above = std::iter::successors(Some(target), |&node| scene.nodes[node].parent).take(scene.nodes.len());
        if above.any(|node| node == own) {
            continue;
        }
        let (scale, rotation, position) = (worlds[target].inverse() * worlds[own]).to_scale_rotation_translation();
        let (usual, mut place) = (Place::default(), Place { position, rotation, scale });
        if moves {
            place.position = usual.position;
        }
        if turns {
            place.rotation = usual.rotation;
        }
        if scales {
            place.scale = usual.scale;
        }
        let place = if place.matrix().is_finite() { place } else { usual };
        scene.hang(own, target, place);
        // What the bone would move, the one of the body moves from now on.
        let way: DAffine3 = place.matrix();
        for (joint, to_bone) in scene.meshes.iter_mut().flat_map(|mesh| &mut mesh.joints).filter(|(joint, _)| *joint == own) {
            (*joint, *to_bone) = (target, way * *to_bone);
        }
    }
}

fn child(scene: &Scene, node: usize, name: &str) -> Option<usize> {
    scene.nodes.iter().position(|child| child.parent == Some(node) && child.name == name)
}

/// The human bone with one of Unity's numbers.
fn bone(number: &Value) -> Option<HumanBone> {
    let number: usize = number.text().parse().ok()?;
    let name = match number {
        0..24 => BONES[number].to_owned(),
        24..54 => {
            let (side, finger) = ((number - 24) / 15, (number - 24) % 15);
            format!("{}{}{}", ["Left", "Right"][side], FINGERS[finger / 3], PARTS[finger % 3])
        }
        54 => "UpperChest".to_owned(),
        _ => return None,
    };
    notes::human(&name)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn bones_have_unitys_numbers() {
        let of = |number: &str| bone(&Value::Text(number.into()));
        assert_eq!([of("0"), of("10"), of("18")], [HumanBone::Hips, HumanBone::Head, HumanBone::RightHand].map(Some));
        assert_eq!([of("27"), of("53")], [HumanBone::LeftIndexProximal, HumanBone::RightLittleDistal].map(Some));
        assert_eq!((of("54"), of("55"), of("")), (Some(HumanBone::UpperChest), None, None));
    }
}
