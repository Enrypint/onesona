//! A model on its way out of another program's file. The readers fill in a [`Scene`]; [`Scene::stand`] makes a [`Body`] of
//! it: one skeleton without scaled bones, and meshes that stand in its rest pose.

use std::collections::{HashMap, HashSet};
use std::rc::Rc;

use glam::{DAffine3, DMat3, DMat4, DQuat, DVec3, Vec2, Vec3};
use sona::HumanBone;

use crate::looks;

pub type Humans = HashMap<HumanBone, usize>;

#[derive(Clone, Default)]
pub struct Scene {
    pub nodes: Vec<Node>,
    pub meshes: Vec<Mesh>,
    pub materials: Vec<Material>,
}

#[derive(Clone, Default)]
pub struct Node {
    pub name: String,
    pub parent: Option<usize>,
    /// What it is shown and hidden with, where that is something else.
    pub owner: Option<usize>,
    pub place: Place,
    /// Where a skin was bound to it, which tells more than where it was when the file was saved.
    pub bind: Option<DAffine3>,
    pub is_hidden: bool,
    /// Its place among others on the same node. Equal ones stand as they are listed.
    pub order: usize,
}

/// Where a node is, seen from its parent.
#[derive(Clone, Copy)]
pub struct Place {
    pub position: DVec3,
    pub rotation: DQuat,
    pub scale: DVec3,
}

/// A mesh on a node. Copies share the geometry.
#[derive(Clone)]
pub struct Mesh {
    pub name: String,
    pub node: usize,
    pub shape: Rc<Geometry>,
    /// From the space of the points to the node.
    pub offset: DAffine3,
    /// The bones of the skin, each with the way from the space of the points to it.
    pub joints: Vec<(usize, DAffine3)>,
    /// A material for every one of the geometry's parts.
    pub materials: Vec<usize>,
    /// How far each of the blend shapes is moved from the beginning.
    pub weights: Vec<f32>,
    /// Shapes that are moved from the beginning, but that a switch takes back.
    pub undone: Vec<usize>,
    pub is_hidden: bool,
}

#[derive(Default)]
pub struct Geometry {
    pub points: Vec<Vec3>,
    pub corners: Vec<Corner>,
    /// Triangles, one list for every material.
    pub parts: Vec<Vec<u32>>,
    /// Numbers of the joints and their weights, for every point. Empty without a skin.
    pub skin: Vec<[(u16, f32); 4]>,
    pub shapes: Vec<Shape>,
}

impl Geometry {
    /// Takes the triangles out whose points all are `out`. None if that would be all of them, or nothing.
    pub fn split(&self, is_out: impl Fn(u32) -> bool) -> Option<[Self; 2]> {
        let out: Vec<bool> = (0..self.points.len() as u32).map(is_out).collect();
        let goes = |triangle: &[u32; 3]| triangle.iter().all(|&corner| out[self.corners[corner as usize].point as usize]);
        let triangles = || self.parts.iter().flat_map(|part| part.as_chunks::<3>().0);
        if triangles().all(&goes) || !triangles().any(&goes) {
            return None;
        }
        Some([false, true].map(|wanted| {
            let mut corners = Vec::new();
            let mut place_of = vec![None; self.corners.len()];
            let mut keep = |corner: u32| {
                *place_of[corner as usize].get_or_insert_with(|| {
                    corners.push(self.corners[corner as usize]);
                    corners.len() as u32 - 1
                })
            };
            let part = |part: &Vec<u32>| -> Vec<u32> {
                part.as_chunks::<3>()
                    .0
                    .iter()
                    .filter(|triangle| goes(triangle) == wanted)
                    .flatten()
                    .map(|&corner| keep(corner))
                    .collect()
            };
            let parts = self.parts.iter().map(part).collect();
            Self { points: self.points.clone(), corners, parts, skin: self.skin.clone(), shapes: self.shapes.clone() }
        }))
    }
}

/// Several corners share a point where a texture or the light has an edge.
#[derive(Clone, Copy)]
pub struct Corner {
    pub point: u32,
    pub normal: Vec3,
    pub uv: Vec2,
}

