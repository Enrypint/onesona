//! Translates the physics of VRChat and of the older Dynamic Bone. Where there are none, names such as `Tail` tell what swings.

use std::collections::{BTreeMap, HashMap};

use glam::{DAffine3, DQuat, DVec3, EulerRot, Quat, Vec3};
use sona::HumanBone;
use sona::manifest::{Along, ColliderSettings, ColliderShape, Fork, Limit, LimitShape, Manifest, SpringSettings};

use crate::scene::{Body, Humans, Scene};
use crate::unity::stage::{Bumper, Swing};
use crate::unity::yaml::Value;

/// Bones of a chain that a curve is read for. Between them the engine goes straight.
const MOST_NUMBERS: usize = 16;
/// Gravity that turns a bone this far down leaves nothing to turn.
const HANGING: f64 = 0.95;
/// Both kinds of physics keep a rest of the bounce away from an endless one.
const BOUNCIEST: f64 = 0.99;

/// Names of what swings, the clearest ones first, because a tail of hair is hair. With them the stiffness, drag and gravity
/// that suit it, and the angle that it does not leave.
const SOFT: [(&[&str], [f32; 3], Option<f32>); 5] = [
    (&["ear", "ears", "kemomimi"], [0.25, 0.5, 0.0], Some(35.0)),
    (
        &[
            "hair", "bangs", "ponytail", "twintail", "pigtail", "braid", "fringe", "mane", "ahoge", "whisker", "whiskers",
            "tongue", "antenna", "feather", "fluff",
        ],
        [0.2, 0.45, 0.0],
        Some(45.0),
    ),
    (&["tail", "tails", "sippo", "shippo"], [0.12, 0.35, 0.0], Some(60.0)),
    (
        &["skirt", "ribbon", "scarf", "cape", "cloak", "sleeve", "tassel", "string", "strap", "necktie", "coat", "dress", "bell"],
        [0.12, 0.45, 0.06],
        Some(60.0),
    ),
    (&["breast", "breasts", "boob", "boobs", "belly"], [0.25, 0.3, 0.0], Some(15.0)),
];

/// What swings, in the terms of a scene.
pub struct Chain {
    pub node: usize,
    pub settings: SpringSettings,
    skip: Vec<usize>,
    hits: Vec<usize>,
    /// Where the last bones end, as [`SpringSettings::end`] but with the scale of the scene.
    end: Option<DVec3>,
    /// The thickness has the scale of the scene as well. What is guessed is in metres.
    is_guess: bool,
}

pub fn chains(scene: &Scene, humans: &Humans, swings: &[Swing], bumpers: &[Bumper]) -> Vec<Chain> {
    let children = children(scene);
    let moving = scene.moving();
    let mut chains = if swings.is_empty() { guess(scene, humans, &children) } else { Vec::new() };
    for swing in swings {
        let skip: Vec<usize> = swing.skip.iter().copied().flatten().collect();
        let is_on = |bumper: &usize| !bumpers[*bumper].is_off;
        let depth = depth(&children, swing.node, &skip);
        chains.push(Chain {
            skip,
            hits: swing.hits.iter().copied().flatten().filter(is_on).collect(),
            ..translate(swing, scene, depth)
        });
    }
    let mut taken = vec![false; scene.nodes.len()];
    chains.retain(|chain| {
        let moves = below(&children, chain.node, &chain.skip).iter().any(|node| moving.contains(node));
        moves && !std::mem::replace(&mut taken[chain.node], true)
    });
    chains
}

/// The nodes that have to be bones for the physics, even if they move nothing.
pub fn nodes(scene: &Scene, chains: &[Chain], bumpers: &[Bumper]) -> Vec<usize> {
    let children = children(scene);
    let hit = chains.iter().flat_map(|chain| &chain.hits).map(|&bumper| bumpers[bumper].node);
    chains.iter().flat_map(|chain| below(&children, chain.node, &chain.skip)).chain(hit).collect()
}

