//! Skeletal meshes and animation sets in the game's own layout.

use std::f32::consts::TAU;

use anyhow::{Result, ensure};
use glam::{Mat3, Mat4, Quat, Vec2, Vec3};

use crate::package::{Export, Object, Package, Reader, Ref, Writer};

/// The most the game stores: 16 bit vertex numbers, and bone numbers times six in 12 bits.
pub const MAX_VERTICES: usize = 65_535;
pub const MAX_BONES: usize = 682;
pub const MAX_INFLUENCES: usize = 4;
const MESH_VERSION: i32 = 2;

#[derive(Clone)]
pub struct Bone {
    pub name: String,
    /// The first bone is its own parent.
    pub parent: usize,
    /// Rest pose relative to the mesh.
    pub rest: Mat4,
}

/// What the converter needs to know about a mesh of the game.
#[derive(Clone)]
pub struct Skeleton {
    pub bones: Vec<Bone>,
    pub place: Place,
    /// Path of the animation set the mesh plays by default.
    pub animation: Option<String>,
    pub tuning: Tuning,
}

/// How the game puts a mesh into its actor.
#[derive(Clone, Copy)]
pub struct Place {
    pub scale: Vec3,
    pub origin: Vec3,
    /// Pitch, yaw and roll, 65536 to a turn.
    pub rotation: [i32; 3],
}

/// Level of detail settings, copied from a mesh of the game.
#[derive(Clone, Copy)]
pub struct Tuning {
    mesh: [u8; 24],
    model: [i32; 6],
}

impl Tuning {
    #[cfg(test)]
    pub const PLAIN: Self = Self { mesh: [0; 24], model: [0; 6] };
}

pub struct Vertex {
    pub position: Vec3,
    pub normal: Vec3,
    pub uv: Vec2,
    /// Up to [`MAX_INFLUENCES`] bones with weights that add up to one.
    pub influences: Vec<(usize, f32)>,
}

pub struct Mesh {
    pub bones: Vec<Bone>,
    pub place: Place,
    pub vertices: Vec<Vertex>,
    /// Triangles by material number.
    pub sections: Vec<(usize, Vec<[u16; 3]>)>,
}

impl Place {
    pub const NONE: Self = Self { scale: Vec3::ONE, origin: Vec3::ZERO, rotation: [0; 3] };

    /// Takes points of the mesh to the actor.
    pub fn matrix(&self) -> Mat4 {
        Mat4::from_mat3(rotation(self.rotation)) * Mat4::from_scale(self.scale) * Mat4::from_translation(-self.origin)
    }
}

/// Columns are the turned forward, right and up axes.
pub fn rotation(rotator: [i32; 3]) -> Mat3 {
    let [(sp, cp), (sy, cy), (sr, cr)] = rotator.map(|angle| (angle as f32 / 65536.0 * TAU).sin_cos());
    Mat3::from_cols(
        Vec3::new(cp * cy, cp * sy, sp),
        Vec3::new(sr * sp * cy - cr * sy, sr * sp * sy + cr * cy, -sr * cp),
        Vec3::new(-(cr * sp * cy + sr * sy), cy * sr - cr * sp * sy, cr * cp),
    )
}

/// The game stores every rotation but the root's inverted.
fn stored(bone: usize, rotation: Quat) -> Quat {
    if bone == 0 { rotation } else { rotation.conjugate() }
}

impl Skeleton {
    pub fn read(package: &Package, mesh: &Export) -> Result<Self> {
        let mut r = package.object(mesh)?;
        r.skip(25 + 16)?; // bounding box and sphere
        ensure!(r.i32()? == MESH_VERSION, "{} has an unknown mesh version", mesh.name);
        r.skip(4)?;
        r.skip_items(4)?;
        for _ in 0..r.index()? {
            r.index()?;
        }
        let place = Place { scale: r.vector()?, origin: r.vector()?, rotation: r.ints()? };
        for size in [2, 8, 2, 10, 8] {
            r.skip_items(size)?;
        }
        let mesh_tuning = r.array()?;
        r.skip_items(12)?;

        let mut bones: Vec<Bone> = Vec::new();
        for i in 0..r.index()? as usize {
            let name = r.name()?.to_owned();
            r.skip(4)?;
            let local = Mat4::from_rotation_translation(stored(i, r.quaternion()?), r.vector()?);
            r.skip(16 + 4)?;
            let parent = r.i32()? as usize;
            ensure!(parent < i.max(1), "{} has bones out of order", mesh.name);
            bones.push(Bone { name, parent, rest: if i == 0 { local } else { bones[parent].rest * local } });
        }
        let animation = package.path(r.index()?);
        r.skip(4)?;
        for _ in 0..r.index()? {
            r.skip_items(2)?;
            r.skip(4)?;
        }
        r.skip_items(4)?;
        for _ in 0..2 {
            for _ in 0..r.index()? {
                r.name()?;
            }
        }
        r.skip_items(48)?;
        let model = if r.index()? > 0 { Self::read_model_tuning(&mut r)? } else { [0, 0, 0, MAX_INFLUENCES as i32, 0, 0] };
        Ok(Self { bones, place, animation, tuning: Tuning { mesh: mesh_tuning, model } })
    }