/// A blend shape: how far it moves points and turns their normals.
#[derive(Clone)]
pub struct Shape {
    pub name: String,
    pub moves: Vec<(u32, Vec3, Vec3)>,
}

#[derive(Clone, Default)]
pub struct Material {
    pub name: String,
    /// Colours are linear.
    pub color: [f32; 4],
    pub glow: [f32; 3],
    /// Paths of pictures.
    pub texture: Option<String>,
    /// Pictures that limit the glow together: its own, and masks.
    pub glow_textures: Vec<String>,
    pub normal_texture: Option<String>,
    /// None where the file does not say, so that the picture has to tell.
    pub alpha: Option<Alpha>,
    pub is_double_sided: bool,
    pub is_toon: bool,
    /// How a shader changes the colours of the picture: turns of the colour wheel, saturation and brightness.
    pub tone: Option<[f32; 3]>,
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Alpha {
    Opaque,
    Mask(f32),
    Blend,
}

pub struct Body {
    pub bones: Vec<Bone>,
    pub pieces: Vec<Piece>,
    /// Where every node of the scene stands.
    pub worlds: Vec<DAffine3>,
}

pub struct Bone {
    pub name: String,
    pub parent: Option<usize>,
    pub rotation: DQuat,
    pub position: DVec3,
}

/// A mesh in the rest pose.
pub struct Piece {
    pub name: String,
    pub is_hidden: bool,
    pub positions: Vec<Vec3>,
    pub normals: Vec<Vec3>,
    pub uvs: Vec<Vec2>,
    pub joints: Vec<[u16; 4]>,
    pub weights: Vec<[f32; 4]>,
    /// Material and triangles.
    pub parts: Vec<(usize, Vec<u32>)>,
    pub shapes: Vec<Shape>,
}

impl Default for Place {
    fn default() -> Self {
        Self { position: DVec3::ZERO, rotation: DQuat::IDENTITY, scale: DVec3::ONE }
    }
}

impl Place {
    pub fn matrix(&self) -> DAffine3 {
        DAffine3::from_scale_rotation_translation(self.scale, self.rotation.normalize(), self.position)
    }
}

impl Scene {
    /// Where every node is in the world. With `bound`, bones are where their skins were bound.
    pub fn worlds(&self, bound: bool) -> Vec<DAffine3> {
        let mut worlds: Vec<Option<DAffine3>> = vec![None; self.nodes.len()];
        for start in 0..self.nodes.len() {
            // Up to a node that is known, then down again.
            let mut path = vec![start];
            while let Some(parent) = self.nodes[path[path.len() - 1]].parent
                && worlds[parent].is_none()
                && path.len() <= self.nodes.len()
            {
                path.push(parent);
            }
            for node in path.into_iter().rev() {
                let Node { parent, place, bind, .. } = &self.nodes[node];
                let above = parent.and_then(|parent| worlds[parent]).unwrap_or(DAffine3::IDENTITY);
                worlds[node] = Some(bind.filter(|_| bound).unwrap_or(above * place.matrix()));
            }
        }
        worlds.into_iter().flatten().collect()
    }

    /// Nodes by their path from one of them.
    pub fn paths(&self, root: usize) -> HashMap<String, usize> {
        let mut children = vec![Vec::new(); self.nodes.len()];
        for (i, node) in self.nodes.iter().enumerate() {
            node.parent.into_iter().for_each(|parent| children[parent].push(i));
        }
        let mut paths = HashMap::from([(String::new(), root)]);
        let mut seen = HashSet::from([root]);
        let mut pending = vec![(String::new(), root)];
        while let Some((path, node)) = pending.pop() {
            for &child in children[node].iter().filter(|child| seen.insert(**child)) {
                let name = &self.nodes[child].name;
                let path = if path.is_empty() { name.clone() } else { format!("{path}/{name}") };
                paths.entry(path.clone()).or_insert(child);
                pending.push((path, child));
            }
        }
        paths
    }

    /// Hangs a node on another one. It still belongs to what it was a part of.
    pub fn hang(&mut self, node: usize, holder: usize, place: Place) {
        let node = &mut self.nodes[node];
        node.owner = node.owner.or(node.parent);
        (node.parent, node.place) = (Some(holder), place);
    }

