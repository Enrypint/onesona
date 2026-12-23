//! Writes the files the game's model compiler reads: SMD meshes and poses, VTA shapes and QC scripts.

use std::collections::{BTreeSet, HashMap, HashSet};
use std::fmt::Write as _;
use std::fs;
use std::io;
use std::path::Path;

use glam::Vec3;

use crate::body::{Arms, Body, Jiggle, Piece, PieceKind, Shape, Triangle, Vertex};
use crate::ragdoll::{JOINTS, Solid, colliding};
use crate::skeleton::{BIPED_BONES, Bone, HEAD, PELVIS, local, reference};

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
    let mut stock = reference();
    stock.extend(body.bones[BIPED_BONES..].iter().cloned());
    // Extra bones have no place in the game's animations, so both poses agree on them.
    for i in BIPED_BONES..stock.len() {
        let parent = body.bones[i].parent.expect("extra bones have parents");
        stock[i].world = stock[parent].world * body.bones[parent].world.inverse() * body.bones[i].world;
    }
    fs::write(folder.join("reference.smd"), pose(&stock))?;
    fs::write(folder.join("proportions.smd"), pose(&body.bones))?;
    fs::write(folder.join("ragdoll.smd"), pose(&ragdoll_pose(body, &stock, solids)))?;
    fs::write(folder.join("physics.smd"), physics(body, solids))?;
    for piece in &body.pieces {
        let shifts = if piece.kind == PieceKind::Shaped { shifts(body, &piece.triangles) } else { HashMap::new() };
        let mesh = mesh(&body.bones, &body.vertices, &piece.triangles, &shifts, |triangle| body.slots[triangle.slot].name());
        fs::write(folder.join(format!("body_{}.smd", piece.name)), mesh)?;
        if piece.kind == PieceKind::Shaped {
            fs::write(folder.join(format!("body_{}.vta", piece.name)), shapes(body, piece, &shifts))?;
        }
    }
    Ok(())
}

pub fn write_arms(folder: &Path, body: &Body, arms: &Arms) -> io::Result<()> {
    fs::write(folder.join("arms.smd"), pose(&arms.bones))?;
    for piece in &arms.pieces {
        let material = |triangle: &Triangle| body.slots[triangle.slot].name();
        let mesh = mesh(&arms.bones, &arms.vertices, &piece.triangles, &HashMap::new(), material);
        fs::write(folder.join(format!("arms_{}.smd", piece.name)), mesh)?;
    }
    Ok(())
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

fn nodes(bones: &[Bone]) -> String {
    let mut text = String::from("version 1\nnodes\n");
    for (i, bone) in bones.iter().enumerate() {
        let _ = writeln!(text, "{i} \"{}\" {}", bone.name, bone.parent.map_or(-1, |parent| parent as i32));
    }
    text + "end\nskeleton\n"
}

fn frame(bones: &[Bone], time: usize) -> String {
    let mut text = format!("time {time}\n");
    for i in 0..bones.len() {
        let (place, turn) = local(bones, i);
        let _ = writeln!(text, "{i} {} {}", numbers(place), numbers(turn));
    }
    text
}

fn pose(bones: &[Bone]) -> String {
    nodes(bones) + &frame(bones, 0) + "end\n"
}

fn numbers(v: Vec3) -> String {
    format!("{:.6} {:.6} {:.6}", v.x, v.y, v.z)
}

fn mesh(
    bones: &[Bone],
    vertices: &[Vertex],
    triangles: &[Triangle],
    shifts: &HashMap<u32, Vec3>,
    material: impl Fn(&Triangle) -> String,
) -> String {
    let mut text = pose(bones) + "triangles\n";
    for triangle in triangles {
        let _ = writeln!(text, "{}", material(triangle));
        for corner in triangle.corners {
            let vertex = &vertices[corner as usize];
            let place = vertex.position + shifts.get(&corner).copied().unwrap_or_default();
            let (uv, weights) = (vertex.uv, &vertex.weights);
            let _ = write!(text, "{} {} {} ", weights[0].0, numbers(place), numbers(vertex.normal));
            let _ = write!(text, "{:.6} {:.6} {}", uv.x, 1.0 - uv.y, weights.len());
            weights.iter().for_each(|(bone, weight)| _ = write!(text, " {bone} {weight:.6}"));
            text.push('\n');
        }
    }
    text + "end\n"
}

fn used(triangles: &[Triangle]) -> Vec<u32> {
    let mut seen = HashSet::new();
    triangles.iter().flat_map(|triangle| triangle.corners).filter(|vertex| seen.insert(*vertex)).collect()
}

/// Moves vertices that share a place but not their shapes a hair apart, so that the compiler can tell them apart.
pub fn shifts(body: &Body, triangles: &[Triangle]) -> HashMap<u32, Vec3> {
    const APART: f32 = 0.004;
    let mut motions: HashMap<[i32; 3], Vec<u64>> = HashMap::new();
    let mut shifts = HashMap::new();
    for vertex in used(triangles) {
        let place = (body.vertices[vertex as usize].position * 1000.0).round().as_ivec3().to_array();
        let motion = body.motion(vertex);
        let here = motions.entry(place).or_default();
        let n = here.iter().position(|known| *known == motion).unwrap_or_else(|| {
            here.push(motion);
            here.len() - 1
        });
        if n > 0 {
            shifts.insert(vertex, Vec3::X * APART * n as f32);
        }
    }
    shifts
}

/// The shapes that move something in a piece. The compiler wants to hear only of those.
fn shapes_of<'a>(body: &'a Body, piece: &Piece) -> Vec<&'a Shape> {
    let used = used(&piece.triangles);
    body.shapes.iter().filter(|shape| used.iter().any(|vertex| shape.deltas.contains_key(vertex))).collect()
}