/// Writes physics for the bones that the scene has become.
pub fn write(
    chains: Vec<Chain>,
    bumpers: &[Bumper],
    (scene, humans): (&Scene, &Humans),
    (body, bone_of): (&Body, &HashMap<usize, usize>),
    manifest: &mut Manifest,
) {
    let name = |node: &usize| bone_of.get(node).map(|&bone| body.bones[bone].name.clone());
    // Human bones go by the name that all avatars have for them.
    let known = |node: &usize| {
        let human = HumanBone::ALL.iter().find(|human| humans.get(human) == Some(node));
        human.map(|human| human.name().to_owned()).or_else(|| name(node))
    };
    // A bone may have another name than its node, because no two bones have the same.
    let title = |node: usize, taken: &dyn Fn(&String) -> bool| {
        let name = &scene.nodes[node].name;
        let mut names = (1..).map(|i| if i == 1 { name.clone() } else { format!("{name} {i}") });
        names.find(|name| !taken(name)).expect("numbers do not end")
    };
    // Bones have no scale and may have lost a mirrored axis.
    let to_bone = |node: usize| {
        DAffine3::from_quat(body.bones[bone_of[&node]].rotation.inverse()) * DAffine3::from_mat3(body.worlds[node].matrix3)
    };
    let mut names: BTreeMap<usize, String> = BTreeMap::new();
    for &bumper in chains.iter().flat_map(|chain| &chain.hits) {
        if names.contains_key(&bumper) {
            continue;
        }
        let Bumper { node, settings, .. } = &bumpers[bumper];
        let Some(bone) = known(node) else { continue };
        let free = title(*node, &|name| manifest.colliders.contains_key(name));
        manifest.colliders.insert(free.clone(), ColliderSettings { bone, ..collider(settings, to_bone(*node)) });
        names.insert(bumper, free);
    }
    for Chain { node, settings, skip, hits, end, is_guess } in chains {
        let Some(bone) = known(&node) else { continue };
        let to_bone = to_bone(node);
        let size = to_bone.matrix3.determinant().abs().cbrt() as f32;
        let spring = SpringSettings {
            skip: skip.iter().filter_map(name).collect(),
            end: end.map(|end| round(to_bone.transform_vector3(end).as_vec3(), 1e4)),
            radius: each(&settings.radius, if is_guess { 1.0 } else { size }),
            colliders: hits.iter().filter_map(|hit| names.get(hit).cloned()).collect(),
            bone,
            ..settings
        };
        let free = title(node, &|name| manifest.springs.contains_key(name));
        manifest.springs.insert(free, spring);
    }
}

fn children(scene: &Scene) -> Vec<Vec<usize>> {
    let mut children = vec![Vec::new(); scene.nodes.len()];
    for (i, node) in scene.nodes.iter().enumerate() {
        node.parent.into_iter().for_each(|parent| children[parent].push(i));
    }
    children
}

/// A node with everything on it but what is skipped.
fn below(children: &[Vec<usize>], node: usize, skip: &[usize]) -> Vec<usize> {
    let mut found = vec![node];
    let mut next = 0;
    while let Some(&node) = found.get(next).filter(|_| found.len() <= children.len()) {
        found.extend(children[node].iter().filter(|child| !skip.contains(child)));
        next += 1;
    }
    found
}

/// How many bones the longest way from a node to its last child has.
fn depth(children: &[Vec<usize>], node: usize, skip: &[usize]) -> usize {
    let mut level = vec![node];
    let mut depth = 0;
    while !level.is_empty() && depth < children.len() {
        level = level.iter().flat_map(|&node| &children[node]).copied().filter(|child| !skip.contains(child)).collect();
        depth += 1;
    }
    depth
}

fn guess(scene: &Scene, humans: &Humans, children: &[Vec<usize>]) -> Vec<Chain> {
    let moving = scene.moving();
    let is_human = |node: usize| humans.iter().any(|(human, bone)| *human != HumanBone::Jaw && *bone == node);
    let mut chains: Vec<Chain> = Vec::new();
    for (node, soft) in scene.nodes.iter().enumerate().filter_map(|(i, node)| Some((i, soft(&node.name)?))) {
        let mut above = std::iter::successors(scene.nodes[node].parent, |&node| scene.nodes[node].parent).take(scene.nodes.len());
        if is_human(node) || above.any(|node| chains.iter().any(|chain| chain.node == node)) {
            continue;
        }
        let &(_, [stiffness, drag, gravity], angle) = soft;
        let all = below(children, node, &[]);
        // Tips without a mesh tell where the last bone points. They do not swing themselves.
        let has_tips = all.len() > 1 && all.iter().filter(|&&node| children[node].is_empty()).all(|tip| !moving.contains(tip));
        let settings = SpringSettings {
            stiffness: stiffness.into(),
            drag: drag.into(),
            gravity: gravity.into(),
            limit: angle.map(|angle| Limit { angle: angle.into(), ..Limit::default() }),
            ..SpringSettings::default()
        };
        chains.push(Chain {
            node,
            settings,
            skip: Vec::new(),
            hits: Vec::new(),
            end: has_tips.then_some(DVec3::ZERO),
            is_guess: true,
        });
    }
    chains
}

