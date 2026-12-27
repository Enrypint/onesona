//! Reads glTF binaries and VRM 0.x / 1.0 avatars into a [`Model`].

use std::collections::HashMap;
use std::f32::consts::PI;
use std::io::Cursor;
use std::ops::Range;
use std::rc::Rc;

use glam::{Mat4, Quat, Vec2, Vec3};
use gltf::{Accessor, Document, Gltf, Primitive, Semantic, image::Source, mesh::Mode};
use image::ImageReader;
use image::imageops::FilterType;
use serde_json::Value;

use crate::chain::segments;
use crate::human::{HumanBone, recognise};
use crate::limits::{self, Quota};
use crate::manifest::{Manifest, SpringSettings};
use crate::model::*;
use crate::{Error, Result};

/// Textures larger than `max_texture` pixels are scaled down.
pub fn import(bytes: &[u8], max_texture: u32) -> Result<Model> {
    limits::check_file(bytes)?;
    let Gltf { document, blob } = Gltf::from_slice_without_validation(bytes)?;
    let blob = blob.unwrap_or_default();
    limits::check_claims(&document, &blob)?;
    let mut import = Import {
        document: &document,
        blob: &blob,
        vrm: Vrm::of(&document),
        max_texture,
        model: Model::default(),
        bone_of: vec![None; document.nodes().len()],
        image_of: HashMap::new(),
        shape_names: Vec::new(),
        vertices_of: Vec::new(),
        targets: HashMap::new(),
        moved: limits::MOVED.quota(),
    };
    import.bones()?;
    import.humanoid();
    import.materials()?;
    import.meshes()?;
    import.expressions()?;
    import.springs()?;
    limits::check_numbers(&import.model)?;
    Ok(import.model)
}

/// Reads a picture that lies beside the model, as an author gives it to a material.
pub fn picture(bytes: &[u8], max_texture: u32) -> Result<Image> {
    limits::check_picture(bytes)?;
    decode(limits::picture(bytes)?, max_texture)
}

fn decode(mut picture: ImageReader<Cursor<&[u8]>>, max_texture: u32) -> Result<Image> {
    picture.no_limits();
    let mut decoded = picture.decode()?;
    if decoded.width().max(decoded.height()) > max_texture {
        decoded = decoded.resize(max_texture, max_texture, FilterType::Triangle);
    }
    let pixels = decoded.into_rgba8();
    Ok(Image::new(pixels.width(), pixels.height(), pixels.into_raw()))
}

/// Fills a new manifest with what the model says about itself.
pub fn describe(bytes: &[u8]) -> Result<Manifest> {
    limits::check_file(bytes)?;
    let Gltf { document, .. } = Gltf::from_slice_without_validation(bytes)?;
    let text = |value: &Value| value.as_str().unwrap_or_default().to_owned();
    Ok(match Vrm::of(&document) {
        Vrm::None => Manifest::default(),
        Vrm::V0(vrm) => Manifest {
            name: text(&vrm["meta"]["title"]),
            version: text(&vrm["meta"]["version"]),
            authors: vec![text(&vrm["meta"]["author"])],
            license: text(&vrm["meta"]["licenseName"]),
            ..Manifest::default()
        },
        Vrm::V1(vrm) => Manifest {
            name: text(&vrm["meta"]["name"]),
            version: text(&vrm["meta"]["version"]),
            authors: list(&vrm["meta"]["authors"]).iter().map(text).collect(),
            license: text(&vrm["meta"]["licenseUrl"]),
            ..Manifest::default()
        },
    })
}