    fn read_model_tuning(r: &mut Reader) -> Result<[i32; 6]> {
        r.skip_items(4)?;
        r.skip_items(16)?;
        r.skip(4)?;
        r.skip_items(18)?;
        r.skip_items(18)?;
        for _ in 0..2 {
            r.skip_items(2)?;
            r.skip(4)?;
        }
        r.skip(12)?;
        r.skip_items(32)?;
        for size in [8, 10, 8, 12] {
            r.skip(4)?;
            r.skip_items(size)?;
        }
        r.ints()
    }

    /// The bones that the mesh's own animation set moves, if the set is in the same package.
    pub fn animated_bones(&self, package: &Package) -> Option<Vec<String>> {
        let set = self.animation.as_ref()?.rsplit('.').next()?;
        let mut r = package.object(package.of_class("MeshAnimation").find(|animation| animation.name == set)?).ok()?;
        r.skip(4).ok()?;
        let mut names = Vec::new();
        for _ in 0..r.index().ok()? {
            names.push(r.name().ok()?.to_owned());
            r.skip(8).ok()?;
        }
        Some(names)
    }

    pub fn find(&self, name: &str) -> Option<usize> {
        self.bones.iter().position(|bone| bone.name.eq_ignore_ascii_case(name))
    }
}

/// Rest poses relative to the parents.
fn locals(bones: &[Bone]) -> impl Iterator<Item = (Quat, Vec3)> {
    bones.iter().enumerate().map(|(i, bone)| {
        let local = if i == 0 { bone.rest } else { bones[bone.parent].rest.inverse() * bone.rest };
        let (_, turn, position) = local.to_scale_rotation_translation();
        (stored(i, turn), position)
    })
}

/// Writes a mesh the way the game keeps meshes without editor data: only what it draws from.
pub fn write_mesh(package: &mut Writer, name: &str, mesh: &Mesh, materials: &[Ref], animation: Ref, tuning: &Tuning) -> Ref {
    package.add("Engine.SkeletalMesh", name, |package, out| {
        out.properties(package, &[]);
        let low = mesh.vertices.iter().fold(Vec3::INFINITY, |low, vertex| low.min(vertex.position));
        let high = mesh.vertices.iter().fold(Vec3::NEG_INFINITY, |high, vertex| high.max(vertex.position));
        // Animations carry limbs far outside the rest pose.
        let margin = (high - low) * 0.5;
        out.floats(&(low - margin).to_array());
        out.floats(&(high + margin).to_array());
        out.bytes(&[1]);
        out.floats(&((low + high) / 2.0).to_array());
        out.floats(&[(high - low).length()]);

        out.ints(&[MESH_VERSION, 0]);
        out.empty_arrays(1);
        out.items(materials.iter(), |out, material| out.index(*material));
        out.floats(&mesh.place.scale.to_array());
        out.floats(&mesh.place.origin.to_array());
        out.ints(&mesh.place.rotation);
        out.empty_arrays(4);
        out.items(0..materials.len() as i32, |out, material| out.ints(&[0, material]));
        out.bytes(&tuning.mesh);

        out.empty_arrays(1);
        let poses: Vec<_> = locals(&mesh.bones).collect();
        out.items(0..mesh.bones.len(), |out, i| {
            out.name(package, &mesh.bones[i].name);
            out.u32(0);
            out.floats(&poses[i].0.to_array());
            out.floats(&poses[i].1.to_array());
            out.floats(&[1.0; 4]);
            out.i32(mesh.bones[1..].iter().filter(|child| child.parent == i).count() as i32);
            out.i32(mesh.bones[i].parent as i32);
        });
        out.index(animation);
        out.i32(mesh.bones.len() as i32);
        out.empty_arrays(5);

        out.index(1);
        write_model(out, mesh, tuning);
        out.index(0);
        (0..6).for_each(|_| out.lazy_empty());
    })
}