    /// A node and everything that it hangs on.
    pub fn above(&self, node: usize) -> impl Iterator<Item = usize> {
        std::iter::successors(Some(node), |&node| self.nodes[node].parent).take(self.nodes.len())
    }

    /// A node and everything that it is hidden with.
    pub fn owners(&self, node: usize) -> impl Iterator<Item = usize> {
        std::iter::successors(Some(node), |&node| self.nodes[node].owner.or(self.nodes[node].parent)).take(self.nodes.len())
    }

    pub fn is_hidden(&self, mesh: &Mesh) -> bool {
        mesh.is_hidden || self.owners(mesh.node).any(|node| self.nodes[node].is_hidden)
    }

    /// Nodes that move something: joints of skins, and those that carry a rigid mesh.
    pub fn moving(&self) -> HashSet<usize> {
        let mut moving = HashSet::new();
        for mesh in &self.meshes {
            if mesh.joints.is_empty() {
                moving.insert(mesh.node);
            }
            for (joint, weight) in mesh.shape.skin.iter().flatten() {
                if let Some((node, _)) = mesh.joints.get(*joint as usize).filter(|_| *weight > 0.0) {
                    moving.insert(*node);
                }
            }
        }
        moving
    }

    /// Makes one body of everything. `extra` bones stay even when they move nothing.
    pub fn stand(&self, bound: bool, humans: &Humans, extra: &[usize]) -> (Body, HashMap<usize, usize>) {
        let mut worlds = self.worlds(bound);
        let fix = upright(&worlds, humans);
        worlds.iter_mut().for_each(|world| *world = fix * *world);

        let moving = self.moving();
        let kept = self.kept(&moving, humans, extra);
        let mut taken = HashSet::new();
        let names: Vec<String> = self.meshes.iter().map(|mesh| unused(&mesh.name, &mut taken)).collect();
        let mut bone_of = HashMap::new();
        let mut bones = Vec::new();
        for &node in &kept {
            let (rotation, position) = rigid(&worlds[node]);
            let mut above = self.nodes[node].parent;
            while let Some(parent) = above.filter(|parent| !bone_of.contains_key(parent)) {
                above = self.nodes[parent].parent;
            }
            bone_of.insert(node, bones.len());
            let parent = above.map(|parent| bone_of[&parent]);
            bones.push(Bone { name: unused(&self.nodes[node].name, &mut taken), parent, rotation, position });
        }
        let named = self.meshes.iter().zip(names);
        let pieces = named.map(|(mesh, name)| Piece { name, ..self.piece(mesh, &worlds, &bone_of) }).collect();
        (Body { bones, pieces, worlds }, bone_of)
    }

    /// The nodes that become bones, parents first: those that matter, what they hang on, and the tips of chains, which tell where
    /// the last bone points.
    fn kept(&self, moving: &HashSet<usize>, humans: &Humans, extra: &[usize]) -> Vec<usize> {
        let mut kept: HashSet<usize> = moving.iter().chain(humans.values()).chain(extra).copied().collect();
        let mut children = vec![Vec::new(); self.nodes.len()];
        for (i, node) in self.nodes.iter().enumerate() {
            node.parent.into_iter().for_each(|parent| children[parent].push(i));
        }
        children.iter_mut().for_each(|children| children.sort_by_key(|&child| self.nodes[child].order));
        let carries: HashSet<usize> = self.meshes.iter().map(|mesh| mesh.node).collect();
        for &node in moving {
            if let [tip] = children[node][..]
                && !carries.contains(&tip)
            {
                kept.insert(tip);
            }
        }
        for node in kept.clone() {
            let mut above = self.nodes[node].parent;
            while let Some(parent) = above.filter(|parent| kept.insert(*parent)) {
                above = self.nodes[parent].parent;
            }
        }
        let mut order = Vec::new();
        let mut pending: Vec<usize> = (0..self.nodes.len()).rev().filter(|&i| self.nodes[i].parent.is_none()).collect();
        while let Some(node) = pending.pop() {
            order.extend(kept.contains(&node).then_some(node));
            pending.extend(children[node].iter().rev());
        }
        order
    }

