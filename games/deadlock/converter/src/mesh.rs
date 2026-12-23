//! Builds the avatar's mesh on the hero's skeleton and writes it into a copy of the hero's own mesh file.

use std::collections::{BTreeMap, HashMap};
use std::sync::Arc;

use anyhow::{Context, Result};
use glam::{Mat4, Vec3};
use sona::{Avatar, Basis, HUMAN_BONES, Instance, Rig, Trigger};

use crate::dmx::{Dmx, Value};
use crate::fit::Fitted;
use crate::hero::{Bone, FACE, Side, local};

/// The states of a hero that a material can tell apart.
pub const STATES: [Option<Trigger>; 3] = [None, Some(Trigger::LowHealth), Some(Trigger::Dead)];

/// Triangles that look the same in every state, with the material of the avatar in each. None where they are hidden.
pub struct Slot {
    pub materials: [Option<usize>; STATES.len()],
    pub indices: Vec<u32>,
}

pub struct Outfit {
    pub slots: Vec<Slot>,
    /// Shapes that the toggles set, with their strength.
    shapes: Vec<(usize, f32)>,
}

impl Outfit {
    /// Asks the engine what it would draw in every state.
    pub fn new(avatar: &Arc<Avatar>, toggles: &[bool]) -> Self {
        let rig = Rig::new(Basis::ENGINE, &[None; HUMAN_BONES]);
        let mut instance = Instance::new(avatar.clone(), Arc::new(rig));
        toggles.iter().enumerate().for_each(|(i, &on)| instance.set_toggle(i, on));
        let mut looks: BTreeMap<(u32, u32), [Option<usize>; STATES.len()]> = BTreeMap::new();
        for (i, state) in STATES.into_iter().enumerate() {
            state.iter().for_each(|&trigger| _ = instance.trigger(trigger, 1.0));
            for draw in instance.draws() {
                looks.entry((draw.first_index, draw.index_count)).or_default()[i] = Some(draw.material as usize);
            }
            state.iter().for_each(|&trigger| _ = instance.trigger(trigger, 0.0));
        }
        let mut slots: Vec<Slot> = Vec::new();
        for ((first, count), materials) in looks {
            let indices = &avatar.model.indices[first as usize..(first + count) as usize];
            match slots.iter_mut().find(|slot| slot.materials == materials) {
                Some(slot) => slot.indices.extend(indices),
                None => slots.push(Slot { materials, indices: indices.to_vec() }),
            }
        }
        let worn = avatar.toggles.iter().zip(toggles).filter(|(_, on)| **on);
        let shapes = worn.flat_map(|(change, _)| change.shapes.iter().copied()).collect();
        Self { slots, shapes }
    }
}

pub struct Mesh {
    vertices: Vec<Vertex>,
    /// Corners of triangles by the path of their material.
    sets: Vec<(String, Vec<i32>)>,
    /// How far vertices move and how their normals change, by the name of the hero's shape.
    shapes: HashMap<&'static str, Vec<(i32, Vec3, Vec3)>>,
}

struct Vertex {
    position: Vec3,
    normal: Vec3,
    uv: [f32; 2],
    /// At most four, heaviest first.
    weights: Vec<(usize, f32)>,
}

impl Mesh {
    /// The avatar in its outfit. `face` sets a shape for good; otherwise the face moves with the hero's.
    pub fn new(avatar: &Avatar, outfit: &Outfit, fitted: &Fitted, face: Option<&str>, materials: &[String]) -> Self {
        let model = &avatar.model;
        let find = |name: &str| model.shapes.iter().position(|shape| shape.name == name);
        let mut worn = outfit.shapes.clone();
        worn.extend(face.and_then(find).map(|shape| (shape, 1.0)));
        let mut own: Vec<(Vec3, Vec3)> = model.vertices.iter().map(|vertex| (vertex.position, vertex.normal)).collect();
        for &(shape, weight) in &worn {
            for delta in &model.shapes[shape].deltas {
                let (position, normal) = &mut own[delta.vertex as usize];
                *position += delta.position * weight;
                *normal += delta.normal * weight;
            }
        }

        // Only what triangles use, in the order they use it.
        let mut order: Vec<u32> = Vec::new();
        let mut places: HashMap<u32, i32> = HashMap::new();
        let sets = materials.iter().zip(&outfit.slots).map(|(path, slot)| {
            let corners = slot.indices.iter().map(|&index| {
                *places.entry(index).or_insert_with(|| {
                    order.push(index);
                    order.len() as i32 - 1
                })
            });
            (path.clone(), corners.collect())
        });
        let sets = sets.collect();

        let stretch = |vertex: u32| {
            let vertex = &model.vertices[vertex as usize];
            let influences = vertex.joints.iter().zip(vertex.weights);
            influences.fold(Mat4::ZERO, |sum, (&joint, weight)| sum + fitted.palette[joint as usize] * weight)
        };
        // Normals of a stretched limb lean the other way.
        let lean = |stretch: Mat4, normal| stretch.inverse().transpose().transform_vector3(normal).normalize_or(Vec3::Z);
        let vertices = order.iter().map(|&index| {
            let (vertex, (position, normal)) = (&model.vertices[index as usize], own[index as usize]);
            let position = stretch(index).transform_point3(position);
            let shares = vertex.joints.iter().zip(vertex.weights).flat_map(|(&joint, weight)| {
                fitted.owners[joint as usize].shares(position).map(|(bone, share)| (bone, weight * share))
            });
            Vertex { position, normal: lean(stretch(index), normal), uv: vertex.uv.into(), weights: heaviest(shares) }
        });
        let vertices: Vec<Vertex> = vertices.collect();

        let mut shapes = HashMap::new();
        // A face that a toggle already changed would break if it also blinked.
        for (name, shape, strength, side) in FACE.into_iter().filter(|_| worn.is_empty()) {
            let Some(shape) = find(shape) else { continue };
            let moved = model.shapes[shape].deltas.iter().filter_map(|delta| {
                let place = *places.get(&delta.vertex)?;
                let vertex = &vertices[place as usize];
                let stretch = stretch(delta.vertex);
                let normal = lean(stretch, own[delta.vertex as usize].1 + delta.normal * strength) - vertex.normal;
                let is_there = side.is_none_or(|side| (vertex.position.y >= 0.0) == (side == Side::Left));
                is_there.then(|| (place, stretch.transform_vector3(delta.position * strength), normal))
            });
            shapes.insert(name, moved.collect());
        }
        Self { vertices, sets, shapes }
    }