fn soft(name: &str) -> Option<&'static (&'static [&'static str], [f32; 3], Option<f32>)> {
    let words = words(name);
    SOFT.iter().find(|(names, ..)| words.iter().any(|word| names.contains(&word.as_str())))
}

/// Both kinds of physics count from 0 to 1 and in steps of 1/60 of a second, as the engine does.
fn translate(swing: &Swing, scene: &Scene, bones: usize) -> Chain {
    let from = &swing.settings;
    let number = |key: &str, usual: f64| from.get(key).number().filter(|number| number.is_finite()).unwrap_or(usual);
    let is_new = from.has("pull");
    let has_length = number("m_EndLength", 0.0) > 0.0;
    let end =
        if is_new { Some(vector(from.get("endpointPosition"))) } else { (!has_length).then(|| vector(from.get("m_EndOffset"))) };
    // The last bone only shows where the one before it points, unless it has an end of its own.
    let count = (bones - usize::from(end == Some(DVec3::ZERO))).clamp(1, MOST_NUMBERS);
    let places: Vec<f64> = (0..count).map(|i| i as f64 / (count - 1).max(1) as f64).collect();
    // A setting along the chain. Curves are factors.
    let along = |key: &str, usual: f64| -> Vec<f64> {
        let curve = from.get(&if is_new { format!("{key}Curve") } else { format!("{key}Distrib") });
        places.iter().map(|&place| number(key, usual) * read(curve, place)).collect()
    };
    let mean = |numbers: Vec<f64>| (numbers.iter().sum::<f64>() / numbers.len() as f64) as f32;
    if !is_new {
        let gravity = from.get("m_Gravity").get("y").number().unwrap_or_default();
        let scale = scene.nodes[swing.node].place.position.length().max(1e-3);
        let [stiffness, hold] = ["m_Elasticity", "m_Stiffness"].map(|key| along(key, 0.1));
        let damping = along("m_Damping", 0.1);
        let settings = SpringSettings {
            drag: list(stiffness.iter().zip(&damping).map(|(pull, damping)| 1.0 - (1.0 - pull) * (1.0 - damping))),
            stiffness: list(stiffness.into_iter()),
            gravity: list([-gravity / scale].into_iter()),
            falloff: 1.0.into(),
            calm: mean(along("m_Inert", 0.0)),
            radius: exactly(along("m_Radius", 0.0)),
            // It keeps the end of a bone within this distance of its place.
            limit: Some(Limit {
                angle: list(hold.iter().map(|hold| 2.0 * (1.0 - hold.clamp(0.0, 1.0)).asin().to_degrees())),
                ..Limit::default()
            }),
            fork: Fork::Still,
            ..SpringSettings::default()
        };
        return Chain { node: swing.node, settings, skip: Vec::new(), hits: Vec::new(), end, is_guess: false };
    }

    let is = |key: &str, choice: &str| from.get(key).text() == choice;
    let (is_advanced, is_later) = (is("integrationType", "1"), is("version", "1"));
    let [pulls, springs, holds, gravities] =
        [("pull", 0.2), ("spring", 0.2), ("stiffness", 0.2), ("gravity", 0.0)].map(|(key, usual)| along(key, usual));
    let falloffs = along("gravityFalloff", 0.0);
    let steps: Vec<[f64; 4]> = (0..count)
        .map(|i| {
            let (pull, spring, gravity) = (pulls[i].clamp(0.0, 1.0), springs[i].clamp(0.0, 1.0), gravities[i]);
            let hold = if is_later { holds[i].clamp(0.0, 1.0) } else { holds[i].max(0.0) / (1.0 + holds[i].max(0.0)) };
            let (share, kept, hold) = if is_advanced {
                (1.0 - hold, spring * (1.0 - pull) * (1.0 - hold), hold)
            } else {
                (1.0 - spring.min(BOUNCIEST), spring.min(BOUNCIEST), 0.0)
            };
            let (pull, gravity) = if is_later { turned_down(pull, gravity, falloffs[i]) } else { (pull, gravity) };
            [pull * share, 1.0 - kept, hold, gravity * share]
        })
        .collect();
    let immobile = shorter(mean(along("immobile", 0.0)).clamp(0.0, 1.0));
    let (calm, follow) = if is("immobileType", "1") { (immobile, 0.0) } else { (0.0, immobile) };
    let shape = match from.get("limitType").text() {
        "1" => Some(LimitShape::Cone),
        "2" => Some(LimitShape::Hinge),
        "3" => Some(LimitShape::Window),
        _ => None,
    };
    // Where a skirt may go often begins in the middle of it.
    let turns: Vec<[f32; 3]> = places
        .iter()
        .map(|&place| {
            let angle = |axis: &str| {
                let number = from.get("limitRotation").get(&axis.to_lowercase()).number().unwrap_or_default();
                number * read(from.get(&format!("limitRotation{axis}Curve")), place)
            };
            turn(["X", "Y", "Z"].map(angle))
        })
        .collect();
    let limit = shape.map(|shape| Limit {
        shape,
        angle: list(along("maxAngleX", 45.0).into_iter()),
        side: list(along("maxAngleZ", 45.0).into_iter()),
        rotation: std::array::from_fn(|axis| list(turns.iter().map(|turn| turn[axis] as f64))),
    });
    let settings = SpringSettings {
        stiffness: list(steps.iter().map(|step| step[0])),
        drag: list(steps.iter().map(|step| step[1])),
        hold: list(steps.iter().map(|step| step[2])),
        gravity: list(steps.iter().map(|step| step[3])),
        falloff: list(falloffs.into_iter()),
        calm,
        follow,
        radius: exactly(along("radius", 0.0)),
        limit,
        fork: match from.get("multiChildType").text() {
            "1" => Fork::First,
            "2" => Fork::Middle,
            _ => Fork::Still,
        },
        ..SpringSettings::default()
    };
    Chain { node: swing.node, settings, skip: Vec::new(), hits: Vec::new(), end, is_guess: false }
}

