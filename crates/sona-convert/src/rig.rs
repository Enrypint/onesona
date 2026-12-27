//! Finds out what the bones and blend shapes of a model are for.

use sona::HumanBone;
use sona::human::recognise;

use crate::scene::{Humans, Scene};

const OPEN_MOUTH: [&str; 9] = ["aa", "vrc.v_aa", "vrc.v.aa", "v_aa", "viseme_aa", "jawopen", "mouth_open", "mouthopen", "あ"];
const CLOSED_EYES: [&str; 8] =
    ["blink", "vrc.blink", "blink_both", "eyes_closed", "eyesclosed", "eye_close", "eyeclosed", "まばたき"];

/// The human bones of a model: the `known` ones, or those that the engine recognises.
pub fn humans(scene: &Scene, known: &[(HumanBone, usize)]) -> Humans {
    if !known.is_empty() {
        return known.iter().copied().collect();
    }
    // A mesh can have the name of a bone, too.
    let moving = scene.moving();
    let is_mesh = |node: usize| !moving.contains(&node) && scene.meshes.iter().any(|mesh| mesh.node == node);
    let bones: Vec<_> =
        scene.nodes.iter().enumerate().map(|(i, node)| (if is_mesh(i) { "" } else { &*node.name }, node.parent)).collect();
    let human = recognise(&bones);
    HumanBone::ALL.iter().filter_map(|&bone| Some((bone, human[bone]?))).collect()
}

/// Names of blend shapes that the engine moves by itself, with the model's shapes that do the same.
pub fn faces(scene: &Scene, mouth: Option<String>, blink: Option<String>) -> Vec<(&'static str, Vec<String>)> {
    let all = || scene.meshes.iter().flat_map(|mesh| &mesh.shape.shapes).map(|shape| &shape.name);
    let find = |usual: &[&str]| usual.iter().find_map(|usual| all().find(|name| name.to_lowercase() == *usual)).cloned();
    let sides = |usual: &[[&str; 2]]| {
        let pair = usual.iter().find_map(|[left, right]| Some(vec![find(&[left])?, find(&[right])?]));
        pair.unwrap_or_default()
    };
    let mouth = mouth.or_else(|| find(&OPEN_MOUTH));
    let blink = blink.or_else(|| find(&CLOSED_EYES)).map_or_else(
        || {
            sides(&[
                ["eyeblinkleft", "eyeblinkright"],
                ["blinkleft", "blinkright"],
                ["blink_l", "blink_r"],
                ["blink.l", "blink.r"],
            ])
        },
        |blink| vec![blink],
    );
    let faces = [("aa", mouth.into_iter().collect()), ("blink", blink)];
    faces.into_iter().filter(|(name, from): &(&str, Vec<String>)| !from.is_empty() && !all().any(|shape| shape == name)).collect()
}