    /// Stands in for the pieces of the hero that the avatar replaces: a speck inside the body.
    pub fn speck(pelvis: usize, bones: &[Bone], material: &str) -> Self {
        let place = bones[pelvis].world.w_axis.truncate();
        let vertex = |offset| Vertex { position: place + offset, normal: Vec3::Z, uv: [0.5; 2], weights: vec![(pelvis, 1.0)] };
        let vertices = [Vec3::ZERO, Vec3::X * 0.05, Vec3::Y * 0.05].map(vertex).into();
        Self { vertices, sets: vec![(material.into(), vec![0, 1, 2])], shapes: HashMap::new() }
    }

    /// Puts the mesh into a file of the hero, whose skeleton and rules for the face stay. The first `known` bones are the
    /// hero's own.
    pub fn write(&self, hero: &[u8], bones: &[Bone], known: usize) -> Result<Vec<u8>> {
        let mut dmx = Dmx::read(hero)?;
        let model = dmx.elements[0].element("model").context("the hero's mesh has no model")?;
        let mut joints: Vec<usize> = dmx.elements[model].elements("jointList").collect();
        let mut places = HashMap::new();
        for (i, &joint) in joints.iter().enumerate() {
            places.insert(dmx.elements[joint].name.clone(), i);
        }
        for bone in &bones[known..] {
            let (place, turn, _) = local(bones, bone);
            let place = [("position", Value::vector(place.into())), ("orientation", Value::quaternion(turn.into()))];
            let transform = dmx.add("DmeTransform", &bone.name, place);
            let joint = [("transform", Value::Element(Some(transform))), ("visible", Value::bool(true))];
            let joint = dmx.add("DmeJoint", &bone.name, joint);
            let parent = &bones[bone.parent.expect("new bones hang on the hero's")].name;
            let parent = joints[*places.get(parent).with_context(|| format!("the hero's mesh has no bone {parent}"))?];
            let children = dmx.elements[parent].elements("children").chain([joint]).collect();
            dmx.elements[parent].set("children", Value::elements(children));
            places.insert(bone.name.clone(), joints.len());
            joints.push(joint);
        }
        dmx.elements[model].set("jointList", Value::elements(joints));

        let mesh = self.add_to(&mut dmx, bones, &places)?;
        let has_shape = |child: &usize| dmx.elements[*child].element("shape").is_some();
        let (meshes, mut children): (Vec<usize>, Vec<usize>) = dmx.elements[model].elements("children").partition(has_shape);
        let first = *meshes.first().context("the hero's mesh file is empty")?;
        dmx.elements[first].set("shape", Value::Element(Some(mesh)));
        children.push(first);
        dmx.elements[model].set("children", Value::elements(children));
        self.add_shapes(&mut dmx, mesh);
        Ok(dmx.write())
    }

