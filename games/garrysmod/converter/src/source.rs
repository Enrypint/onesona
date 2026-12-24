//! Writes the poses, the ragdoll and the script of each model for the game's compiler.

use std::fmt::Write as _;
use std::fs;
use std::io;
use std::path::Path;

use glam::Vec3;
use sona_source::body::{Arms, Body};
use sona_source::skeleton::Bone;
use sona_source::smd::{self, numbers, pose};

use crate::ragdoll::{JOINTS, Solid, colliding};
use crate::skeleton::reference;

/// The models a build can have, each compiled on its own.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Kind {
    Player,
    Friend,
    Foe,
    Arms,
}

impl Kind {
    pub fn name(self) -> &'static str {
        match self {
            Kind::Player => "body",
            Kind::Friend => "friend",
            Kind::Foe => "foe",
            Kind::Arms => "arms",
        }
    }

    /// The game's animations that the model plays.
    fn animations(self) -> &'static [&'static str] {
        match self {
            Kind::Player => &["m_anm.mdl"],
            Kind::Friend => {
                &["humans/male_shared.mdl", "humans/male_ss.mdl", "humans/male_gestures.mdl", "humans/male_postures.mdl"]
            }
            Kind::Foe => &["combine_soldier_anims.mdl"],
            Kind::Arms => &["weapons/c_arms_animations.mdl"],
        }
    }

    /// Bones that those animations do not have. They rest where the avatar has them already.
    fn still_bones(self) -> &'static [&'static str] {
        match self {
            Kind::Foe => &["forward", "Bip01_L_Finger3", "Bip01_L_Finger4", "Bip01_R_Finger3", "Bip01_R_Finger4"],
            _ => &[],
        }
    }
}

/// Writes everything the models of [`Body`] have in common.
pub fn write_body(folder: &Path, body: &Body, solids: &[Solid]) -> io::Result<()> {
    let mut stock = reference().bones;
    stock.extend(body.bones[body.game_bones..].iter().cloned());
    // Extra bones have no place in the game's animations, so both poses agree on them.
    for i in body.game_bones..stock.len() {
        let parent = body.bones[i].parent.expect("extra bones have parents");
        stock[i].world = stock[parent].world * body.bones[parent].world.inverse() * body.bones[i].world;
    }
    fs::write(folder.join("reference.smd"), pose(&stock))?;
    fs::write(folder.join("proportions.smd"), pose(&body.bones))?;
    fs::write(folder.join("ragdoll.smd"), pose(&ragdoll_pose(body, &stock, solids)))?;
    fs::write(folder.join("physics.smd"), physics(body, solids))?;
    smd::write_body(folder, body)
}

/// The game's server builds a ragdoll from this pose as it is, but players also see the avatar's proportions added to it.
/// So only the solid bones stand where the avatar has them, and the others where the game does.
fn ragdoll_pose(body: &Body, stock: &[Bone], solids: &[Solid]) -> Vec<Bone> {
    let mut bones: Vec<Bone> = Vec::with_capacity(stock.len());
    for (i, bone) in stock.iter().enumerate() {
        let world = match bone.parent {
            _ if solids.iter().any(|solid| solid.bone == i) => body.bones[i].world,
            Some(parent) => bones[parent].world * stock[parent].world.inverse() * bone.world,
            None => bone.world,
        };
        bones.push(Bone { world, ..bone.clone() });
    }
    bones
}

fn physics(body: &Body, solids: &[Solid]) -> String {
    let mut text = pose(&body.bones) + "triangles\n";
    for solid in solids {
        let world = body.bones[solid.bone].world;
        let center = world.transform_point3((solid.min + solid.max) / 2.0);
        for triangle in solid.hull() {
            text += "solid\n";
            for corner in triangle.map(|corner| world.transform_point3(corner)) {
                // The compiler recognises one solid by its smooth surface.
                let normal = (corner - center).normalize();
                let _ = writeln!(text, "{} {} {} 0 0 1 {0} 1", solid.bone, numbers(corner), numbers(normal));
            }
        }
    }
    text + "end\n"
}

/// The compiler's script for one of the models. `id` names the folder of the models and materials in the game.
pub fn script(kind: Kind, id: &str, body: &Body, solids: &[Solid], arms: &Arms, blends: bool) -> String {
    let bones = if kind == Kind::Arms { &arms.bones } else { &body.bones };
    let mut text = format!("$modelname 'sona/{id}/{}.mdl'\n$cdmaterials 'models/sona/{id}/'\n", kind.name());
    text += "$surfaceprop 'flesh'\n$contents 'solid'\n";
    text += if blends { "$mostlyopaque\n" } else { "" };
    text += &smd::define_bones(bones);
    let of_game = bones.iter().filter(|bone| bone.name.starts_with("ValveBiped."));
    text.extend(of_game.map(|bone| format!("$bonemerge '{}'\n", bone.name)));
    text += "$attachment 'anim_attachment_RH' 'ValveBiped.Anim_Attachment_RH' 0 0 0 rotate -90 -90 0\n";
    text += "$attachment 'anim_attachment_LH' 'ValveBiped.Anim_Attachment_LH' 0 0 0 rotate -90 -90 0\n";
    text += &match kind {
        Kind::Arms => smd::meshes(body, "arms", &arms.pieces, String::new()) + "$sequence 'idle' 'arms.smd' fps 1\n",
        _ => {
            smd::meshes(body, "body", &body.pieces, controllers(body))
                + &face(body)
                + &body.jiggles.iter().map(|jiggle| smd::swing(body, jiggle)).collect::<String>()
                + &movement(kind, body, solids)
        }
    };
    text.extend(kind.animations().iter().map(|model| format!("$includemodel '{model}'\n")));
    smd::quoted(&text)
}