fn write_model(out: &mut Object, mesh: &Mesh, tuning: &Tuning) {
    let mut stream = Vec::new();
    for vertex in &mesh.vertices {
        for (i, (bone, weight)) in vertex.influences.iter().enumerate() {
            let count = if i == 0 { vertex.influences.len() as u32 - 1 } else { 0 };
            stream.push((count << 28) | (((weight * 65535.0).round() as u32) << 12) | (*bone as u32 * 6));
        }
        stream.extend([vertex.uv.x.to_bits(), vertex.uv.y.to_bits()]);
    }
    stream.push(u32::MAX);
    out.items(stream.iter(), |out, word| out.u32(*word));
    out.items(mesh.vertices.iter(), |out, vertex| {
        out.floats(&vertex.position.to_array());
        out.u32(pack_normal(vertex.normal));
    });
    out.i32(mesh.vertices.len() as i32);

    let mut first = 0;
    out.items(mesh.sections.iter(), |out, (material, triangles)| {
        let used = || triangles.iter().flatten().copied();
        let (low, high) = (used().min().unwrap_or(0), used().max().unwrap_or(0));
        let count = triangles.len() as u16;
        for value in [*material as u16, 0, low, high, high - low + 1, 0, 0, first, count] {
            out.bytes(&value.to_le_bytes());
        }
        first += count;
    });
    out.empty_arrays(1);
    let indices: Vec<u16> = mesh.sections.iter().flat_map(|(_, triangles)| triangles).flatten().copied().collect();
    out.items(indices.iter(), |out, index| out.bytes(&index.to_le_bytes()));
    out.i32(0);
    out.empty_arrays(1);
    out.i32(0);
    out.ints(&[0; 3]);
    out.empty_arrays(1);
    (0..4).for_each(|_| out.lazy_empty());
    let [factor, hysteresis, _, _, a, b] = tuning.model;
    out.ints(&[factor, hysteresis, 0, MAX_INFLUENCES as i32, a, b]);
}

fn pack_normal(normal: Vec3) -> u32 {
    let [x, y, z] = normal.to_array().map(|c| (c * 511.0 + 512.0).round().clamp(0.0, 1023.0) as u32);
    x | y << 10 | z << 20
}

/// A looping sequence. `frames` hold the pose of every bone relative to its parent.
pub struct Sequence {
    pub name: &'static str,
    pub rate: f32,
    pub frames: Vec<Vec<(Quat, Vec3)>>,
}

/// The rest pose relative to the parents, the start of every sequence.
pub fn rest_pose(bones: &[Bone]) -> Vec<(Quat, Vec3)> {
    locals(bones).enumerate().map(|(i, (turn, position))| (stored(i, turn), position)).collect()
}

pub fn write_animation(package: &mut Writer, name: &str, bones: &[Bone], sequences: &[Sequence]) -> Ref {
    package.add("Engine.MeshAnimation", name, |package, out| {
        out.properties(package, &[]);
        out.i32(0);
        out.items(bones.iter(), |out, bone| {
            out.name(package, &bone.name);
            out.ints(&[0, bone.parent as i32]);
        });
        out.items(sequences.iter(), |out, sequence| {
            out.floats(&[0.0, 0.0, 0.0, sequence.frames.len() as f32]);
            out.ints(&[0, 0]);
            out.empty_arrays(1);
            out.items(0..bones.len(), |out, bone| {
                // A bone that never moves needs a single key.
                let still = sequence.frames.iter().all(|frame| frame[bone] == sequence.frames[0][bone]);
                let keys = &sequence.frames[..if still { 1 } else { sequence.frames.len() }];
                out.i32(0);
                out.items(keys.iter(), |out, frame| out.floats(&stored(bone, frame[bone].0).to_array()));
                out.items(keys.iter(), |out, frame| out.floats(&frame[bone].1.to_array()));
                out.items(0..keys.len(), |out, frame| out.floats(&[frame as f32]));
            });
            out.i32(0);
            out.empty_arrays(3);
        });
        out.items(sequences.iter(), |out, sequence| {
            out.floats(&[0.0]);
            out.name(package, sequence.name);
            out.empty_arrays(1);
            out.ints(&[0, sequence.frames.len() as i32]);
            out.empty_arrays(1);
            out.floats(&[sequence.rate]);
        });
    })
}
