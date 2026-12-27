//! Writes a body as a `.glb` file.

use std::collections::{BTreeMap, HashMap};

use glam::{DAffine3, Vec3};
use serde_json::{Value, json};

use crate::scene::{Alpha, Body, Material, Piece, Shape};

/// A texture as it goes into the file.
pub struct Picture {
    pub mime: &'static str,
    pub bytes: Vec<u8>,
}

const FLOAT: u32 = 5126;
const WHOLE: u32 = 5125;
const SHORT: u32 = 5123;

#[derive(Default)]
struct Writer {
    data: Vec<u8>,
    views: Vec<Value>,
    lists: Vec<Value>,
}

impl Writer {
    fn view(&mut self, bytes: &[u8]) -> usize {
        self.data.resize(self.data.len().next_multiple_of(4), 0);
        self.views.push(json!({ "buffer": 0, "byteOffset": self.data.len(), "byteLength": bytes.len() }));
        self.data.extend_from_slice(bytes);
        self.views.len() - 1
    }

    fn list<const N: usize>(&mut self, items: &[[f32; N]]) -> usize {
        let bytes: Vec<u8> = items.iter().flatten().flat_map(|number| number.to_le_bytes()).collect();
        let kind = ["SCALAR", "VEC2", "VEC3", "VEC4", "MAT4"][N.min(5) - 1];
        self.accessor(&bytes, FLOAT, kind, items.len())
    }

    fn accessor(&mut self, bytes: &[u8], component: u32, kind: &str, count: usize) -> usize {
        let view = self.view(bytes);
        self.lists.push(json!({ "bufferView": view, "componentType": component, "type": kind, "count": count }));
        self.lists.len() - 1
    }

    fn points(&mut self, points: &[Vec3]) -> usize {
        let list = self.list(&points.iter().map(Vec3::to_array).collect::<Vec<_>>());
        self.limits(list, points);
        list
    }

    fn limits(&mut self, list: usize, points: &[Vec3]) {
        let least = points.iter().fold(Vec3::MAX, |least, point| least.min(*point));
        let most = points.iter().fold(Vec3::MIN, |most, point| most.max(*point));
        self.lists[list]["min"] = json!(least.to_array());
        self.lists[list]["max"] = json!(most.to_array());
    }

    /// Only the points that a shape moves, because most shapes move few of them.
    fn moves(&mut self, moves: &[(u32, Vec3)], count: usize) -> usize {
        let places: Vec<u8> = moves.iter().flat_map(|(place, _)| place.to_le_bytes()).collect();
        let values: Vec<u8> = moves.iter().flat_map(|(_, moved)| moved.to_array()).flat_map(f32::to_le_bytes).collect();
        let (places, values) = (self.view(&places), self.view(&values));
        self.lists.push(json!({
            "componentType": FLOAT, "type": "VEC3", "count": count,
            "sparse": { "count": moves.len(), "indices": { "bufferView": places, "componentType": WHOLE }, "values": { "bufferView": values } },
        }));
        let points: Vec<Vec3> =
            moves.iter().map(|(_, moved)| *moved).chain((moves.len() < count).then_some(Vec3::ZERO)).collect();
        self.limits(self.lists.len() - 1, &points);
        self.lists.len() - 1
    }

    fn shape(&mut self, shape: &Shape, count: usize) -> Value {
        let moved: Vec<(u32, Vec3)> = shape.moves.iter().map(|(place, moved, _)| (*place, *moved)).collect();
        let turned: Vec<(u32, Vec3)> = shape.moves.iter().map(|(place, _, turned)| (*place, *turned)).collect();
        let mut target = json!({ "POSITION": self.moves(&moved, count) });
        if turned.iter().any(|(_, turned)| *turned != Vec3::ZERO) {
            target["NORMAL"] = json!(self.moves(&turned, count));
        }
        target
    }
}