    fn piece(&self, mesh: &Mesh, worlds: &[DAffine3], bone_of: &HashMap<usize, usize>) -> Piece {
        let shape = &*mesh.shape;
        let rigid = worlds[mesh.node] * mesh.offset;
        let joints: Vec<DAffine3> = mesh.joints.iter().map(|(node, to_bone)| worlds[*node] * *to_bone).collect();
        let place_of = |point: usize| {
            let skin = shape.skin.get(point).filter(|skin| skin.iter().any(|(_, weight)| *weight > 0.0));
            let Some(skin) = skin.filter(|_| !joints.is_empty()) else { return DMat4::from(rigid) };
            skin.iter().fold(DMat4::ZERO, |sum, &(joint, weight)| sum + DMat4::from(joints[joint as usize]) * weight as f64)
        };
        let places: Vec<DMat4> = (0..shape.points.len()).map(place_of).collect();

        let mut points = shape.points.clone();
        let mut turns = vec![Vec3::ZERO; points.len()];
        let mut shapes = Vec::new();
        let mut corners_of = vec![Vec::new(); points.len()];
        for (i, corner) in shape.corners.iter().enumerate() {
            corners_of[corner.point as usize].push(i as u32);
        }
        for (i, Shape { name, moves }) in shape.shapes.iter().enumerate() {
            // What is moved from the beginning belongs to the body, and the shape does the rest.
            let weight = mesh.weights.get(i).copied().unwrap_or_default();
            if weight != 0.0 {
                for &(point, moved, turned) in moves {
                    points[point as usize] += moved * weight;
                    turns[point as usize] += turned * weight;
                }
            }
            let mut add = |name: String, share: f64| {
                let mut placed: Vec<_> = moves
                    .iter()
                    .flat_map(|&(point, moved, turned)| {
                        let place = places[point as usize];
                        let [moved, turned] = [moved, turned].map(|v| (place.transform_vector3(v.as_dvec3()) * share).as_vec3());
                        corners_of[point as usize].iter().map(move |&corner| (corner, moved, turned))
                    })
                    .filter(|(_, moved, _)| moved.length_squared() > 1e-12)
                    .collect();
                placed.sort_unstable_by_key(|(corner, ..)| *corner);
                placed.dedup_by_key(|(corner, ..)| *corner);
                if !placed.is_empty() {
                    shapes.push(Shape { name, moves: placed });
                }
            };
            add(name.clone(), (1.0 - weight).clamp(0.0, 1.0) as f64);
            if mesh.undone.contains(&i) {
                add(looks::minus(name), -weight as f64);
            }
        }

        let own = bone_of.get(&self.first_joint(mesh)).copied().unwrap_or_default() as u16;
        let mut piece = Piece {
            name: String::new(),
            is_hidden: self.is_hidden(mesh),
            positions: Vec::with_capacity(shape.corners.len()),
            normals: Vec::with_capacity(shape.corners.len()),
            uvs: shape.corners.iter().map(|corner| corner.uv).collect(),
            joints: Vec::with_capacity(shape.corners.len()),
            weights: Vec::with_capacity(shape.corners.len()),
            parts: Vec::new(),
            shapes,
        };
        for corner in &shape.corners {
            let point = corner.point as usize;
            let place = places[point];
            piece.positions.push(place.transform_point3(points[point].as_dvec3()).as_vec3());
            let normal = place.transform_vector3((corner.normal + turns[point]).as_dvec3());
            piece.normals.push(normal.normalize_or(DVec3::Y).as_vec3());
            let skin = shape.skin.get(point).filter(|skin| !joints.is_empty() && skin.iter().any(|(_, weight)| *weight > 0.0));
            let skin = skin.copied().unwrap_or([(u16::MAX, 1.0), (0, 0.0), (0, 0.0), (0, 0.0)]);
            piece.weights.push(skin.map(|(_, weight)| weight));
            piece.joints.push(skin.map(|(joint, weight)| match joint {
                _ if weight <= 0.0 => own,
                u16::MAX => own,
                joint => bone_of[&mesh.joints[joint as usize].0] as u16,
            }));
        }
        let is_mirrored = places.first().is_some_and(|place| place.determinant() < 0.0);
        for (part, triangles) in shape.parts.iter().enumerate().filter(|(_, triangles)| !triangles.is_empty()) {
            let mut triangles = triangles.clone();
            if is_mirrored {
                triangles.as_chunks_mut::<3>().0.iter_mut().for_each(|triangle| triangle.swap(1, 2));
            }
            piece.parts.push((mesh.materials[part], triangles));
        }
        piece
    }

