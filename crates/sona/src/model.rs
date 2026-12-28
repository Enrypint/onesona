//! An avatar's geometry in one normalised form: metres, Y up, facing +Z, right-handed, one skeleton.

use std::ops::{Index, IndexMut, Range};
use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering};

use glam::{Mat4, Quat, Vec2, Vec3, Vec3Swizzles};
use serde::{Deserialize, Serialize};

use crate::human::{HUMAN_BONES, HumanBone};

/// The number of a tail among the human bones, see [`Model::shares`].
pub const TAIL: u32 = 63;
/// A tail reaches this far behind the hips, as a share of the height of the head.
const TAIL_LEAST: f32 = 0.11;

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
    /// None for a flat face, and before [`Model::split_regions`].
    pub muzzle: Option<Sight>,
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
    pub regions: [Range<u32>; 6],
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Region {
    Body,
    Head,
    LeftArm,
    RightArm,
    /// What is around the neck, such as a scarf, and in the way of somebody who looks out of the character.
    Collar,
    /// The part of the head that its owner sees.
    Muzzle,
}

/// How somebody sees their own muzzle.
#[derive(Clone, Copy, Debug)]
pub struct Sight {
    /// Where the eyes are, as seen from the joint of the head. The bones of eyes are too deep in it to look from there.
    pub eyes: Vec3,
    /// How far the tip is below the horizon from there, in radians.
    pub dip: f32,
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

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Shading {
    Lit,
    Toon,
    Unlit,
    /// Mirrors its surroundings in the colour of the material, without a picture.
    Metal,
}

/// RGBA, 8 bits per channel.
#[derive(Clone)]
pub struct Image {
    pub width: u32,
    pub height: u32,
    pub pixels: Arc<[u8]>,
    /// The same for copies, and different for everything else that was ever made.
    pub id: u64,
}

impl Image {
    pub fn new(width: u32, height: u32, pixels: Vec<u8>) -> Self {
        static MADE: AtomicU64 = AtomicU64::new(0);
        Self { width, height, pixels: pixels.into(), id: MADE.fetch_add(1, Ordering::Relaxed) }
    }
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
    /// How much of the character's way through the world its joints do not notice, from 0 to 1.
    pub calm: f32,
    /// The same for every movement of the bone that the spring hangs on.
    pub follow: f32,
}

/// All shares are those of one step, 60 of which make a second.
#[derive(Clone)]
pub struct Joint {
    pub bone: usize,
    /// The swinging end, relative to the bone. Zero for a joint that stays in its place and only carries others.
    pub tail: Vec3,
    /// Share of the way back to its place that the end moves.
    pub pull: f32,
    /// Share of its speed that it loses.
    pub drag: f32,
    /// How much it follows the movement of its beginning, which keeps its direction in the world.
    pub hold: f32,
    /// How far the end is pulled, compared to the length of the bone.
    pub gravity: Vec3,
    /// How much of the gravity is missing in the rest pose, from 0 to 1.
    pub falloff: f32,
    pub radius: f32,
    pub limit: Option<Limit>,
}

/// How far a joint may turn away from its place.
#[derive(Clone, Copy)]
pub struct Limit {
    pub reach: Reach,
    /// Takes the axes of the limit into those of the bone. Its Y axis is the middle of what is allowed.
    pub axes: Quat,
}

/// Angles to each side, in radians.
#[derive(Clone, Copy)]
pub enum Reach {
    Cone(f32),
    /// Only from Y toward Z and back.
    Hinge(f32),
    /// From Y toward Z, and from there toward X.
    Window([f32; 2]),
}

/// A capsule fixed to a bone. A sphere has `from == to`.
#[derive(Clone, Copy)]
pub struct Collider {
    pub bone: usize,
    pub from: Vec3,
    pub to: Vec3,
    pub radius: f32,
    pub surface: Surface,
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Surface {
    /// Keeps bones outside, or only their ends.
    Outside {
        whole_bones: bool,
    },
    Inside,
    /// Endless, through `from`. Bones stay on the side of `to`.
    Plane,
}

/// Where a human has the eyes, as seen from the joints of the neck and of the head. 1 is the length of the torso.
const EYES: [(HumanBone, Vec3); 2] =
    [(HumanBone::Neck, Vec3::new(0.0, 0.22, 0.2)), (HumanBone::Head, Vec3::new(0.0, 0.06, 0.16))];

impl Model {
    /// Finds a bone by its human name (`leftHand`) or by its name in the file.
    pub fn bone(&self, name: &str) -> Option<usize> {
        HumanBone::from_name(name)
            .and_then(|bone| self.human[bone])
            .or_else(|| self.bones.iter().position(|bone| bone.name == name))
    }

