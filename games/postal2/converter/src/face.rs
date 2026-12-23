//! The head's skeleton and the sequences that the game's scripts play on it.

use glam::{Mat4, Quat, Vec3};
use sona::HumanBone;
use sona::model::Model;

use crate::geometry::Piece;
use crate::package::{Ref, Writer};
use crate::skeletal::{Bone, Sequence, rest_pose, rotation, write_animation};

/// Hats hang from this bone.
const ROOT: &str = "NODE_Parent";
/// Vomit leaves here.
pub const LIP: &str = "lower_lip";
const EYES: [(HumanBone, &str); 2] = [(HumanBone::LeftEye, "eye_left"), (HumanBone::RightEye, "eye_right")];
/// Pitch and yaw of eyes that look all the way.
const GLANCE: i32 = 3000;

/// A sequence: its name, the weight of each shape in every frame, and where the eyes go.
type Play = (&'static str, &'static [(&'static str, &'static [f32])], [i32; 2]);

const RATE: f32 = 15.0;
const HOLD: &[f32] = &[1.0; 8];
const TALK: &[f32] = &[0.1, 0.8, 0.3, 1.0, 0.4, 0.7, 0.0, 0.5];
const SEQUENCES: [Play; 13] = [
    ("base", &[], [0, 0]),
    ("blink", &[("blink", &[0.5, 1.0, 0.5, 0.0])], [0, 0]),
    ("talk", &[("aa", TALK)], [0, 0]),
    ("yell", &[("aa", &[0.8, 1.0, 0.9, 1.0]), ("angry", HOLD)], [0, 0]),
    ("sad", &[("sad", HOLD)], [0, 0]),
    ("angry", &[("angry", HOLD)], [0, 0]),
    ("barf", &[("aa", HOLD), ("sad", HOLD)], [0, 0]),
    ("suicide", &[("aa", HOLD)], [0, 0]),
    ("Dead", &[("blink", HOLD)], [0, 0]),
    ("Left", &[], [0, -GLANCE]),
    ("Right", &[], [0, GLANCE]),
    ("Up", &[], [GLANCE, 0]),
    ("Down", &[], [-GLANCE, 0]),
];

/// Shapes of the model that the sequences use.
pub fn shapes(model: &Model) -> impl Iterator<Item = usize> {
    let names: Vec<&str> = SEQUENCES.iter().flat_map(|(_, shapes, _)| shapes.iter().map(|(name, _)| *name)).collect();
    (0..model.shapes.len()).filter(move |&i| names.contains(&model.shapes[i].name.as_str()))
}

/// The bones of a head whose own space is `to_head` times the game's actor. The game's heads have `root` and `lip` there.
pub fn bones(model: &Model, matrices: &[Mat4], to_head: Mat4, root: Mat4, lip: Vec3) -> Vec<Bone> {
    let bone = |name: &str, place: Vec3| Bone { name: name.into(), parent: 0, rest: Mat4::from_translation(place) };
    let eyes = EYES.iter().filter_map(|(eye, name)| {
        let i = model.human[*eye]?;
        Some(bone(name, (to_head * matrices[i]).transform_point3(model.bones[i].rest.w_axis.truncate())))
    });
    [Bone { name: ROOT.into(), parent: 0, rest: root }, bone(LIP, lip)].into_iter().chain(eyes).collect()
}

/// The bone of the head that moves a bone of the avatar.
pub fn bone_of(model: &Model, bones: &[Bone], avatar_bone: usize) -> usize {
    let eye = EYES.iter().find(|(eye, _)| model.human[*eye] == Some(avatar_bone));
    eye.and_then(|(_, name)| bones.iter().position(|bone| bone.name == *name)).unwrap_or(0)
}

pub fn write_sequences(package: &mut Writer, model: &Model, head: &Piece) -> Ref {
    let rest = rest_pose(&head.mesh.bones);
    let sequence = |(name, shapes, [pitch, yaw]): &Play| {
        let length = shapes.iter().map(|(_, weights)| weights.len()).max().unwrap_or(HOLD.len());
        let pose = |frame: usize| {
            let mut pose = rest.clone();
            for bone in &head.shapes {
                let weights = shapes.iter().find(|(name, _)| *name == model.shapes[bone.shape].name).map(|(_, weights)| *weights);
                pose[bone.bone].1 += bone.slide * weights.map_or(0.0, |weights| weights[frame % weights.len()]);
            }
            for (_, name) in EYES {
                if let Some(eye) = head.mesh.bones.iter().position(|bone| bone.name == name) {
                    pose[eye].0 *= Quat::from_mat3(&rotation([*pitch, *yaw, 0]));
                }
            }
            pose
        };
        Sequence { name, rate: RATE, frames: (0..length).map(pose).collect() }
    };
    write_animation(package, "HeadAnims", &head.mesh.bones, &SEQUENCES.iter().map(sequence).collect::<Vec<_>>())
}
