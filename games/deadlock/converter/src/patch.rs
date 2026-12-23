//! Changes the hero's model file: other meshes, new bones, and the physics that swings them.

use std::fmt::Write as _;

use anyhow::{Context, Result};

use crate::fit::{Fitted, SwingJoint};
use crate::hero::{Bone, Model, Role, local};
use crate::kv3::Node;

/// What the game's own models say about soft parts, for heroes that have none.
const CLOTH: &str = r#"
	_class = "ClothParams"
	default_gravity_scale = 1.0
	add_world_collision_radius = 2.0
	local_force = 1.0
	quad_bend_tolerance = 0.05
	unitless_damping = true
	new_style = true
	add_stiffness_rods = true
"#;

/// Returns the new model file. `file_of` names the mesh file for what a mesh of the hero becomes.
pub fn patch(model: &Model, fitted: &Fitted, file_of: impl Fn(&Role) -> Option<String>) -> Result<String> {
    let mut edits = Vec::new();
    for mesh in &model.meshes {
        edits.extend(file_of(&mesh.role).map(|file| (mesh.place.clone(), format!("\"{file}\""))));
    }

    let old = model.bones.len();
    let root = &model.document.root;
    for (i, bone) in fitted.bones[..old].iter().enumerate() {
        let new: String = (old..fitted.bones.len())
            .filter(|&k| fitted.bones[k].parent == Some(i))
            .map(|k| bone_text(&fitted.bones, k))
            .collect();
        if !new.is_empty() {
            let node = root.of_class("Bone").find(|node| node.string("name") == bone.name).context("a bone got lost")?;
            edits.push(add_children(node, &new));
        }
    }

    let chains: String = fitted.swings.iter().map(|swing| chain_text(&fitted.bones, swing)).collect();
    if !chains.is_empty() {
        edits.push(match root.of_class("Softbody").next() {
            Some(softbody) => add_children(softbody, &chains),
            None => {
                let body = format!("{{\n_class = \"Softbody\"\nchildren = \n[\n{{{CLOTH}}},\n{chains}]\n}},\n");
                add_children(root, &body)
            }
        });
    }
    Ok(model.document.edited(edits))
}

fn add_children(node: &Node, new: &str) -> (std::ops::Range<usize>, String) {
    match node.get("children") {
        Some(children) => (children.end(), new.to_owned()),
        None => (node.end(), format!("children = \n[\n{new}]\n")),
    }
}

fn bone_text(bones: &[Bone], index: usize) -> String {
    let (place, _, turn) = local(bones, &bones[index]);
    let children: String =
        (index + 1..bones.len()).filter(|&k| bones[k].parent == Some(index)).map(|k| bone_text(bones, k)).collect();
    let list = |[x, y, z]: [f32; 3]| format!("[ {x:.6}, {y:.6}, {z:.6} ]");
    format!(
        "{{\n_class = \"Bone\"\nname = \"{}\"\norigin = {}\nangles = {}\ndo_not_discard = true\nchildren = \n[\n{children}]\n}},\n",
        bones[index].name,
        list(place.into()),
        list(turn),
    )
}

fn chain_text(bones: &[Bone], swing: &[SwingJoint]) -> String {
    let mut joints = String::new();
    for joint in swing {
        let mut set = |name: &str, value: String| _ = writeln!(joints, "{name} = {value}");
        let swings = joint.pull.is_some();
        // Bones bend against each other from the second one on.
        let bend = if joint.parent.is_some_and(|parent| parent != swing[0].bone) { 0.6 } else { 0.0 };
        set("{\njoint_name", format!("\"{}\"", bones[joint.bone].name));
        if let Some(parent) = joint.parent {
            set("joint_parent", format!("\"{}\"", bones[parent].name));
        }
        set("simulate", swings.to_string());
        if !swings {
            set("allow_rotation", "true".into());
        }
        let numbers = [
            ("goal_strength", joint.pull.unwrap_or(1.0)),
            ("goal_damping", joint.drag * 0.02),
            ("gravity_z", joint.gravity),
            ("twist_relax", if swings { 1.0 } else { 0.0 }),
            ("stray_radius", joint.reach),
            ("bend_spring", bend),
            ("collision_radius", 0.0),
        ];
        numbers.into_iter().for_each(|(name, value)| set(name, format!("{value:.4}")));
        set("extra_iterations", "3\n},".into());
    }
    let root = &bones[swing[0].bone].name;
    format!(
        "{{\n_class = \"ClothChain\"\nname = \"{root}\"\nroot_bone = \"{root}\"\nchain = \n{{\njoints = \n[\n{joints}]\n}}\n}},\n"
    )
}
