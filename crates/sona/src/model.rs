//! An avatar's geometry in one normalised form: metres, Y up, facing +Z, right-handed, one skeleton.

use std::ops::{Index, IndexMut, Range};
use std::sync::Arc;

use glam::{Mat4, Quat, Vec2, Vec3};

use crate::human::{HUMAN_BONES, HumanBone};

#[derive(Clone, Default)]
pub struct Model {
    /// Parents always come before their children.
    pub bones: Vec<Bone>,
    pub human: HumanMap,
    pub vertices: Vec<SkinVertex>,
    pub indices: Vec<u32>,
    pub parts: Vec<Part>,
    pub materials: Vec<Material>,
    pub images: Vec<Image>,
    pub shapes: Vec<Shape>,
    pub springs: Vec<Spring>,
}

#[derive(Clone)]
pub struct Bone {
    pub name: String,
    pub parent: Option<usize>,
    /// Pose relative to the parent.
    pub local: Transform,
    /// Pose relative to the model, in the rest pose that `Model::vertices` are stored in.
    pub rest: Mat4,
}

#[derive(Clone, Copy, Debug)]
pub struct Transform {
    pub position: Vec3,
    pub rotation: Quat,
    pub scale: Vec3,
}

/// Model bone index for every human bone the avatar has.
#[derive(Clone)]
pub struct HumanMap(pub [Option<usize>; HUMAN_BONES]);

#[derive(Clone, Copy)]
pub struct SkinVertex {
    pub position: Vec3,
    pub normal: Vec3,
    pub uv: Vec2,
    pub joints: [u16; 4],
    pub weights: [f32; 4],
}