    /// Which blend shapes move the eyelids, as `blink` does.
    pub fn lids(&self) -> Vec<bool> {
        let mut lids = vec![false; self.vertices.len()];
        let blink = self.shapes.iter().find(|shape| shape.name == "blink");
        blink.iter().flat_map(|blink| &blink.deltas).for_each(|delta| lids[delta.vertex as usize] = true);
        self.shapes.iter().map(|shape| shape.deltas.iter().any(|delta| lids[delta.vertex as usize])).collect()
    }

    /// How much of every vertex hangs on some human bones, from 0 to 255. `wanted` has a 1 for each of them, by its number. What has no
    /// human name counts to the bone that holds it, except for a tail, whose bit is [`TAIL`].
    pub fn shares(&self, wanted: u64) -> impl Iterator<Item = u8> {
        let owners = self.owners();
        self.vertices.iter().map(move |vertex| {
            let parts = vertex.joints.iter().zip(vertex.weights);
            let share: f32 =
                parts.filter(|(joint, _)| wanted >> owners[**joint as usize] & 1 == 1).map(|(_, weight)| weight).sum();
            (share * 255.0) as u8
        })
    }

    /// The bones of the tail with their places in it, from 0 to 1, and the way that each one goes at rest.
    pub fn tail(&self) -> Vec<(usize, f32, Vec3)> {
        let owners = self.owners();
        let place = |bone: usize| self.bones[bone].rest.w_axis.truncate();
        let mut depth = vec![0; self.bones.len()];
        let mut tail: Vec<(usize, f32, Vec3)> = Vec::new();
        for (i, bone) in self.bones.iter().enumerate().filter(|(i, _)| owners[*i] == TAIL) {
            let above = bone.parent.filter(|parent| owners[*parent] == TAIL);
            depth[i] = above.map_or(0, |parent| depth[parent] + 1);
            let next = (i + 1..self.bones.len()).find(|&next| self.bones[next].parent == Some(i) && owners[next] == TAIL);
            let way =
                next.map_or_else(|| above.map_or(Vec3::NEG_Z, |parent| place(i) - place(parent)), |next| place(next) - place(i));
            tail.push((i, depth[i] as f32, way.normalize_or(Vec3::NEG_Z)));
        }
        let last = tail.iter().map(|(_, depth, _)| *depth).fold(1.0, f32::max);
        tail.iter_mut().for_each(|(_, depth, _)| *depth /= last);
        tail
    }

    /// The bones where the ears begin, and whether each is on the left.
    pub fn ears(&self) -> Vec<(usize, bool)> {
        let owners = self.owners();
        let is_ear = |bone: usize| owners[bone] == HumanBone::Head as u32 && names_an_ear(&self.bones[bone].name);
        let begins = |bone: &usize| is_ear(*bone) && !self.bones[*bone].parent.is_some_and(is_ear);
        (0..self.bones.len()).filter(begins).map(|bone| (bone, self.bones[bone].rest.w_axis.x > 0.0)).collect()
    }