/// Since version 1.1 gravity says how far a bone turns down, no matter how hard it is pulled back. Returns the pull back and the
/// weight that do the same.
fn turned_down(pull: f64, gravity: f64, falloff: f64) -> (f64, f64) {
    // With all strength and a falloff, gravity would throw the bone around.
    let down = gravity.abs().min(HANGING - 0.15 * (2.0 * falloff).clamp(0.0, 1.0));
    let even = (1.0 - down) / (1.0 - down).hypot(down);
    // Without its gravity in the rest pose, a bone is pulled back there with full strength.
    let pull = pull * (even + (1.0 - even) * falloff.clamp(0.0, 1.0));
    (pull, pull * down / (1.0 - down) * gravity.signum())
}

fn collider(from: &Value, to_bone: DAffine3) -> ColliderSettings {
    let number = |key: &str, usual: f64| from.get(key).number().filter(|number| number.is_finite()).unwrap_or(usual);
    let is_new = from.has("shapeType");
    let (shape, up) = if is_new {
        let shape = match from.get("shapeType").text() {
            "1" => ColliderShape::Capsule,
            "2" => ColliderShape::Plane,
            _ => ColliderShape::Sphere,
        };
        let turn = from.get("rotation");
        let [x, y, z, w] =
            ["x", "y", "z", "w"].map(|axis| turn.get(axis).number().unwrap_or(if axis == "w" { 1.0 } else { 0.0 }));
        (shape, DQuat::from_xyzw(x, -y, -z, w).normalize() * DVec3::Y)
    } else {
        let up = match from.get("m_Direction").text() {
            "0" => DVec3::NEG_X,
            "2" => DVec3::Z,
            _ => DVec3::Y,
        };
        (if from.has("m_Radius") { ColliderShape::Capsule } else { ColliderShape::Plane }, up)
    };
    let [radius, height, middle, inside] =
        if is_new { ["radius", "height", "position", "insideBounds"] } else { ["m_Radius", "m_Height", "m_Center", "m_Bound"] };
    let size = to_bone.matrix3.determinant().abs().cbrt();
    let up = to_bone.transform_vector3(up).as_vec3().normalize_or(Vec3::Y);
    let (x, y, z) = Quat::from_rotation_arc(Vec3::Y, up).to_euler(EulerRot::XYZ);
    ColliderSettings {
        shape,
        radius: shorter((number(radius, 0.0) * size) as f32),
        height: shorter((number(height, 0.0) * size) as f32),
        position: round(to_bone.transform_vector3(vector(from.get(middle))).as_vec3(), 1e4),
        rotation: round(Vec3::new(x, y, z).map(f32::to_degrees), 10.0),
        inside: from.get(inside).text() == "1",
        ..ColliderSettings::default()
    }
}