/// One slider per shape. The game opens `jaw_drop` when a player speaks, which here opens the avatar's mouth.
fn controllers(body: &Body) -> String {
    let names = smd::shape_names(body);
    let sliders = names.iter().copied().chain(names.contains("aa").then_some("jaw_drop"));
    let sliders: String = sliders.map(|name| format!("\tflexcontroller phoneme range 0 1 '{name}'\n")).collect();
    let rule = |name: &&str| if *name == "aa" { "\t%aa = aa + jaw_drop\n".into() } else { format!("\t%{name} = {name}\n") };
    sliders + &names.iter().map(rule).collect::<String>()
}

fn face(body: &Body) -> String {
    let head = body.bones[body.head].world.inverse();
    let [eyes, mouth] = [body.eyes, body.eyes - Vec3::Z * 2.6].map(|place| numbers(head.transform_point3(place)));
    let (eye_height, pelvis_height) = (body.eyes.z, body.bones[body.pelvis].world.w_axis.z);
    let top = body.vertices.iter().map(|vertex| vertex.position.z).fold(0.0, f32::max);
    format!(
        "$eyeposition 0 0 {eye_height:.3}
$illumposition 0 0 {pelvis_height:.3}
$bbox -13 -13 0 13 13 {top:.3}
$attachment 'eyes' 'ValveBiped.Bip01_Head1' {eyes} rotate 0 -80.1 -90
$attachment 'mouth' 'ValveBiped.Bip01_Head1' {mouth} rotate 0 -80 -90
$attachment 'chest' 'ValveBiped.Bip01_Spine2' 4 4 0 rotate 0 95 90
$attachment 'forward' 'ValveBiped.forward' 0 0 0 rotate 0 0 0
$attachment 'anim_attachment_head' 'ValveBiped.Bip01_Head1' 0 0 0 rotate -90 -90 0
$attachment 'lefthand' 'ValveBiped.Bip01_L_Hand' 0 0 0 rotate 0 0 0
"
    )
}

/// Animations, hitboxes and the ragdoll. The feet must not be locked in place, because the game's own locks hold them where
/// a character with stock proportions has them.
fn movement(kind: Kind, body: &Body, solids: &[Solid]) -> String {
    let still: String = kind.still_bones().iter().map(|bone| format!("\t'ValveBiped.{bone}' 0\n")).collect();
    let mut text = format!("$weightlist 'moved' {{\n\t'ValveBiped.Bip01_Pelvis' 1\n{still}}}\n");
    text += "$ikchain 'rhand' 'ValveBiped.Bip01_R_Hand' knee 0.707 0.707 0
$ikchain 'lhand' 'ValveBiped.Bip01_L_Hand' knee 0.707 0.707 0
$ikchain 'rfoot' 'ValveBiped.Bip01_R_Foot' knee 0.707 -0.707 0
$ikchain 'lfoot' 'ValveBiped.Bip01_L_Foot' knee 0.707 -0.707 0
$ikautoplaylock 'rfoot' 0 1
$ikautoplaylock 'lfoot' 0 1
$sequence 'ragdoll' 'ragdoll.smd' activity ACT_DIERAGDOLL 1 fps 30
$animation a_reference 'reference.smd' fps 1
$animation a_proportions 'proportions.smd' subtract a_reference 0
$sequence 'proportions' a_proportions predelta autoplay weightlist 'moved'
$hboxset 'default'
";
    let mut joints = String::new();
    for solid in solids {
        let Solid { joint, bone, min, max } = solid;
        let name = &body.bones[*bone].name;
        let _ = writeln!(text, "$hbox {} '{name}' {} {}", joint.hit_group as u32, numbers(*min), numbers(*max));
        // The compiler shares out the whole mass by volume times bias.
        let bias = 100.0 * joint.mass / solid.volume();
        let _ = writeln!(joints, "\t$jointmassbias '{name}' {bias}\n\t$jointrotdamping '{name}' {}", joint.damping);
        for (axis, [low, high]) in ["x", "y", "z"].iter().zip(joint.limits.as_chunks::<2>().0).filter(|_| *bone != body.pelvis) {
            let _ = writeln!(joints, "\t$jointconstrain '{name}' {axis} limit {low} {high} 0");
        }
    }
    joints.extend(colliding(body, solids).iter().map(|[a, b]| format!("\t$jointcollide '{a}' '{b}'\n")));
    let mass: f32 = JOINTS.iter().map(|joint| joint.mass).sum();
    let whole =
        format!("\t$mass {mass}\n\t$inertia 12\n\t$damping 0.8\n\t$rotdamping 4\n\t$rootbone 'ValveBiped.Bip01_Pelvis'\n");
    format!("{text}$collisionjoints 'physics.smd' {{\n{whole}{joints}}}\n")
}