#[derive(Clone, Copy)]
enum Vrm<'a> {
    None,
    V0(&'a Value),
    V1(&'a Value),
}

impl<'a> Vrm<'a> {
    fn of(document: &'a Document) -> Self {
        if let Some(vrm) = document.extension_value("VRMC_vrm") {
            Vrm::V1(vrm)
        } else if let Some(vrm) = document.extension_value("VRM") {
            Vrm::V0(vrm)
        } else {
            Vrm::None
        }
    }
}

struct Import<'a> {
    document: &'a Document,
    blob: &'a [u8],
    vrm: Vrm<'a>,
    max_texture: u32,
    model: Model,
    /// Bone index by node index.
    bone_of: Vec<Option<usize>>,
    image_of: HashMap<usize, usize>,
    /// Morph target names by mesh index.
    shape_names: Vec<Vec<String>>,
    /// Mesh index and vertices of every primitive that was imported.
    vertices_of: Vec<(usize, Range<u32>)>,
    /// Morph targets by the numbers of their lists, because materials often share them.
    targets: HashMap<[Option<usize>; 2], Rc<[Delta]>>,
    /// How much more blend shapes may move.
    moved: Quota,
}

impl Import<'_> {
    /// Every node becomes a bone.
    fn bones(&mut self) -> Result<()> {
        // VRM 0.x avatars face -Z.
        let turn = if matches!(self.vrm, Vrm::V0(_)) { Quat::from_rotation_y(PI) } else { Quat::IDENTITY };
        let Some(scene) = self.document.default_scene().or_else(|| self.document.scenes().next()) else { return Ok(()) };
        // The last one is taken first, so all lists are turned around to keep the order of the file.
        let mut pending: Vec<_> = scene.nodes().map(|node| (node, None)).collect();
        pending.reverse();
        while let Some((node, parent)) = pending.pop() {
            let (position, rotation, scale) = node.transform().decomposed();
            let mut local = Transform { position: position.into(), rotation: Quat::from_array(rotation), scale: scale.into() };
            if parent.is_none() {
                local.position = turn * local.position;
                local.rotation = turn * local.rotation;
            }
            let bone = self.model.bones.len();
            // Following such a node would never end.
            if self.bone_of[node.index()].replace(bone).is_some() {
                return Err(Error::Model("a node of the model hangs on more than one other node"));
            }
            self.model.bones.push(Bone { name: node.name().unwrap_or_default().into(), parent, local, rest: Mat4::IDENTITY });
            let first = pending.len();
            pending.extend(node.children().map(|child| (child, Some(bone))));
            pending[first..].reverse();
        }
        self.model.update_rest();
        Ok(())
    }

    fn humanoid(&mut self) {
        let mut map = |bone: Option<HumanBone>, node: &Value| {
            if let (Some(bone), Some(node)) = (bone, node.as_u64()) {
                self.model.human[bone] = self.bone_of.get(node as usize).copied().flatten();
            }
        };
        match self.vrm {
            Vrm::V1(vrm) => {
                for (name, bone) in entries(&vrm["humanoid"]["humanBones"]) {
                    map(HumanBone::from_name(name), &bone["node"]);
                }
            }
            Vrm::V0(vrm) => {
                for bone in list(&vrm["humanoid"]["humanBones"]) {
                    let name = bone["bone"].as_str().unwrap_or_default();
                    // The thumb joints were renamed in VRM 1.0.
                    let name = match name.split_once("Thumb") {
                        Some((side, "Proximal")) => format!("{side}ThumbMetacarpal"),
                        Some((side, "Intermediate")) => format!("{side}ThumbProximal"),
                        _ => name.to_owned(),
                    };
                    map(HumanBone::from_name(&name), &bone["node"]);
                }
            }
            Vrm::None => {
                let bones: Vec<_> = self.model.bones.iter().map(|bone| (bone.name.as_str(), bone.parent)).collect();
                self.model.human = recognise(&bones);
            }
        }
    }

    fn materials(&mut self) -> Result<()> {
        for material in self.document.materials() {
            let color = material.pbr_metallic_roughness();
            let toon = material.extension_value("VRMC_materials_mtoon").is_some()
                || matches!(self.vrm, Vrm::V0(vrm) if vrm["materialProperties"][material.index().unwrap_or(0)]["shader"] == "VRM/MToon");
            let strength = material.emissive_strength().unwrap_or(1.0);
            let texture = color.base_color_texture().map(|info| info.texture());
            let emissive_texture = material.emissive_texture().map(|info| info.texture());
            let normal_texture = material.normal_texture().map(|info| info.texture());
            let [r, g, b, a] = color.base_color_factor();
            let is_metal = color.metallic_factor() > 0.9 && color.roughness_factor() < 0.3 && texture.is_none();
            let imported = Material {
                name: material.name().unwrap_or_default().into(),
                color: [srgb(r), srgb(g), srgb(b), a],
                emissive: material.emissive_factor().map(|channel| srgb(channel * strength)),
                texture: self.texture(texture)?,
                emissive_texture: self.texture(emissive_texture)?,
                normal_texture: self.texture(normal_texture)?,
                alpha: match material.alpha_mode() {
                    gltf::material::AlphaMode::Opaque => Alpha::Opaque,
                    gltf::material::AlphaMode::Mask => Alpha::Mask { cutoff: material.alpha_cutoff().unwrap_or(0.5) },
                    gltf::material::AlphaMode::Blend => Alpha::Blend,
                },
                double_sided: material.double_sided(),
                shading: match (toon, material.unlit()) {
                    (true, _) => Shading::Toon,
                    (false, true) => Shading::Unlit,
                    (false, false) if is_metal => Shading::Metal,
                    (false, false) => Shading::Lit,
                },
            };
            self.model.materials.push(imported);
        }
        Ok(())
    }

    fn texture(&mut self, texture: Option<gltf::Texture>) -> Result<Option<usize>> {
        let Some(source) = texture.map(|texture| texture.source()) else { return Ok(None) };
        if let Some(&image) = self.image_of.get(&source.index()) {
            return Ok(Some(image));
        }
        let Source::View { view, .. } = source.source() else {
            return Err(Error::Model("textures must be embedded in the model file"));
        };
        let bytes = limits::slice(self.blob, &view).ok_or(Error::Model("a texture is cut off"))?;
        // Its size was checked before.
        self.model.images.push(decode(limits::picture(bytes)?, self.max_texture)?);
        self.image_of.insert(source.index(), self.model.images.len() - 1);
        Ok(Some(self.model.images.len() - 1))
    }

    fn meshes(&mut self) -> Result<()> {
        self.shape_names = self.document.meshes().map(|mesh| target_names(&mesh)).collect();
        for node in self.document.nodes() {
            let (Some(mesh), Some(bone)) = (node.mesh(), self.bone_of[node.index()]) else { continue };
            let joints = self.skin_joints(node.skin(), bone);
            // The reader counts back from the last item of a list, so it must not see an empty one.
            let is_empty = |list: Option<Accessor>| list.is_some_and(|list| list.count() == 0);
            let has_triangles = |primitive: &Primitive| {
                let lists = [primitive.get(&Semantic::Positions), primitive.indices()];
                primitive.mode() == Mode::Triangles && !lists.into_iter().any(is_empty)
            };
            for primitive in mesh.primitives().filter(has_triangles) {
                self.primitive(node.name().unwrap_or_default(), &mesh, &primitive, &joints)?;
            }
        }
        if self.model.vertices.is_empty() {
            return Err(Error::Model("the model has no triangles"));
        }
        Ok(())
    }

    /// Bone index and the matrix from the mesh's space to the rest pose, for each joint of a skin.
    fn skin_joints(&self, skin: Option<gltf::Skin>, bone: usize) -> Vec<(u16, Mat4)> {
        let Some(skin) = skin else {
            return vec![(bone as u16, self.model.bones[bone].rest)];
        };
        let reader = skin.reader(|_| Some(self.blob));
        let mut inverse = reader.read_inverse_bind_matrices();
        skin.joints()
            .map(|joint| {
                let inverse = inverse.as_mut().and_then(Iterator::next).map_or(Mat4::IDENTITY, |m| Mat4::from_cols_array_2d(&m));
                let bone = self.bone_of[joint.index()].unwrap_or(0);
                (bone as u16, self.model.bones[bone].rest * inverse)
            })
            .collect()
    }

    fn primitive(&mut self, name: &str, mesh: &gltf::Mesh, primitive: &gltf::Primitive, joints: &[(u16, Mat4)]) -> Result<()> {
        let reader = primitive.reader(|_| Some(self.blob));
        let positions: Vec<Vec3> =
            reader.read_positions().ok_or(Error::Model("a mesh has no positions"))?.map(Vec3::from).collect();
        let count = positions.len();
        let mut indices: Vec<u32> = match reader.read_indices() {
            Some(indices) => indices.into_u32().collect(),
            None => (0..count as u32).collect(),
        };
        indices.truncate(indices.len() / 3 * 3);
        if indices.iter().any(|&i| i as usize >= count) {
            return Err(Error::Model("a mesh refers to vertices it does not have"));
        }
        let normals = match reader.read_normals() {
            Some(normals) => normals.map(Vec3::from).collect(),
            None => smooth_normals(&positions, &indices),
        };
        let uvs: Vec<Vec2> =
            reader.read_tex_coords(0).map_or(vec![Vec2::ZERO; count], |uv| uv.into_f32().map(Vec2::from).collect());
        let bones: Vec<[u16; 4]> = reader.read_joints(0).map_or(vec![[0; 4]; count], |joints| joints.into_u16().collect());
        let weights: Vec<[f32; 4]> = reader.read_weights(0).map_or(vec![[1.0, 0.0, 0.0, 0.0]; count], |w| w.into_f32().collect());

        // Exporters often give all materials of a mesh one long list of vertices. Each part takes only those it uses.
        let mut place_of = vec![None; count];
        let mut used = Vec::new();
        for index in &mut indices {
            let old = *index as usize;
            *index = *place_of[old].get_or_insert_with(|| {
                used.push(old);
                used.len() as u32 - 1
            });
        }
        limits::VERTICES.check(self.model.vertices.len() + used.len())?;

        let base = self.model.vertices.len() as u32;
        let mut places = Vec::with_capacity(used.len());
        for &i in &used {
            let total: f32 = weights[i].iter().sum();
            let weights = if total > 0.0 { weights[i].map(|w| w / total) } else { [1.0, 0.0, 0.0, 0.0] };
            let joint = bones[i].map(|j| joints.get(j as usize).copied().unwrap_or(joints[0]));
            let place = (0..4).fold(Mat4::ZERO, |sum, k| sum + joint[k].1 * weights[k]);
            self.model.vertices.push(SkinVertex {
                position: place.transform_point3(positions[i]),
                normal: place.transform_vector3(normals.get(i).copied().unwrap_or(Vec3::Y)).normalize_or_zero(),
                uv: uvs.get(i).copied().unwrap_or_default(),
                joints: joint.map(|(bone, _)| bone),
                weights,
            });
            places.push(place);
        }
        self.vertices_of.push((mesh.index(), base..base + used.len() as u32));

        for (target, (lists, (moved, turned, _))) in primitive.morph_targets().zip(reader.read_morph_targets()).enumerate() {
            let Some(shape_name) = self.shape_names[mesh.index()].get(target).cloned() else { continue };
            let lists = [lists.positions(), lists.normals()].map(|list| list.map(|list| list.index()));
            let moves = match self.targets.get(&lists) {
                Some(moves) => moves.clone(),
                None => {
                    let moves = read_target(moved.into_iter().flatten(), turned.into_iter().flatten());
                    self.moved.take(moves.len())?;
                    self.targets.entry(lists).or_insert(moves).clone()
                }
            };
            let deltas = moves.iter().filter_map(|delta| {
                let vertex = (*place_of.get(delta.vertex as usize)?)?;
                let place = &places[vertex as usize];
                Some(Delta {
                    vertex: base + vertex,
                    position: place.transform_vector3(delta.position),
                    normal: place.transform_vector3(delta.normal),
                })
            });
            let deltas: Vec<Delta> = deltas.collect();
            self.moved.take(deltas.len())?;
            match self.model.shapes.iter_mut().find(|shape| shape.name == shape_name) {
                Some(shape) => shape.deltas.extend(deltas),
                None => self.model.shapes.push(Shape { name: shape_name, deltas }),
            }
        }

        // A mirrored node turns its triangles inside out.
        if places.first().is_some_and(|place| place.determinant() < 0.0) {
            indices.as_chunks_mut::<3>().0.iter_mut().for_each(|triangle| triangle.swap(1, 2));
        }
        let start = self.model.indices.len() as u32;
        self.model.indices.extend(indices.iter().map(|i| i + base));
        let end = self.model.indices.len() as u32;
        let material = primitive.material().index().unwrap_or_else(|| self.plain_material());
        self.model.parts.push(Part::new(name, material, start..end));
        Ok(())
    }

    fn plain_material(&mut self) -> usize {
        self.model.materials.push(Material {
            name: String::new(),
            color: [1.0; 4],
            emissive: [0.0; 3],
            texture: None,
            emissive_texture: None,
            normal_texture: None,
            alpha: Alpha::Opaque,
            double_sided: false,
            shading: Shading::Lit,
        });
        self.model.materials.len() - 1
    }

    /// VRM expressions become shapes; they win over morph targets of the same name.
    fn expressions(&mut self) -> Result<()> {
        let mesh_of = |node: &Value| self.document.nodes().nth(node.as_u64()? as usize)?.mesh().map(|mesh| mesh.index());
        /// Mesh, morph target index and weight.
        type Bind<'a> = (Option<usize>, &'a Value, f32);
        let mut expressions: Vec<(String, Vec<Bind>)> = Vec::new();
        match self.vrm {
            Vrm::V1(vrm) => {
                for group in ["preset", "custom"] {
                    for (name, expression) in entries(&vrm["expressions"][group]) {
                        let binds = list(&expression["morphTargetBinds"]).iter();
                        expressions.push((
                            name.clone(),
                            binds.map(|b| (mesh_of(&b["node"]), &b["index"], number(&b["weight"], 1.0))).collect(),
                        ));
                    }
                }
            }
            Vrm::V0(vrm) => {
                for group in list(&vrm["blendShapeMaster"]["blendShapeGroups"]) {
                    let preset = group["presetName"].as_str().unwrap_or("unknown");
                    let name = match preset {
                        "a" => "aa",
                        "i" => "ih",
                        "u" => "ou",
                        "e" => "ee",
                        "o" => "oh",
                        "joy" => "happy",
                        "sorrow" => "sad",
                        "fun" => "relaxed",
                        "blink_l" => "blinkLeft",
                        "blink_r" => "blinkRight",
                        "unknown" => group["name"].as_str().unwrap_or_default(),
                        same => same,
                    };
                    let binds = list(&group["binds"]).iter();
                    let binds = binds.map(|b| {
                        (b["mesh"].as_u64().map(|mesh| mesh as usize), &b["index"], number(&b["weight"], 100.0) / 100.0)
                    });
                    expressions.push((name.to_owned(), binds.collect()));
                }
            }
            Vrm::None => {}
        }

        let mut shapes = Vec::new();
        let (targets, names, vertices_of) = (&self.model.shapes, &self.shape_names, &self.vertices_of);
        for (name, binds) in expressions {
            let mut deltas: Vec<Delta> = Vec::new();
            for (mesh, index, weight) in binds {
                let target = mesh.and_then(|mesh| names.get(mesh)?.get(index.as_u64()? as usize));
                let shape = target.and_then(|target| targets.iter().find(|shape| shape.name == *target));
                let Some(shape) = shape else { continue };
                self.moved.take(shape.deltas.len())?;
                // Shapes of the same name are one shape across meshes, but a bind means only its own mesh.
                let own: Vec<&Range<u32>> =
                    vertices_of.iter().filter(|(of, _)| Some(*of) == mesh).map(|(_, range)| range).collect();
                let bound = shape.deltas.iter().filter(|delta| own.iter().any(|range| range.contains(&delta.vertex)));
                deltas.extend(bound.map(|delta| Delta {
                    vertex: delta.vertex,
                    position: delta.position * weight,
                    normal: delta.normal * weight,
                }));
            }
            if !deltas.is_empty() {
                shapes.push(Shape { name, deltas });
            }
        }
        self.model.shapes.retain(|shape| shapes.iter().all(|expression| expression.name != shape.name));
        self.model.shapes.extend(shapes);
        Ok(())
    }

    fn springs(&mut self) -> Result<()> {
        let bone = |node: &Value| self.bone_of.get(node.as_u64()? as usize).copied().flatten();
        let mut springs = Vec::new();
        let mut work = limits::SPRINGS.quota();
        let mut add = |spring: Spring| work.take(limits::spring_work(&spring)).map(|()| springs.push(spring));
        if let Some(extension) = self.document.extension_value("VRMC_springBone") {
            let colliders: Vec<Option<Collider>> = list(&extension["colliders"])
                .iter()
                .map(|collider| {
                    let shape = &collider["shape"];
                    let round = if shape["capsule"].is_object() { &shape["capsule"] } else { &shape["sphere"] };
                    let from = vec3(&round["offset"]);
                    let to = if round["tail"].is_array() { vec3(&round["tail"]) } else { from };
                    let radius = number(&round["radius"], 0.0);
                    Some(Collider { bone: bone(&collider["node"])?, from, to, radius, surface: BONE_ENDS })
                })
                .collect();
            for spring in list(&extension["springs"]) {
                let nodes: Vec<(usize, &Value)> =
                    list(&spring["joints"]).iter().filter_map(|joint| Some((bone(&joint["node"])?, joint))).collect();
                let joints = nodes.windows(2).map(|pair| {
                    let [(bone, joint), (next, _)] = [pair[0], pair[1]];
                    let gravity = if joint["gravityDir"].is_array() { vec3(&joint["gravityDir"]) } else { Vec3::NEG_Y };
                    let next = self.model.bones[next].rest.w_axis.truncate();
                    let tail = self.model.bones[bone].rest.inverse().transform_point3(next);
                    vrm_joint(
                        &self.model,
                        (bone, tail),
                        [("stiffness", 1.0), ("dragForce", 0.5), ("hitRadius", 0.0)]
                            .map(|(key, usual)| number(&joint[key], usual)),
                        gravity * number(&joint["gravityPower"], 0.0),
                    )
                });
                let groups = list(&spring["colliderGroups"]).iter().filter_map(Value::as_u64);
                let members = groups.flat_map(|group| list(&extension["colliderGroups"][group as usize]["colliders"]));
                add(Spring {
                    joints: joints.collect(),
                    colliders: members.filter_map(|i| *colliders.get(i.as_u64()? as usize)?).collect(),
                    calm: 0.0,
                    // Within its center, a spring does not notice how the center moves.
                    follow: if spring["center"].is_u64() { 1.0 } else { 0.0 },
                })?;
            }
        } else if let Vrm::V0(vrm) = self.vrm {
            let animation = &vrm["secondaryAnimation"];
            for group in list(&animation["boneGroups"]) {
                // One of them is spelled this way in the VRM 0.x format.
                let numbers = [("stiffiness", 1.0), ("dragForce", 0.4), ("hitRadius", 0.02)];
                let numbers = numbers.map(|(key, usual)| number(&group[key], usual));
                let gravity = Vec3::NEG_Y * number(&group["gravityPower"], 0.0);
                let groups = list(&group["colliderGroups"]).iter().filter_map(Value::as_u64);
                let colliders: Vec<Collider> = groups
                    .map(|i| &animation["colliderGroups"][i as usize])
                    .filter_map(|group| Some((bone(&group["node"])?, list(&group["colliders"]))))
                    .flat_map(|(bone, colliders)| {
                        colliders.iter().map(move |collider| {
                            // Offsets are stored in Unity's left-handed space.
                            let offset = vec3(&collider["offset"]) * Vec3::new(1.0, 1.0, -1.0);
                            let radius = number(&collider["radius"], 0.0);
                            Collider { bone, from: offset, to: offset, radius, surface: BONE_ENDS }
                        })
                    })
                    .collect();
                for root in list(&group["bones"]).iter().filter_map(bone) {
                    let segments = segments(&self.model, root, &SpringSettings::default(), &vec![false; self.model.bones.len()]);
                    let joints =
                        segments.into_iter().map(|part| vrm_joint(&self.model, (part.bone, part.tail), numbers, gravity));
                    add(Spring { joints: joints.collect(), colliders: colliders.clone(), calm: 0.0, follow: 0.0 })?;
                }
            }
        }
        self.model.springs = springs;
        Ok(())
    }
}