/// `swaps` are materials that can take the place of others. `faces` are further names for blend shapes, as in [`crate::rig::faces`].
pub fn write(
    body: &Body,
    materials: &[Material],
    swaps: &[(usize, usize)],
    pictures: &BTreeMap<String, Picture>,
    faces: &[(&str, Vec<String>)],
) -> Vec<u8> {
    let mut writer = Writer::default();
    let bones = body.bones.len();
    let mut nodes: Vec<Value> = body
        .bones
        .iter()
        .enumerate()
        .map(|(i, bone)| {
            let above = bone.parent.map_or(DAffine3::IDENTITY, |parent| {
                DAffine3::from_rotation_translation(body.bones[parent].rotation, body.bones[parent].position)
            });
            let place = above.inverse() * DAffine3::from_rotation_translation(bone.rotation, bone.position);
            let (_, rotation, position) = place.to_scale_rotation_translation();
            let children: Vec<usize> = (0..bones).filter(|&child| body.bones[child].parent == Some(i)).collect();
            let mut node = json!({
                "name": bone.name,
                "translation": position.as_vec3().to_array(),
                "rotation": rotation.normalize().as_quat().to_array(),
            });
            if !children.is_empty() {
                node["children"] = json!(children);
            }
            node
        })
        .collect();
    let inverse: Vec<[f32; 16]> = body
        .bones
        .iter()
        .map(|bone| {
            glam::DMat4::from(DAffine3::from_rotation_translation(bone.rotation, bone.position).inverse())
                .as_mat4()
                .to_cols_array()
        })
        .collect();
    let inverse = writer.list(&inverse);

    // Only the materials that something wears, from the beginning or after a switch.
    let mut place_of: HashMap<usize, usize> = HashMap::new();
    let mut worn = Vec::new();
    let parts = body.pieces.iter().flat_map(|piece| &piece.parts).map(|(material, _)| *material);
    for material in parts.chain(swaps.iter().map(|(_, to)| *to)) {
        place_of.entry(material).or_insert_with(|| {
            worn.push(&materials[material]);
            worn.len() - 1
        });
    }
    let picture_of: HashMap<&str, usize> = pictures.keys().enumerate().map(|(i, path)| (path.as_str(), i)).collect();
    let images: Vec<Value> =
        pictures.values().map(|picture| json!({ "bufferView": writer.view(&picture.bytes), "mimeType": picture.mime })).collect();
    let textures: Vec<Value> = (0..images.len()).map(|i| json!({ "source": i })).collect();

    let mut meshes = Vec::new();
    for piece in body.pieces.iter().filter(|piece| !piece.parts.is_empty()) {
        nodes.push(json!({ "name": piece.name, "mesh": meshes.len(), "skin": 0 }));
        meshes.push(mesh(&mut writer, piece, &place_of, faces));
    }
    let roots: Vec<usize> = (0..nodes.len()).filter(|&i| body.bones.get(i).is_none_or(|bone| bone.parent.is_none())).collect();
    let mut file = json!({
        "asset": { "version": "2.0", "generator": "Onesona" },
        "scene": 0,
        "scenes": [{ "nodes": roots }],
        "nodes": nodes,
        "meshes": meshes,
        "skins": [{ "joints": (0..bones).collect::<Vec<_>>(), "inverseBindMatrices": inverse }],
        "materials": worn.iter().map(|material| describe(material, &picture_of)).collect::<Vec<_>>(),
        "accessors": writer.lists,
        "bufferViews": writer.views,
        "buffers": [{ "byteLength": writer.data.len() }],
        "extensionsUsed": ["VRMC_materials_mtoon"],
    });
    if !images.is_empty() {
        file["images"] = json!(images);
        file["textures"] = json!(textures);
    }
    pack(serde_json::to_vec(&file).expect("JSON serialises"), writer.data)
}