    /// `places` has the numbers of the bones in the file.
    fn add_to(&self, dmx: &mut Dmx, bones: &[Bone], places: &HashMap<String, usize>) -> Result<usize> {
        let (mut joints, mut weights) = (Vec::new(), Vec::new());
        for vertex in &self.vertices {
            for slot in 0..4 {
                let (bone, weight) = vertex.weights.get(slot).copied().unwrap_or((vertex.weights[0].0, 0.0));
                let bone = &bones[bone].name;
                joints.push(*places.get(bone).with_context(|| format!("the hero's mesh has no bone {bone}"))? as i32);
                weights.push([weight]);
            }
        }
        let each = || Value::ints(0..self.vertices.len() as i32);
        let names = ["position$0", "normal$0", "texcoord$0", "color$0", "blendweights$0", "blendindices$0"];
        let data = [
            ("vertexFormat", Value::Texts(names.map(String::from).into())),
            ("jointCount", Value::ints([4]).single()),
            ("flipVCoordinates", Value::bool(false)),
            ("position$0", Value::vectors(self.vertices.iter().map(|vertex| vertex.position.into()))),
            ("position$0Indices", each()),
            ("normal$0", Value::vectors(self.vertices.iter().map(|vertex| vertex.normal.into()))),
            ("normal$0Indices", each()),
            ("texcoord$0", Value::vectors(self.vertices.iter().map(|vertex| vertex.uv))),
            ("texcoord$0Indices", each()),
            // The game multiplies colour and opacity by this.
            ("color$0", Value::vectors(self.vertices.iter().map(|_| [1.0; 4]))),
            ("color$0Indices", each()),
            ("blendweights$0", Value::vectors(weights)),
            ("blendindices$0", Value::ints(joints)),
        ];
        let data = dmx.add("DmeVertexData", "bind", data);
        let mut faces = Vec::new();
        for (path, corners) in &self.sets {
            let material = dmx.add("DmeMaterial", path, [("mtlName", Value::Text(path.clone()))]);
            let corners = corners.as_chunks::<3>().0.iter().flat_map(|[a, b, c]| [*a, *b, *c, -1]);
            let set = [("material", Value::Element(Some(material))), ("faces", Value::ints(corners))];
            faces.push(dmx.add("DmeFaceSet", path, set));
        }
        let mesh = [
            ("visible", Value::bool(true)),
            ("bindState", Value::Element(Some(data))),
            ("currentState", Value::Element(Some(data))),
            ("baseStates", Value::elements(vec![data])),
            ("faceSets", Value::elements(faces)),
        ];
        Ok(dmx.add("DmeMesh", "sona", mesh))
    }

    /// Gives the mesh every shape that the hero's rules mention. Those without a counterpart do nothing.
    fn add_shapes(&self, dmx: &mut Dmx, mesh: usize) {
        let operator = dmx.elements[0].element("combinationOperator").filter(|_| !self.shapes.is_empty());
        let rules_of = |operator: usize| {
            let shapes = |rules: &usize| dmx.elements[*rules].elements("deltaStates").count();
            Some((operator, dmx.elements[operator].elements("targets").max_by_key(shapes)?))
        };
        let Some((operator, rules)) = operator.and_then(rules_of) else {
            dmx.elements[0].attributes.retain(|(name, _)| name != "combinationOperator");
            return;
        };
        let rule_name = |rule: usize| dmx.elements[rule].name.clone();
        let names: Vec<String> = dmx.elements[rules].elements("deltaStates").map(rule_name).collect();
        let mut shapes = Vec::new();
        for name in &names {
            let still = vec![(0, Vec3::ZERO, Vec3::ZERO)];
            let moved = self.shapes.get(name.as_str()).filter(|moved| !moved.is_empty()).unwrap_or(&still);
            let places = || Value::ints(moved.iter().map(|(vertex, ..)| *vertex));
            let data = [
                ("vertexFormat", Value::Texts(vec!["position$0".into(), "normal$0".into()])),
                ("corrected", Value::bool(true)),
                ("position$0", Value::vectors(moved.iter().map(|(_, position, _)| (*position).into()))),
                ("position$0Indices", places()),
                ("normal$0", Value::vectors(moved.iter().map(|(.., normal)| (*normal).into()))),
                ("normal$0Indices", places()),
            ];
            shapes.push(dmx.add("DmeVertexDeltaData", name, data));
        }
        dmx.elements[mesh].set("deltaStates", Value::elements(shapes));
        for weights in ["deltaStateWeights", "deltaStateWeightsLagged"] {
            dmx.elements[mesh].set(weights, Value::vectors(names.iter().map(|_| [0.0; 2])));
        }
        dmx.elements[rules].set("target", Value::Element(Some(mesh)));
        dmx.elements[operator].set("targets", Value::elements(vec![rules]));
    }
}

/// Adds up influences on the same bone and keeps the four that the game can use.
fn heaviest(influences: impl Iterator<Item = (usize, f32)>) -> Vec<(usize, f32)> {
    let mut sums: Vec<(usize, f32)> = Vec::new();
    for (bone, weight) in influences {
        match sums.iter_mut().find(|(known, _)| *known == bone) {
            Some((_, sum)) => *sum += weight,
            None => sums.push((bone, weight)),
        }
    }
    sums.sort_by(|a, b| b.1.total_cmp(&a.1));
    sums.truncate(4);
    let total: f32 = sums.iter().map(|(_, weight)| weight).sum();
    sums.into_iter().map(|(bone, weight)| (bone, weight / total)).collect()
}
