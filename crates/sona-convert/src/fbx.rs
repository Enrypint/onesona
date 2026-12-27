//! Reads FBX files.

use std::collections::HashMap;
use std::rc::Rc;

use glam::{DAffine3, DMat3, DQuat, DVec3, Vec2, Vec3};
use ufbx::{
    CoordinateAxes, GeometryTransformHandling, InheritModeHandling, LoadOpts, MaterialMap, SpaceConversion, Texture, load_memory,
};

use crate::scene::{Corner, Geometry, Material, Mesh, Node, Place, Scene, Shape};
use crate::{Error, Files, Result};

pub fn read(path: &str, files: &mut Files) -> Result<Scene> {
    let bytes = files.read(path)?;
    let options = LoadOpts {
        target_axes: CoordinateAxes::right_handed_y_up(),
        target_unit_meters: 1.0,
        space_conversion: SpaceConversion::ModifyGeometry,
        geometry_transform_handling: GeometryTransformHandling::Preserve,
        inherit_mode_handling: InheritModeHandling::Compensate,
        generate_missing_normals: true,
        clean_skin_weights: true,
        ignore_animation: true,
        ..LoadOpts::default()
    };
    let file = load_memory(&bytes, options).map_err(|error| Error::Damaged(path.to_owned(), error.description.to_string()))?;

    let mut scene = Scene::default();
    // The root of the file is not a part of the model.
    let number = |node: &ufbx::Node| node.element.typed_id as usize;
    let node_of = |node: &ufbx::Node| number(node) - 1;
    for node in file.nodes.iter().skip(1) {
        let place = &node.local_transform;
        let ufbx::Quat { x, y, z, w } = place.rotation;
        scene.nodes.push(Node {
            name: node.element.name.to_string(),
            parent: node.parent.as_ref().filter(|parent| !parent.is_root).map(|parent| node_of(parent)),
            place: Place { position: vec3(place.translation), rotation: DQuat::from_xyzw(x, y, z, w), scale: vec3(place.scale) },
            bind: None,
            is_hidden: !node.visible,
            ..Node::default()
        });
    }
    let mut pictures = Pictures { files, folder: path.rsplit_once('/').map_or("", |(folder, _)| folder).to_owned() };
    scene.materials = file.materials.iter().map(|material| read_material(material, &mut pictures)).collect();

    let mut known: HashMap<u32, (Rc<Geometry>, Vec<usize>)> = HashMap::new();
    for node in file.nodes.iter().skip(1) {
        let Some(mesh) = node.mesh.as_ref() else { continue };
        let (shape, slots) = &*known.entry(mesh.element.element_id).or_insert_with(|| {
            let (shape, slots) = geometry(mesh);
            (Rc::new(shape), slots)
        });
        if shape.corners.is_empty() {
            continue;
        }
        let clusters = mesh.skin_deformers.first().map_or(&[][..], |skin| skin.clusters.as_ref());
        let mut joints = Vec::new();
        for cluster in clusters {
            let bone = cluster.bone_node.as_ref();
            if let Some(bone) = bone.filter(|bone| !bone.is_root) {
                let bind = affine(&cluster.bind_to_world);
                let is_sound = bind.is_finite() && bind.matrix3.determinant().abs() > 1e-18;
                scene.nodes[node_of(bone)].bind.get_or_insert_with(|| if is_sound { bind } else { affine(&bone.node_to_world) });
            }
            joints.push((bone.map_or(node_of(node), |bone| number(bone).saturating_sub(1)), affine(&cluster.geometry_to_bone)));
        }
        let own = if node.materials.is_empty() { &mesh.materials } else { &node.materials };
        let materials = slots.iter().map(|slot| match own.get(*slot) {
            Some(material) => material.element.typed_id as usize,
            None => {
                scene.materials.push(Material { name: node.element.name.to_string(), color: [1.0; 4], ..Material::default() });
                scene.materials.len() - 1
            }
        });
        let materials = materials.collect();
        scene.meshes.push(Mesh {
            name: node.element.name.to_string(),
            node: node_of(node),
            shape: shape.clone(),
            offset: affine(&node.geometry_to_node),
            joints,
            materials,
            // A file keeps the face that its author looked at last. Unity ignores that, too.
            weights: Vec::new(),
            undone: Vec::new(),
            is_hidden: false,
        });
    }
    Ok(scene)
}