fn mesh(writer: &mut Writer, piece: &Piece, place_of: &HashMap<usize, usize>, faces: &[(&str, Vec<String>)]) -> Value {
    let count = piece.positions.len();
    let joints: Vec<u8> = piece.joints.iter().flatten().flat_map(|joint| joint.to_le_bytes()).collect();
    let attributes = json!({
        "POSITION": writer.points(&piece.positions),
        "NORMAL": writer.list(&piece.normals.iter().map(Vec3::to_array).collect::<Vec<_>>()),
        "TEXCOORD_0": writer.list(&piece.uvs.iter().map(|uv| uv.to_array()).collect::<Vec<_>>()),
        "JOINTS_0": writer.accessor(&joints, SHORT, "VEC4", count),
        "WEIGHTS_0": writer.list(&piece.weights),
    });
    let mut names: Vec<&str> = piece.shapes.iter().map(|shape| shape.name.as_str()).collect();
    let mut targets: Vec<Value> = piece.shapes.iter().map(|shape| writer.shape(shape, count)).collect();
    for (name, from) in faces {
        let same: Vec<&Shape> = piece.shapes.iter().filter(|shape| from.contains(&shape.name)).collect();
        match same[..] {
            [] => continue,
            // The same lists under another name take no space.
            [only] => targets
                .push(targets[piece.shapes.iter().position(|shape| std::ptr::eq(shape, only)).expect("it is there")].clone()),
            _ => {
                let mut all: BTreeMap<u32, (Vec3, Vec3)> = BTreeMap::new();
                for (place, moved, turned) in same.iter().flat_map(|shape| &shape.moves) {
                    let sum = all.entry(*place).or_default();
                    *sum = (sum.0 + *moved, sum.1 + *turned);
                }
                let moves = all.into_iter().map(|(place, (moved, turned))| (place, moved, turned)).collect();
                targets.push(writer.shape(&Shape { name: String::new(), moves }, count));
            }
        }
        names.push(name);
    }
    let primitives: Vec<Value> = piece
        .parts
        .iter()
        .map(|(material, triangles)| {
            let indices: Vec<u8> = triangles.iter().flat_map(|index| index.to_le_bytes()).collect();
            let indices = writer.accessor(&indices, WHOLE, "SCALAR", triangles.len());
            let mut primitive = json!({ "attributes": attributes, "indices": indices, "material": place_of[material] });
            if !targets.is_empty() {
                primitive["targets"] = json!(targets);
            }
            primitive
        })
        .collect();
    let mut mesh = json!({ "name": piece.name, "primitives": primitives });
    if !names.is_empty() {
        mesh["extras"] = json!({ "targetNames": names });
    }
    mesh
}

fn describe(material: &Material, picture_of: &HashMap<&str, usize>) -> Value {
    let picture = |path: &Option<String>| picture_of.get(path.as_deref()?).map(|index| json!({ "index": index }));
    let mut surface = json!({ "baseColorFactor": material.color, "metallicFactor": 0.0, "roughnessFactor": 1.0 });
    if let Some(texture) = picture(&material.texture) {
        surface["baseColorTexture"] = texture;
    }
    let mut written = json!({ "name": material.name, "pbrMetallicRoughness": surface, "doubleSided": material.is_double_sided });
    if material.glow != [0.0; 3] {
        written["emissiveFactor"] = json!(material.glow);
        if let Some(texture) = picture(&material.glow_textures.first().cloned()) {
            written["emissiveTexture"] = texture;
        }
    }
    if let Some(texture) = picture(&material.normal_texture) {
        written["normalTexture"] = texture;
    }
    match material.alpha {
        Some(Alpha::Mask(cutoff)) => {
            written["alphaMode"] = json!("MASK");
            written["alphaCutoff"] = json!(cutoff);
        }
        Some(Alpha::Blend) => written["alphaMode"] = json!("BLEND"),
        _ => {}
    }
    if material.is_toon {
        written["extensions"] = json!({ "VRMC_materials_mtoon": { "specVersion": "1.0" } });
    }
    written
}

fn pack(mut json: Vec<u8>, mut data: Vec<u8>) -> Vec<u8> {
    json.resize(json.len().next_multiple_of(4), b' ');
    data.resize(data.len().next_multiple_of(4), 0);
    let mut file = b"glTF\x02\0\0\0".to_vec();
    file.extend(((28 + json.len() + data.len()) as u32).to_le_bytes());
    for (kind, chunk) in [(b"JSON", json), (b"BIN\0", data)] {
        file.extend((chunk.len() as u32).to_le_bytes());
        file.extend(kind);
        file.extend(chunk);
    }
    file
}