/// Unity's X axis points the other way.
fn vector(from: &Value) -> DVec3 {
    let [x, y, z] = ["x", "y", "z"].map(|axis| from.get(axis).number().filter(|number| number.is_finite()).unwrap_or_default());
    DVec3::new(-x, y, z)
}

/// Angles that VRChat applies in the order Z, Y, X, for an engine with X, Y, Z and the other X axis.
fn turn(degrees: [f64; 3]) -> [f32; 3] {
    let [x, y, z] = degrees.map(|angle| if angle.is_finite() { angle.to_radians() as f32 } else { 0.0 });
    let (x, y, z) = Quat::from_euler(EulerRot::ZYX, -z, -y, x).to_euler(EulerRot::XYZ);
    round(Vec3::new(x, y, z).map(f32::to_degrees), 10.0)
}

/// Reads one of Unity's curves. An empty one changes nothing.
fn read(curve: &Value, at: f64) -> f64 {
    let keys = curve.get("m_Curve").list();
    let number = |key: &Value, name: &str| key.get(name).number().unwrap_or_default();
    let (Some(first), Some(last)) = (keys.first(), keys.last()) else { return 1.0 };
    let Some(after) = keys.iter().position(|key| number(key, "time") > at) else { return number(last, "value") };
    let Some(before) = after.checked_sub(1).map(|before| &keys[before]) else { return number(first, "value") };
    let after = &keys[after];
    let span = number(after, "time") - number(before, "time");
    let t = (at - number(before, "time")) / span;
    let [from, to] = [before, after].map(|key| number(key, "value"));
    let [start, end] = [number(before, "outSlope") * span, number(after, "inSlope") * span];
    if !(start.is_finite() && end.is_finite()) {
        return from;
    }
    let (t2, t3) = (t * t, t * t * t);
    from * (2.0 * t3 - 3.0 * t2 + 1.0) + start * (t3 - 2.0 * t2 + t) + to * (3.0 * t2 - 2.0 * t3) + end * (t3 - t2)
}

/// One number if they are all the same.
fn list(numbers: impl Iterator<Item = f64>) -> Along {
    let numbers: Vec<f32> = numbers.map(|number| shorter(number as f32)).collect();
    if numbers.iter().all(|number| *number == numbers[0]) { numbers[0].into() } else { Along::Changing(numbers) }
}

/// Numbers that are not rounded yet, because the scale can still make them large.
fn exactly(numbers: Vec<f64>) -> Along {
    Along::Changing(numbers.into_iter().map(|number| number as f32).collect())
}

fn each(along: &Along, factor: f32) -> Along {
    match along {
        Along::Same(number) => shorter(number * factor).into(),
        Along::Changing(numbers) => list(numbers.iter().map(|number| (number * factor) as f64)),
    }
}

fn shorter(number: f32) -> f32 {
    (number * 1000.0).round() / 1000.0
}

fn round(vector: Vec3, steps: f32) -> [f32; 3] {
    vector.map(|number| (number * steps).round() / steps + 0.0).into()
}

/// The words of a name such as `Tail_01.L` or `LeftEar2`, in small letters and without numbers.
fn words(name: &str) -> Vec<String> {
    let mut words = vec![String::new()];
    let mut was_small = false;
    for letter in name.chars() {
        if !letter.is_alphabetic() || (letter.is_uppercase() && was_small) {
            words.push(String::new());
        }
        was_small = letter.is_lowercase();
        if letter.is_alphabetic() {
            words.last_mut().expect("there is always one").extend(letter.to_lowercase());
        }
    }
    words.retain(|word| !word.is_empty());
    words
}

#[cfg(test)]
mod tests {
    use super::words;

    #[test]
    fn splits_names() {
        assert_eq!(words("LeftEar2"), ["left", "ear"]);
        assert_eq!(words("Tail_01.L"), ["tail", "l"]);
        assert_eq!(words("Rear gear"), ["rear", "gear"]);
        assert_eq!(words("DEF-hair.001"), ["def", "hair"]);
    }
}