const BONE_ENDS: Surface = Surface::Outside { whole_bones: false };

/// A joint with the stiffness, drag and radius of a VRM spring bone.
fn vrm_joint(model: &Model, (bone, tail): (usize, Vec3), [stiffness, drag, radius]: [f32; 3], gravity: Vec3) -> Joint {
    let length = model.bones[bone].rest.transform_vector3(tail).length();
    Joint { radius, ..Joint::from_vrm(bone, tail, length, stiffness, drag, gravity) }
}

/// The vertices that a morph target moves, by their place in the file.
fn read_target(moved: impl Iterator<Item = [f32; 3]>, turned: impl Iterator<Item = [f32; 3]>) -> Rc<[Delta]> {
    let (moved, turned) = (moved.map(Vec3::from), turned.map(Vec3::from).chain(std::iter::repeat(Vec3::ZERO)));
    let deltas = (0..).zip(moved.zip(turned)).map(|(vertex, (position, normal))| Delta { vertex, position, normal });
    deltas.filter(|delta| delta.position.length_squared() > 1e-12).collect()
}

fn target_names(mesh: &gltf::Mesh) -> Vec<String> {
    let parse = |extras: &gltf::json::Extras| serde_json::from_str::<Value>(extras.as_ref()?.get()).ok();
    let first = mesh.primitives().next();
    let names = parse(mesh.extras())
        .filter(|extras| extras["targetNames"].is_array())
        .or_else(|| parse(first.as_ref()?.extras()))
        .unwrap_or_default();
    let count = first.map_or(0, |primitive| primitive.morph_targets().count());
    (0..count).map(|i| names["targetNames"][i].as_str().map_or_else(|| format!("{}.{i}", mesh.index()), str::to_owned)).collect()
}