    /// The number of the human bone to which every bone belongs, or [`TAIL`].
    pub(crate) fn owners(&self) -> Vec<u32> {
        let place = |bone: usize| self.bones[bone].rest.w_axis;
        let [hips, spine] = [HumanBone::Hips, HumanBone::Spine].map(|bone| bone as u32);
        let behind = self.human[HumanBone::Hips]
            .zip(self.human[HumanBone::Head])
            .map(|(hips, head)| place(hips).z - place(head).y * TAIL_LEAST);
        // The rearmost place of everything that hangs on a bone.
        let mut rear: Vec<f32> = (0..self.bones.len()).map(|bone| place(bone).z).collect();
        for (i, bone) in self.bones.iter().enumerate().rev() {
            if let Some(parent) = bone.parent {
                rear[parent] = rear[parent].min(rear[i]);
            }
        }
        // The tail also counts as rear for what holds the hips, which would take the whole body along as a tail.
        let holders: Vec<usize> = std::iter::successors(self.human[HumanBone::Hips], |&bone| self.bones[bone].parent).collect();
        let mut owners: Vec<u32> = Vec::with_capacity(self.bones.len());
        for (i, bone) in self.bones.iter().enumerate() {
            let above = bone.parent.map_or(hips, |parent| owners[parent]);
            let can_be_tail = [hips, spine].contains(&above) && bone.parent.is_some() && !holders.contains(&i);
            let is_tail = can_be_tail && behind.is_some_and(|behind| rear[i] < behind);
            let own = self.human.0.iter().position(|human| *human == Some(i)).map(|human| human as u32);
            owners.push(own.unwrap_or(if is_tail { TAIL } else { above }));
        }
        owners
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
        let is_in_the_way = self.collar();
        let muzzle = self.find_muzzle(&regions);
        let region_of = |&index: &u32| self.vertices[index as usize].region(&regions);
        for part in &mut self.parts {
            let start = part.regions[0].start;
            let mut buckets: [Vec<u32>; 6] = Default::default();
            for triangle in self.indices[part.range()].as_chunks::<3>().0 {
                let [a, b, c] = triangle.each_ref().map(region_of);
                let middle = triangle.iter().map(|&index| self.vertices[index as usize].position).sum::<Vec3>() / 3.0;
                let region = if [a, b, c].contains(&Region::Head) {
                    let is_muzzle = muzzle.as_ref().is_some_and(|(_, is_in)| is_in(middle));
                    if is_muzzle { Region::Muzzle } else { Region::Head }
                } else if a != Region::Body && a == b && b == c {
                    a
                } else if triangle.iter().any(|&index| is_in_the_way(self.vertices[index as usize].position)) {
                    Region::Collar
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
        self.muzzle = muzzle.map(|(sight, _)| sight);
    }

    /// The way from the joint of the head to the eyes. Not every avatar has bones for them. Without, they are in the middle of what
    /// the head carries itself, without ears or hair that have bones of their own.
    pub fn eyes(&self) -> Option<Vec3> {
        let place = |bone: usize| self.bones[bone].rest.w_axis.truncate();
        let head = self.human[HumanBone::Head]?;
        let bones = [HumanBone::LeftEye, HumanBone::RightEye].map(|eye| self.human[eye]);
        if let [Some(left), Some(right)] = bones {
            return Some((place(left) + place(right)) / 2.0 - place(head));
        }
        let on_head =
            self.vertices.iter().filter(|vertex| (0..4).any(|k| vertex.joints[k] as usize == head && vertex.weights[k] > 0.5));
        let (sum, count) = on_head.fold((Vec3::ZERO, 0.0), |(sum, count), vertex| (sum + vertex.position, count + 1.0));
        (count > 0.0).then(|| sum / count - place(head))
    }

    fn torso(&self) -> Option<f32> {
        use HumanBone::{Head, Hips, Neck};
        let place = |bone: HumanBone| self.human[bone].map(|i| self.bones[i].rest.w_axis.truncate());
        Some(place(Hips)?.distance(place(Neck).or(place(Head))?)).filter(|torso| *torso > 0.0)
    }

    /// Finds what sticks out of the face below the eyes, and a place right in front of them from where one looks along the top of it.
    fn find_muzzle(&self, regions: &[Region]) -> Option<(Sight, impl Fn(Vec3) -> bool + use<>)> {
        let unit = self.torso()?;
        let joint = self.bones[self.human[HumanBone::Head]?].rest.w_axis.truncate();
        let eyes = joint + self.eyes()?;
        let head = || self.vertices.iter().filter(|vertex| vertex.region(regions) == Region::Head).map(|vertex| vertex.position);
        let middle = |width: f32| head().filter(move |point| (point.x - eyes.x).abs() < width * unit);
        let foremost = |points: &mut dyn Iterator<Item = Vec3>| points.map(|point| point.z).reduce(f32::max);
        let brow = foremost(&mut middle(0.04).filter(|point| (0.0..0.06 * unit).contains(&(point.y - eyes.y)))).unwrap_or(eyes.z);
        let tip = foremost(&mut middle(0.05).filter(|point| (0.0..0.35 * unit).contains(&(eyes.y - point.y))))?;
        if tip - brow < 0.04 * unit {
            return None;
        }
        let is_in = move |point: Vec3| {
            let ahead = point.z - brow;
            let width = 0.7 * ahead.max(0.0) + 0.09 * unit;
            ahead > -0.03 * unit && (point.x - eyes.x).abs() < width && point.y < eyes.y + 0.03 * unit
        };
        let from = brow + 0.15 * (tip - brow);
        let ridge: Vec<Vec3> = middle(0.05).filter(|point| is_in(*point)).collect();
        let ahead = || ridge.iter().filter(|point| point.z > from);
        // So high that even the tip is seen from above, and nothing touches the eyes.
        let over = ahead().map(|point| point.y + 0.84 * (point.z - from));
        let clear = ridge.iter().filter(|point| (point.z - from).abs() < 0.037 * unit).map(|point| point.y + 0.037 * unit);
        let height = over.chain(clear).reduce(f32::max)?;
        let dip = ahead().map(|point| (height - point.y).atan2(point.z - from)).reduce(f32::min)?;
        Some((Sight { eyes: Vec3::new(eyes.x, height, from) - joint, dip }, is_in))
    }

    /// Tells what is close to the eyes of somebody who wears the avatar, or in front of them while they look ahead. A game has them
    /// where its own character does, and not where a small avatar with a large head does. The neck can be shorter or longer, too, so
    /// this looks from both of its ends.
    fn collar(&self) -> impl Fn(Vec3) -> bool + use<> {
        let place = |bone: HumanBone| self.human[bone].map(|i| self.bones[i].rest.w_axis.truncate());
        let torso = self.torso().unwrap_or_default();
        let eyes = EYES.map(|(joint, way)| Some(place(joint).filter(|_| torso > 0.0)? + way * torso));
        move |point| {
            eyes.iter().flatten().any(|eyes| {
                let way = (point - eyes) / torso;
                let slope = 0.2 * way.xz().length() + 0.8 * way.z.max(0.0);
                way.length() < 0.24 || (way.length() < 0.8 && -way.y < slope)
            })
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

/// Names such as `L.dog_ear`, `Left ear0` and `rightEar1`, but neither `Earring` nor `Beard`.
fn names_an_ear(name: &str) -> bool {
    let letters: Vec<char> = name.chars().collect();
    letters.windows(3).enumerate().any(|(i, word)| {
        let begins = i == 0 || !letters[i - 1].is_alphabetic() || (word[0] == 'E' && letters[i - 1].is_lowercase());
        let rest: String = letters[i + 3..].iter().take_while(|letter| letter.is_lowercase()).collect();
        begins && word.iter().collect::<String>().eq_ignore_ascii_case("ear") && matches!(rest.as_str(), "" | "s")
    })
}

impl SkinVertex {
    /// The region of the bone that moves it most.
    fn region(&self, regions: &[Region]) -> Region {
        let heaviest = (0..4).max_by(|&a, &b| self.weights[a].total_cmp(&self.weights[b])).expect("four weights");
        regions[self.joints[heaviest] as usize]
    }
}

impl Part {
    /// A part whose triangles have not been sorted into regions yet.
    pub fn new(name: &str, material: usize, indices: Range<u32>) -> Self {
        let end = indices.end;
        Self { name: name.into(), material, regions: [indices, end..end, end..end, end..end, end..end, end..end] }
    }

    /// Where all of the part's indices are.
    pub fn range(&self) -> Range<usize> {
        self.regions[0].start as usize..self.regions[5].end as usize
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