    /// The bone for points that no other one holds.
    fn first_joint(&self, mesh: &Mesh) -> usize {
        let held = mesh.shape.skin.iter().flatten().find(|(_, weight)| *weight > 0.0);
        held.map_or(mesh.node, |(joint, _)| mesh.joints[*joint as usize].0)
    }
}

fn unused(name: &str, taken: &mut HashSet<String>) -> String {
    let name = if name.is_empty() { "Part" } else { name };
    let mut names = (1..).map(|i| if i == 1 { name.to_owned() } else { format!("{name} {i}") });
    names.find(|name| taken.insert(name.clone())).expect("numbers do not end")
}

/// A matrix without its scale.
fn rigid(world: &DAffine3) -> (DQuat, DVec3) {
    let mut axes = [world.x_axis, world.y_axis, world.z_axis];
    if world.matrix3.determinant() < 0.0 {
        axes[0] = -axes[0];
    }
    let x = axes[0].normalize_or(DVec3::X);
    let y = (axes[1] - x * axes[1].dot(x)).normalize_or(x.any_orthonormal_vector());
    (DQuat::from_mat3(&DMat3::from_cols(x, y, x.cross(y))).normalize(), world.translation)
}

/// What makes a body stand upright, look along +Z and measure metres. Files do not always say which axes and units they mean.
fn upright(worlds: &[DAffine3], humans: &Humans) -> DAffine3 {
    use HumanBone::{Head, Hips, LeftFoot, LeftUpperArm, LeftUpperLeg, RightUpperArm, RightUpperLeg};
    let at = |bone: HumanBone| humans.get(&bone).map(|&node| worlds[node].translation);
    let between = |from, to| Some(at(to)? - at(from)?);
    let (Some(up), Some(left)) =
        (between(Hips, Head), between(RightUpperArm, LeftUpperArm).or_else(|| between(RightUpperLeg, LeftUpperLeg)))
    else {
        return DAffine3::IDENTITY;
    };
    let axis = |v: DVec3| {
        let longest = v.abs().max_position();
        DVec3::AXES[longest] * v[longest].signum()
    };
    let (up_axis, left_axis) = (axis(up), axis(left));
    let turn = if up_axis.dot(left_axis) == 0.0 {
        DQuat::from_mat3(&DMat3::from_cols(left_axis, up_axis, left_axis.cross(up_axis)).transpose())
    } else {
        DQuat::IDENTITY
    };
    // From the feet to the head. Nobody is ten metres tall, but many files say so.
    let mut height = up.length() + between(LeftFoot, Hips).map_or(up.length(), DVec3::length);
    let mut scale = 1.0;
    while height > 10.0 && height.is_finite() {
        (height, scale) = (height / 10.0, scale / 10.0);
    }
    while height < 0.1 && height > 0.0 {
        (height, scale) = (height * 10.0, scale * 10.0);
    }
    DAffine3::from_scale_rotation_translation(DVec3::splat(scale), turn, DVec3::ZERO)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_thing_in_a_hand_hides_with_what_it_belongs_to() {
        let node = |parent| Node { parent, ..Node::default() };
        let mut scene = Scene { nodes: vec![node(None), node(Some(0)), node(None)], ..Scene::default() };
        scene.hang(1, 2, Place::default());
        scene.hang(1, 2, Place::default());
        assert_eq!(scene.above(1).collect::<Vec<_>>(), [1, 2]);
        assert_eq!(scene.owners(1).collect::<Vec<_>>(), [1, 0]);
    }
}