fn smooth_normals(positions: &[Vec3], indices: &[u32]) -> Vec<Vec3> {
    let mut normals = vec![Vec3::ZERO; positions.len()];
    for triangle in indices.as_chunks::<3>().0 {
        let [a, b, c] = triangle.map(|i| positions[i as usize]);
        let normal = (b - a).cross(c - a);
        triangle.iter().for_each(|&i| normals[i as usize] += normal);
    }
    normals.into_iter().map(|normal| normal.normalize_or(Vec3::Y)).collect()
}

fn srgb(linear: f32) -> f32 {
    if linear <= 0.0031308 { linear * 12.92 } else { 1.055 * linear.min(1.0).powf(1.0 / 2.4) - 0.055 }
}

fn list(value: &Value) -> &[Value] {
    value.as_array().map_or(&[], Vec::as_slice)
}

fn entries(value: &Value) -> impl Iterator<Item = (&String, &Value)> {
    value.as_object().into_iter().flatten()
}

fn number(value: &Value, default: f32) -> f32 {
    value.as_f64().map_or(default, |number| number as f32)
}

/// Reads `[x, y, z]` or `{"x": .., "y": .., "z": ..}`.
fn vec3(value: &Value) -> Vec3 {
    if value.is_array() {
        Vec3::new(number(&value[0], 0.0), number(&value[1], 0.0), number(&value[2], 0.0))
    } else {
        Vec3::new(number(&value["x"], 0.0), number(&value["y"], 0.0), number(&value["z"], 0.0))
    }
}
