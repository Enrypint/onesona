//! Writes the files that the games' model compilers read: SMD meshes and poses, VTA shapes and parts of QC scripts.
//!
//! Scripts are written with single quotes, which [`quoted`] turns into the double ones that the compiler wants.

use std::collections::{BTreeSet, HashMap, HashSet};
use std::fmt::Write as _;
use std::fs;
use std::io;
use std::path::Path;

use glam::Vec3;

use crate::body::{Arms, Body, Jiggle, Piece, PieceKind, Shape, Triangle, Vertex};
use crate::skeleton::{Bone, local};

/// Writes the meshes of a body and its faces, one file for each piece.
pub fn write_body(folder: &Path, body: &Body) -> io::Result<()> {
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

/// Writes the meshes of the arms and the pose they rest in, `arms.smd`.
pub fn write_arms(folder: &Path, body: &Body, arms: &Arms) -> io::Result<()> {
    fs::write(folder.join("arms.smd"), pose(&arms.bones))?;
    for piece in &arms.pieces {
        let material = |triangle: &Triangle| body.slots[triangle.slot].name();
        let mesh = mesh(&arms.bones, &arms.vertices, &piece.triangles, &HashMap::new(), material);
        fs::write(folder.join(format!("arms_{}.smd", piece.name)), mesh)?;
    }
    Ok(())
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

pub fn pose(bones: &[Bone]) -> String {
    nodes(bones) + &frame(bones, 0) + "end\n"
}

pub fn numbers(v: Vec3) -> String {
    format!("{:.6} {:.6} {:.6}", v.x, v.y, v.z)
}

/// A mesh as the compiler reads it. `shifts` moves single vertices, `material` names the material of a triangle.
pub fn mesh(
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

/// Turns the quotes of a finished script.
pub fn quoted(script: &str) -> String {
    script.replace('\'', "\"")
}

/// Bones without a definition are turned by the compiler until they no longer fit the game's animations.
pub fn define_bones(bones: &[Bone]) -> String {
    let mut text = String::new();
    for (i, bone) in bones.iter().enumerate() {
        let (place, turn) = local(bones, i);
        let parent = bone.parent.map_or("", |parent| &bones[parent].name);
        let [x, y, z] = turn.to_array().map(f32::to_degrees);
        let _ = writeln!(text, "$definebone '{}' '{parent}' {} {y:.6} {z:.6} {x:.6} 0 0 0 0 0 0", bone.name, numbers(place));
    }
    text
}

/// The names of all shapes that move something.
pub fn shape_names(body: &Body) -> BTreeSet<&str> {
    let pieces = body.pieces.iter().filter(|piece| piece.kind == PieceKind::Shaped);
    pieces.flat_map(|piece| shapes_of(body, piece)).map(|shape| shape.name.as_str()).collect()
}

/// The lines for meshes that [`write_body`] or [`write_arms`] wrote for a `model`. `sliders` says what moves the shapes.
/// Braces have to open on the line of their command.
pub fn meshes(body: &Body, model: &str, pieces: &[Piece], sliders: String) -> String {
    let mut text = String::new();
    let mut sliders = sliders;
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
                format!("$model '{name}' '{file}.smd' {{\n{shapes}{}}}\n", std::mem::take(&mut sliders))
            }
        };
    }
    text
}

pub fn swing(body: &Body, jiggle: &Jiggle) -> String {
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