fn vec3(v: ufbx::Vec3) -> DVec3 {
    DVec3::new(v.x, v.y, v.z)
}

fn affine(m: &ufbx::Matrix) -> DAffine3 {
    let axes =
        DMat3::from_cols(DVec3::new(m.m00, m.m10, m.m20), DVec3::new(m.m01, m.m11, m.m21), DVec3::new(m.m02, m.m12, m.m22));
    DAffine3::from_mat3_translation(axes, DVec3::new(m.m03, m.m13, m.m23))
}

/// The shape of a mesh, with the places of the materials that its parts have in the file.
fn geometry(mesh: &ufbx::Mesh) -> (Geometry, Vec<usize>) {
    let mut shape =
        Geometry { points: mesh.vertices.iter().map(|&point| vec3(point).as_vec3()).collect(), ..Geometry::default() };
    let mut known: HashMap<(u32, [i32; 3], [u32; 2]), u32> = HashMap::new();
    let mut triangles = Vec::new();
    for (i, &face) in mesh.faces.iter().enumerate() {
        if mesh.face_hole.get(i).copied().unwrap_or(false) {
            continue;
        }
        ufbx::triangulate_face_vec(&mut triangles, mesh, face);
        let part = mesh.face_material.get(i).copied().unwrap_or(0) as usize;
        if shape.parts.len() <= part {
            shape.parts.resize_with(part + 1, Vec::new);
        }
        for &corner in &triangles {
            let corner = corner as usize;
            let point = mesh.vertex_indices[corner];
            let normal = if mesh.vertex_normal.exists { vec3(mesh.vertex_normal[corner]).as_vec3() } else { Vec3::Y };
            let uv = if mesh.vertex_uv.exists { mesh.vertex_uv[corner] } else { ufbx::Vec2 { x: 0.0, y: 0.0 } };
            let uv = Vec2::new(uv.x as f32, 1.0 - uv.y as f32);
            let key = (point, (normal * 1024.0).round().as_ivec3().to_array(), uv.to_array().map(f32::to_bits));
            let index = *known.entry(key).or_insert_with(|| {
                shape.corners.push(Corner { point, normal, uv });
                shape.corners.len() as u32 - 1
            });
            shape.parts[part].push(index);
        }
    }
    // Unity counts materials as the faces use them, and prefabs name them by these numbers.
    let slots: Vec<usize> = mesh.material_part_usage_order.iter().map(|&part| part as usize).collect();
    let slots: Vec<usize> = slots.into_iter().filter(|&slot| slot < shape.parts.len()).collect();
    shape.parts = slots.iter().map(|&slot| std::mem::take(&mut shape.parts[slot])).collect();
    if let Some(skin) = mesh.skin_deformers.first() {
        let weights: &[ufbx::SkinWeight] = &skin.weights;
        let of = |vertex: &ufbx::SkinVertex| &weights[vertex.weight_begin as usize..][..vertex.num_weights as usize];
        shape.skin = skin.vertices.iter().map(|vertex| heaviest(of(vertex))).collect();
    }
    for channel in mesh.blend_deformers.iter().flat_map(|deformer| deformer.channels.iter()) {
        // Shapes in between are steps on the way to the last one.
        let last = channel.keyframes.iter().max_by(|a, b| a.target_weight.total_cmp(&b.target_weight));
        let moves = last.map_or(Vec::new(), |last| {
            let shape = &last.shape;
            let turned = |i: usize| shape.normal_offsets.get(i).map_or(Vec3::ZERO, |&turned| vec3(turned).as_vec3());
            let moved = shape.offset_vertices.iter().zip(shape.position_offsets.iter()).enumerate();
            moved.map(|(i, (&point, &moved))| (point, vec3(moved).as_vec3(), turned(i))).collect()
        });
        // Some programs write `Mesh.Shape`.
        let name = channel.element.name.to_string();
        let name = name.strip_prefix(&format!("{}.", mesh.element.name)).unwrap_or(&name).to_owned();
        shape.shapes.push(Shape { name, moves });
    }
    let count = shape.points.len() as u32;
    shape.shapes.iter_mut().for_each(|shape| shape.moves.retain(|(point, ..)| *point < count));
    (shape, slots)
}