fn shapes(body: &Body, piece: &Piece, shifts: &HashMap<u32, Vec3>) -> String {
    let mut text = nodes(&body.bones);
    let shapes = shapes_of(body, piece);
    (0..=shapes.len()).for_each(|time| text += &frame(&body.bones, time));
    text += "end\nvertexanimation\ntime 0\n";
    let used = used(&piece.triangles);
    let rest = |vertex: u32| body.vertices[vertex as usize].position + shifts.get(&vertex).copied().unwrap_or_default();
    let normal = |vertex: u32| body.vertices[vertex as usize].normal;
    for (i, &vertex) in used.iter().enumerate() {
        let _ = writeln!(text, "{i} {} {}", numbers(rest(vertex)), numbers(normal(vertex)));
    }
    for (shape, time) in shapes.iter().zip(1..) {
        let _ = writeln!(text, "time {time}");
        for (i, &vertex) in used.iter().enumerate() {
            if let Some((delta, bend)) = shape.deltas.get(&vertex) {
                let _ = writeln!(text, "{i} {} {}", numbers(rest(vertex) + *delta), numbers(normal(vertex) + *bend));
            }
        }
    }
    text + "end\n"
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

/// The compiler's script for one of the models. Braces have to open on the line of their command. `id` names the folder of the models and materials in the game.
pub fn script(kind: Kind, id: &str, body: &Body, solids: &[Solid], arms: &Arms, blends: bool) -> String {
    let bones = if kind == Kind::Arms { &arms.bones } else { &body.bones };
    let mut text = format!("$modelname 'sona/{id}/{}.mdl'\n$cdmaterials 'models/sona/{id}/'\n", kind.name());
    text += "$surfaceprop 'flesh'\n$contents 'solid'\n";
    text += if blends { "$mostlyopaque\n" } else { "" };
    // Bones without a definition are turned by the compiler until they no longer fit the game's animations.
    for (i, bone) in bones.iter().enumerate() {
        let (place, turn) = local(bones, i);
        let parent = bone.parent.map_or("", |parent| &bones[parent].name);
        let [x, y, z] = turn.to_array().map(f32::to_degrees);
        let _ = writeln!(text, "$definebone '{}' '{parent}' {} {y:.6} {z:.6} {x:.6} 0 0 0 0 0 0", bone.name, numbers(place));
    }
    let of_game = bones.iter().filter(|bone| bone.name.starts_with("ValveBiped."));
    text.extend(of_game.map(|bone| format!("$bonemerge '{}'\n", bone.name)));
    text += "$attachment 'anim_attachment_RH' 'ValveBiped.Anim_Attachment_RH' 0 0 0 rotate -90 -90 0\n";
    text += "$attachment 'anim_attachment_LH' 'ValveBiped.Anim_Attachment_LH' 0 0 0 rotate -90 -90 0\n";
    text += &match kind {
        Kind::Arms => meshes(body, "arms", &arms.pieces) + "$sequence 'idle' 'arms.smd' fps 1\n",
        _ => {
            meshes(body, "body", &body.pieces)
                + &face(body)
                + &body.jiggles.iter().map(|jiggle| swing(body, jiggle)).collect::<String>()
                + &movement(kind, body, solids)
        }
    };
    text.extend(kind.animations().iter().map(|model| format!("$includemodel '{model}'\n")));
    text.replace('\'', "\"")
}

fn meshes(body: &Body, model: &str, pieces: &[Piece]) -> String {
    let mut text = String::new();
    let mut controllers = controllers(body);
    for piece in pieces {
        let name = &piece.name;
        let file = format!("{model}_{name}");
        text += &match piece.kind {
            PieceKind::Fixed => format!("$body '{name}' '{file}.smd'\n"),
            PieceKind::Switched { visible: true } => format!("$bodygroup '{name}' {{\n\tstudio '{file}.smd'\n\tblank\n}}\n"),
            PieceKind::Switched { visible: false } => format!("$bodygroup '{name}' {{\n\tblank\n\tstudio '{file}.smd'\n}}\n"),
            PieceKind::Shaped => {
                let shapes = shapes_of(body, piece);
                let shapes: String =
                    shapes.iter().zip(1..).map(|(shape, time)| format!("\t\tflex '{}' frame {time}\n", shape.name)).collect();
                let shapes = format!("\tflexfile '{file}.vta' {{\n\t\tdefaultflex frame 0\n{shapes}\t}}\n");
                // The sliders move all pieces, so only the first one lists them.
                format!("$model '{name}' '{file}.smd' {{\n{shapes}{}}}\n", std::mem::take(&mut controllers))
            }
        };
    }
    text
}

/// One slider per shape. The game opens `jaw_drop` when a player speaks, which here opens the avatar's mouth.
fn controllers(body: &Body) -> String {
    let pieces = body.pieces.iter().filter(|piece| piece.kind == PieceKind::Shaped);
    let names: BTreeSet<&str> = pieces.flat_map(|piece| shapes_of(body, piece)).map(|shape| shape.name.as_str()).collect();
    let sliders = names.iter().copied().chain(names.contains("aa").then_some("jaw_drop"));
    let sliders: String = sliders.map(|name| format!("\tflexcontroller phoneme range 0 1 '{name}'\n")).collect();
    let rule = |name: &&str| if *name == "aa" { "\t%aa = aa + jaw_drop\n".into() } else { format!("\t%{name} = {name}\n") };
    sliders + &names.iter().map(rule).collect::<String>()
}

fn face(body: &Body) -> String {
    let head = body.bones[HEAD].world.inverse();
    let [eyes, mouth] = [body.eyes, body.eyes - Vec3::Z * 2.6].map(|place| numbers(head.transform_point3(place)));
    let (eye_height, pelvis_height) = (body.eyes.z, body.bones[PELVIS].world.w_axis.z);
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

fn swing(body: &Body, jiggle: &Jiggle) -> String {
    let Jiggle { bone, length, stiffness, damping, weight } = jiggle;
    format!(
        "$jigglebone '{}' {{
	is_flexible {{
		length {length:.3}
		tip_mass {weight:.3}
		pitch_stiffness {stiffness:.3}
		pitch_damping {damping:.3}
		yaw_stiffness {stiffness:.3}
		yaw_damping {damping:.3}
		angle_constraint 60
	}}
}}
",
        body.bones[*bone].name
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
        for (axis, [low, high]) in ["x", "y", "z"].iter().zip(joint.limits.as_chunks::<2>().0).filter(|_| *bone != PELVIS) {
            let _ = writeln!(joints, "\t$jointconstrain '{name}' {axis} limit {low} {high} 0");
        }
    }
    joints.extend(colliding(body, solids).iter().map(|[a, b]| format!("\t$jointcollide '{a}' '{b}'\n")));
    let mass: f32 = JOINTS.iter().map(|joint| joint.mass).sum();
    let whole =
        format!("\t$mass {mass}\n\t$inertia 12\n\t$damping 0.8\n\t$rotdamping 4\n\t$rootbone 'ValveBiped.Bip01_Pelvis'\n");
    format!("{text}$collisionjoints 'physics.smd' {{\n{whole}{joints}}}\n")
}