/// A named piece of the mesh with one material, split so that views can leave regions out.
#[derive(Clone)]
pub struct Part {
    pub name: String,
    pub material: usize,
    /// Index ranges, in the order of [`Region`].
    pub regions: [Range<u32>; 4],
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Region {
    Body,
    Head,
    LeftArm,
    RightArm,
}

#[derive(Clone)]
pub struct Material {
    pub name: String,
    pub color: [f32; 4],
    pub emissive: [f32; 3],
    pub texture: Option<usize>,
    pub emissive_texture: Option<usize>,
    pub normal_texture: Option<usize>,
    pub alpha: Alpha,
    pub double_sided: bool,
    pub shading: Shading,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Alpha {
    Opaque,
    Mask { cutoff: f32 },
    Blend,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Shading {
    Lit,
    Toon,
    Unlit,
}

/// RGBA, 8 bits per channel.
#[derive(Clone)]
pub struct Image {
    pub width: u32,
    pub height: u32,
    pub pixels: Arc<[u8]>,
}

/// A blend shape or VRM expression, stored for the vertices it moves.
#[derive(Clone)]
pub struct Shape {
    pub name: String,
    pub deltas: Vec<Delta>,
}

#[derive(Clone, Copy)]
pub struct Delta {
    pub vertex: u32,
    pub position: Vec3,
    pub normal: Vec3,
}

/// Bones that swing together, parents first.
#[derive(Clone)]
pub struct Spring {
    pub joints: Vec<Joint>,
    pub colliders: Vec<Collider>,
}

#[derive(Clone)]
pub struct Joint {
    pub bone: usize,
    /// The swinging end, relative to the bone.
    pub tail: Vec3,
    pub stiffness: f32,
    pub drag: f32,
    pub gravity: Vec3,
    pub radius: f32,
}

/// A capsule fixed to a bone. A sphere has `from == to`.
#[derive(Clone, Copy)]
pub struct Collider {
    pub bone: usize,
    pub from: Vec3,
    pub to: Vec3,
    pub radius: f32,
}

impl Model {
    /// Finds a bone by its human name (`leftHand`) or by its name in the file.
    pub fn bone(&self, name: &str) -> Option<usize> {
        HumanBone::from_name(name)
            .and_then(|bone| self.human[bone])
            .or_else(|| self.bones.iter().position(|bone| bone.name == name))
    }

    pub fn update_rest(&mut self) {
        for i in 0..self.bones.len() {
            let local = self.bones[i].local.matrix();
            self.bones[i].rest = self.bones[i].parent.map_or(local, |parent| self.bones[parent].rest * local);
        }
    }

    /// Adds another model, whose top bones become children of `parent`.
    pub fn attach(&mut self, other: Model, parent: usize) {
        let bone = self.bones.len();
        let vertex = self.vertices.len() as u32;
        let index = self.indices.len() as u32;
        let material = self.materials.len();
        let image = self.images.len();
        let place = self.bones[parent].rest;
        let shift = |texture: Option<usize>| texture.map(|i| i + image);

        self.bones.extend(other.bones.into_iter().map(|b| Bone { parent: Some(b.parent.map_or(parent, |p| p + bone)), ..b }));
        self.vertices.extend(other.vertices.into_iter().map(|v| SkinVertex {
            position: place.transform_point3(v.position),
            normal: place.transform_vector3(v.normal).normalize_or_zero(),
            joints: v.joints.map(|joint| joint + bone as u16),
            ..v
        }));
        self.indices.extend(other.indices.into_iter().map(|i| i + vertex));
        self.parts.extend(other.parts.into_iter().map(|part| Part {
            material: part.material + material,
            regions: part.regions.map(|range| range.start + index..range.end + index),
            ..part
        }));
        self.materials.extend(other.materials.into_iter().map(|m| Material {
            texture: shift(m.texture),
            emissive_texture: shift(m.emissive_texture),
            normal_texture: shift(m.normal_texture),
            ..m
        }));
        self.images.extend(other.images);
        self.update_rest();
    }

    /// Sorts each part's triangles by [`Region`].
    pub fn split_regions(&mut self) {
        let regions = self.bone_regions();
        let region_of = |&index: &u32| {
            let vertex = &self.vertices[index as usize];
            let heaviest = (0..4).max_by(|&a, &b| vertex.weights[a].total_cmp(&vertex.weights[b])).expect("four weights");
            regions[vertex.joints[heaviest] as usize]
        };
        for part in &mut self.parts {
            let start = part.regions[0].start;
            let mut buckets: [Vec<u32>; 4] = Default::default();
            for triangle in self.indices[part.range()].as_chunks::<3>().0 {
                let [a, b, c] = triangle.each_ref().map(region_of);
                let region = if [a, b, c].contains(&Region::Head) {
                    Region::Head
                } else if a == b && b == c {
                    a
                } else {
                    Region::Body
                };
                buckets[region as usize].extend(triangle);
            }
            let mut end = start;
            for (bucket, range) in buckets.iter().zip(&mut part.regions) {
                *range = end..end + bucket.len() as u32;
                self.indices[range.start as usize..range.end as usize].copy_from_slice(bucket);
                end = range.end;
            }
        }
    }

    /// The head with everything it carries, each arm, and the body for the rest.
    fn bone_regions(&self) -> Vec<Region> {
        use HumanBone::{Head, LeftUpperArm, RightUpperArm};
        let mut regions: Vec<Region> = Vec::with_capacity(self.bones.len());
        for (i, bone) in self.bones.iter().enumerate() {
            regions.push(if self.human[Head] == Some(i) {
                Region::Head
            } else if self.human[LeftUpperArm] == Some(i) {
                Region::LeftArm
            } else if self.human[RightUpperArm] == Some(i) {
                Region::RightArm
            } else {
                bone.parent.map_or(Region::Body, |parent| regions[parent])
            });
        }
        regions
    }
}

impl Part {
    /// A part whose triangles have not been sorted into regions yet.
    pub fn new(name: &str, material: usize, indices: Range<u32>) -> Self {
        let end = indices.end;
        Self { name: name.into(), material, regions: [indices, end..end, end..end, end..end] }
    }

    /// Where all of the part's indices are.
    pub fn range(&self) -> Range<usize> {
        self.regions[0].start as usize..self.regions[3].end as usize
    }
}

impl Transform {
    pub fn matrix(&self) -> Mat4 {
        Mat4::from_scale_rotation_translation(self.scale, self.rotation, self.position)
    }
}

impl Default for HumanMap {
    fn default() -> Self {
        Self([None; HUMAN_BONES])
    }
}

impl Index<HumanBone> for HumanMap {
    type Output = Option<usize>;

    fn index(&self, bone: HumanBone) -> &Option<usize> {
        &self.0[bone as usize]
    }
}

impl IndexMut<HumanBone> for HumanMap {
    fn index_mut(&mut self, bone: HumanBone) -> &mut Option<usize> {
        &mut self.0[bone as usize]
    }
}