/// The four bones that hold a point most.
fn heaviest(weights: &[ufbx::SkinWeight]) -> [(u16, f32); 4] {
    let mut sorted: Vec<(u16, f32)> = weights.iter().map(|weight| (weight.cluster_index as u16, weight.weight as f32)).collect();
    sorted.sort_by(|a, b| b.1.total_cmp(&a.1));
    sorted.resize(4, (0, 0.0));
    let total: f32 = sorted.iter().map(|(_, weight)| weight).sum();
    std::array::from_fn(|i| (sorted[i].0, if total > 0.0 { sorted[i].1 / total } else { 0.0 }))
}

struct Pictures<'a> {
    files: &'a mut Files,
    folder: String,
}

impl Pictures<'_> {
    /// The path of a texture, which is inside of the model or lies somewhere around it. None if it is nowhere.
    fn find(&mut self, map: &MaterialMap) -> Option<String> {
        let texture: &Texture = map.texture.as_ref()?;
        let texture = texture.file_textures.first().map_or(texture, |first| first);
        let written = [&texture.relative_filename, &texture.filename, &texture.absolute_filename, &texture.element.name];
        let name = written.into_iter().find(|name| !name.is_empty())?.replace('\\', "/");
        let name = name.rsplit('/').next().unwrap_or(&name).to_owned();
        let content = if texture.content.is_empty() {
            texture.video.as_ref().map_or(&[][..], |video| video.content.as_ref())
        } else {
            texture.content.as_ref()
        };
        if content.is_empty() {
            return Some(self.files.picture(&name, &self.folder).unwrap_or(name));
        }
        let path = format!("{}/inside {}/{name}", self.folder, texture.element.element_id);
        self.files.keep(&path, content.to_vec());
        Some(path)
    }
}

fn read_material(material: &ufbx::Material, pictures: &mut Pictures) -> Material {
    let (fbx, pbr) = (&material.fbx, &material.pbr);
    let mut texture = |maps: [&MaterialMap; 2]| maps.into_iter().find_map(|map| pictures.find(map));
    let map = texture([&fbx.diffuse_color, &pbr.base_color]);
    let glow_textures: Vec<String> = texture([&fbx.emission_color, &pbr.emission_color]).into_iter().collect();
    let normal_texture = texture([&fbx.normal_map, &pbr.normal_map]);
    let color = if map.is_some() {
        [1.0; 3]
    } else {
        color(if fbx.diffuse_color.has_value { &fbx.diffuse_color } else { &pbr.base_color })
    };
    let strength = if fbx.emission_factor.has_value { fbx.emission_factor.value_vec4.x as f32 } else { 1.0 };
    let glow = color_or_none(&fbx.emission_color).map(|channel| (channel * strength).clamp(0.0, 1.0));
    Material {
        name: material.element.name.to_string(),
        color: [color[0], color[1], color[2], 1.0],
        glow,
        texture: map,
        glow_textures,
        normal_texture,
        alpha: None,
        is_double_sided: false,
        is_toon: false,
        tone: None,
    }
}

fn color(map: &MaterialMap) -> [f32; 3] {
    if map.has_value { color_or_none(map) } else { [1.0; 3] }
}

fn color_or_none(map: &MaterialMap) -> [f32; 3] {
    let value = map.value_vec4;
    [value.x, value.y, value.z].map(|channel| if map.has_value { (channel as f32).clamp(0.0, 1.0) } else { 0.0 })
}
