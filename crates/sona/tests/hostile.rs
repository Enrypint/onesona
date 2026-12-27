//! Avatars that are made or damaged to harm whoever loads them. Loading may fail and may even panic, which the games survive.
//! It must not fill the memory, take long or give a game numbers that are not finite.

use std::io::Write;
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::path::Path;
use std::sync::Arc;
use std::time::{Duration, Instant};

use glam::{Mat4, Vec3};
use serde_json::{Value, json};
use sona::{Avatar, Basis, HUMAN_BONES, Instance, Package, Rig};

/// Loads an avatar the way games do and plays it for a moment.
fn play(package: &Package) -> sona::Result<()> {
    let mut instance =
        Instance::new(Arc::new(Avatar::load(package, "", 64)?), Arc::new(Rig::new(Basis::ENGINE, &[None; HUMAN_BONES])));
    for _ in 0..3 {
        instance.update(None, Mat4::IDENTITY, 0.1);
        assert!(instance.vertices().iter().all(|vertex| vertex.position.iter().all(|number| number.is_finite())));
    }
    Ok(())
}

/// A model file from its JSON and its data.
fn glb(model: &Value, data: &[u8]) -> Vec<u8> {
    let mut text = model.to_string().into_bytes();
    text.resize(text.len().next_multiple_of(4), b' ');
    let mut data = data.to_vec();
    data.resize(data.len().next_multiple_of(4), 0);
    let mut file = b"glTF\x02\0\0\0".to_vec();
    file.extend((28 + text.len() as u32 + data.len() as u32).to_le_bytes());
    for (kind, chunk) in [(b"JSON", &text), (b"BIN\0", &data)] {
        file.extend((chunk.len() as u32).to_le_bytes());
        file.extend(kind);
        file.extend(chunk);
    }
    file
}

fn package(manifest: &Value, model: Vec<u8>) -> Package {
    let files = [("sona.json".into(), manifest.to_string().into_bytes()), ("model.glb".into(), model)];
    Package { files: files.into() }
}

/// One triangle and one tiny texture, with `change` applied to the model's JSON.
fn triangle(change: impl FnOnce(&mut Value)) -> Vec<u8> {
    let mut data: Vec<u8> = [0.0f32, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 1.0, 0.0].iter().flat_map(|n| n.to_le_bytes()).collect();
    let mut picture = std::io::Cursor::new(Vec::new());
    image::RgbaImage::new(2, 2).write_to(&mut picture, image::ImageFormat::Png).unwrap();
    data.write_all(picture.get_ref()).unwrap();
    let mut model = json!({
        "asset": { "version": "2.0" },
        "scenes": [{ "nodes": [0] }],
        "nodes": [{ "mesh": 0 }],
        "meshes": [{ "primitives": [{ "attributes": { "POSITION": 0 }, "material": 0 }] }],
        "materials": [{ "pbrMetallicRoughness": { "baseColorTexture": { "index": 0 } } }],
        "textures": [{ "source": 0 }],
        "images": [{ "bufferView": 1, "mimeType": "image/png" }],
        "accessors": [{ "bufferView": 0, "componentType": 5126, "count": 3, "type": "VEC3" }],
        "bufferViews": [
            { "buffer": 0, "byteLength": 36 },
            { "buffer": 0, "byteOffset": 36, "byteLength": picture.get_ref().len() },
        ],
        "buffers": [{ "byteLength": data.len() }],
    });
    change(&mut model);
    glb(&model, &data)
}

/// Like [`triangle`], with textures that say they have 4096 x 4096 pixels. Nothing uses them, so nobody reads the pixels.
fn large_textures(count: usize, change: impl FnOnce(&mut Value)) -> Vec<u8> {
    let mut model = triangle(|model| {
        model["images"] = list(count, |_| json!({ "bufferView": 1, "mimeType": "image/png" }));
        change(model);
    });
    let header = model.windows(4).position(|bytes| bytes == b"IHDR").unwrap() + 4;
    model[header..header + 8].copy_from_slice(&[0, 0, 16, 0, 0, 0, 16, 0]);
    model[header + 13..header + 17].copy_from_slice(&0xF2A3_2417u32.to_be_bytes());
    model
}

fn list(count: usize, item: impl Fn(usize) -> Value) -> Value {
    (0..count).map(item).collect()
}

#[test]
fn small_files_cannot_claim_much() {
    let plain = json!({ "id": "a", "name": "a", "model": "model.glb" });
    play(&package(&plain, triangle(|_| {}))).unwrap();

    let sparse = |count: u64| {
        json!({ "componentType": 5126, "count": count, "type": "VEC3", "sparse": { "count": 1,
            "indices": { "bufferView": 0, "componentType": 5125 }, "values": { "bufferView": 0 } } })
    };
    let many = 50_000;
    let bombs: Vec<(&str, Vec<u8>)> = vec![
        ("zeros that nobody stored", triangle(|model| model["accessors"][0] = sparse(4_000_000_000))),
        ("as many as numbers can say", triangle(|model| model["accessors"][0] = sparse(u64::MAX))),
        ("an empty list", triangle(|model| model["accessors"][0]["count"] = 0.into())),
        (
            "a mesh on many nodes",
            triangle(|model| {
                model["accessors"][0] = sparse(900_000);
                model["nodes"] = list(9000, |i| {
                    if i == 0 { json!({ "mesh": 0, "children": (1..9000).collect::<Vec<_>>() }) } else { json!({ "mesh": 0 }) }
                });
            }),
        ),
        (
            "many nodes",
            triangle(|model| {
                model["nodes"] = list(many, |i| if i + 1 < many { json!({ "mesh": 0, "children": [i + 1] }) } else { json!({}) });
            }),
        ),
        (
            "many blend shapes",
            triangle(|model| {
                model["accessors"] = list(many, |_| sparse(900_000));
                model["meshes"][0]["primitives"][0]["targets"] = list(many, |i| json!({ "POSITION": i }));
            }),
        ),
        (
            "a texture many times",
            triangle(|model| model["images"] = list(many, |_| json!({ "bufferView": 1, "mimeType": "image/png" }))),
        ),
        ("textures too large for the memory", large_textures(900, |model| model["materials"] = json!([]))),
        ("many objects", triangle(|model| model["cameras"] = list(600_000, |_| json!({})))),
        ("a view past the end of numbers", triangle(|model| model["bufferViews"][1]["byteOffset"] = u64::MAX.into())),
        ("a size of infinity", triangle(|model| model["nodes"][0]["scale"] = json!([1e38, 1e38, 1e38]))),
    ];
    for (name, model) in bombs {
        let start = Instant::now();
        assert!(play(&package(&plain, model)).is_err(), "{name} was accepted");
        assert!(start.elapsed() < Duration::from_secs(5), "{name} took {:?}", start.elapsed());
    }

    let props: Value =
        (0..many).map(|i| (i.to_string(), json!({ "model": "model.glb", "bone": "" }))).collect::<serde_json::Map<_, _>>().into();
    let crowded = json!({ "id": "a", "name": "a", "model": "model.glb", "props": props });
    assert!(play(&package(&crowded, triangle(|_| {}))).is_err());
}

/// Builds without optimisation need many times as long.
const PATIENCE: Duration = Duration::from_secs(if cfg!(debug_assertions) { 60 } else { 5 });

#[test]
fn physics_cannot_claim_much() {
    // One bone after the other, as many as a model may have.
    let bones = 9_000;
    let model = triangle(|model| {
        model["nodes"] = list(bones, |i| {
            let children: Vec<usize> = if i + 1 < bones { vec![i + 1] } else { vec![] };
            json!({ "name": format!("b{i}"), "mesh": 0, "children": children, "translation": [0, 0.01, 0] })
        });
        model["nodes"].as_array_mut().unwrap()[1..].iter_mut().for_each(|node| _ = node.as_object_mut().unwrap().remove("mesh"));
    });
    let names = |count: usize| (0..count).map(|i| format!("b{}", i % bones)).collect::<Vec<_>>();
    let entries = |count: usize, item: &dyn Fn(usize) -> Value| -> Value {
        (0..count).map(|i| (i.to_string(), item(i))).collect::<serde_json::Map<_, _>>().into()
    };
    let avatar = |physics: Value| {
        let mut manifest = json!({ "id": "a", "name": "a", "model": "model.glb" });
        manifest.as_object_mut().unwrap().extend(physics.as_object().unwrap().clone());
        package(&manifest, model.clone())
    };
    let ball = json!({ "bone": "b0", "radius": 0.01 });
    for (name, is_fine, physics) in [
        ("a long tail", true, json!({ "springs": { "a": { "bone": "b1", "colliders": ["c"] } }, "colliders": { "c": ball } })),
        ("one tail many times", false, json!({ "springs": entries(30_000, &|_| json!({ "bone": "b1" })) })),
        ("a tail on every bone", true, json!({ "springs": entries(bones - 1, &|i| json!({ "bone": format!("b{}", i + 1) })) })),
        ("a long list to leave out", true, json!({ "springs": { "a": { "bone": "b1", "skip": names(90_000) } } })),
        (
            "one collider many times",
            false,
            json!({ "springs": { "a": { "bone": "b1", "colliders": vec!["c"; 100_000] } }, "colliders": { "c": ball } }),
        ),
        ("a size of infinity", false, json!({ "springs": { "a": { "bone": "b1", "end": [1e39, 0, 0] } } })),
        (
            "numbers that turn around",
            true,
            json!({ "springs": { "a": { "bone": "b1", "stiffness": [1e38, -1e38], "drag": -5, "gravity": 1e38 } } }),
        ),
        (
            "a limit that spins",
            true,
            json!({ "springs": { "a": { "bone": "b1", "limit": { "angle": [1e38, -5], "rotation": [[1e38, -1e38], 1e9, 0] } } } }),
        ),
    ] {
        let start = Instant::now();
        assert_eq!(play(&avatar(physics)).is_ok(), is_fine, "{name}");
        assert!(start.elapsed() < PATIENCE, "{name} took {:?}", start.elapsed());
        eprintln!("{name}: {:?}", start.elapsed());
    }
}

#[test]
fn the_limits_have_names_and_numbers() {
    let plain = json!({ "id": "a", "name": "a", "model": "model.glb" });
    let refusal = |model| play(&package(&plain, model)).unwrap_err().to_string();
    assert_eq!(
        refusal(large_textures(129, |model| model["materials"] = json!([]))),
        "the avatar has too many large textures, the limit is 128 of 2048 x 2048 pixels, and smaller ones count less"
    );
    assert_eq!(
        refusal(triangle(|model| model["nodes"] = list(10_001, |_| json!({})))),
        "the avatar has too many bones, the limit is 10,000"
    );
    let mut long = package(&plain, triangle(|_| {}));
    long.files.insert("sona.json".into(), vec![b' '; 2 << 20]);
    assert!(play(&long).unwrap_err().to_string().contains("at most 1 MB"));
}

/// As people export them from Unity: all materials of a mesh share one list of vertices.
#[test]
fn a_heavy_but_honest_avatar_loads() {
    const VERTICES: usize = 60_000;
    const MATERIALS: usize = 60;
    const SHAPES: usize = 300;
    const TRIANGLES: usize = 100_020;
    let vertex = |i: usize| Vec3::new((i % 300) as f32, (i / 300) as f32, (i % 7) as f32) * 0.01;
    let normal = |i: usize| Vec3::new(1.0, (i % 11) as f32, (i % 5) as f32).normalize();
    // Every material has its own triangles and shares the vertices at its edges with the next one.
    let index = |corner: usize| (corner / 3 + [0, 1, 300][corner % 3]) * 7 % VERTICES;
    let numbers =
        |of: &dyn Fn(usize) -> Vec3| (0..VERTICES).flat_map(|i| of(i).to_array()).flat_map(f32::to_le_bytes).collect::<Vec<u8>>();
    let moved: Vec<u8> = (0..200u32).flat_map(|i| (i * 7).to_le_bytes()).collect();
    let mut picture = std::io::Cursor::new(Vec::new());
    image::RgbaImage::new(16, 16).write_to(&mut picture, image::ImageFormat::Png).unwrap();

    let mut data = Vec::new();
    let mut views = Vec::new();
    let indices: Vec<u8> = (0..TRIANGLES * 3).flat_map(|corner| (index(corner) as u32).to_le_bytes()).collect();
    for content in [&numbers(&vertex), &numbers(&normal), &indices, &moved, picture.get_ref()] {
        views.push(json!({ "buffer": 0, "byteOffset": data.len(), "byteLength": content.len() }));
        data.extend(content);
        data.resize(data.len().next_multiple_of(4), 0);
    }
    let each = TRIANGLES * 3 / MATERIALS;
    let mut accessors: Vec<Value> =
        (0..2).map(|view| json!({ "bufferView": view, "componentType": 5126, "count": VERTICES, "type": "VEC3" })).collect();
    accessors.extend(
        (0..MATERIALS).map(
            |i| json!({ "bufferView": 2, "byteOffset": i * each * 4, "componentType": 5125, "count": each, "type": "SCALAR" }),
        ),
    );
    accessors.extend((0..SHAPES).map(|_| {
        json!({ "componentType": 5126, "count": VERTICES, "type": "VEC3", "sparse": { "count": 200,
        "indices": { "bufferView": 3, "componentType": 5125 }, "values": { "bufferView": 1 } } })
    }));
    let targets = list(SHAPES, |i| json!({ "POSITION": 2 + MATERIALS + i }));
    let texture = |i: usize| json!({ "index": i });
    let model = json!({
        "asset": { "version": "2.0" },
        "scenes": [{ "nodes": [0] }],
        "nodes": list(300, |i| match i { 0 => json!({ "mesh": 0, "children": [1] }), 299 => json!({}), _ => json!({ "children": [i + 1] }) }),
        "meshes": [{
            "primitives": list(MATERIALS, |i| json!({
                "attributes": { "POSITION": 0, "NORMAL": 1 }, "indices": 2 + i, "material": i, "targets": targets,
            })),
        }],
        "materials": list(MATERIALS, |i| json!({
            "pbrMetallicRoughness": { "baseColorTexture": texture(i) }, "normalTexture": texture(MATERIALS + i),
        })),
        "textures": list(2 * MATERIALS, |i| json!({ "source": i })),
        "images": list(2 * MATERIALS, |_| json!({ "bufferView": 4, "mimeType": "image/png" })),
        "accessors": accessors,
        "bufferViews": views,
        "buffers": [{ "byteLength": data.len() }],
    });
    let package = package(&json!({ "id": "a", "name": "a", "model": "model.glb" }), glb(&model, &data));
    play(&package).unwrap();

    let model = Avatar::load(&package, "", 64).unwrap().model;
    assert_eq!((model.parts.len(), model.images.len(), model.shapes.len()), (MATERIALS, 2 * MATERIALS, SHAPES));
    assert!(model.vertices.len() < 2 * VERTICES, "{} vertices", model.vertices.len());
    // A vertex that two materials share has to look the same in both, or a seam appears.
    let mut place = std::collections::HashMap::new();
    for (corner, &i) in model.parts.iter().flat_map(|part| &model.indices[part.range()]).enumerate() {
        let (got, source) = (&model.vertices[i as usize], index(corner));
        assert!(got.position.distance(vertex(source)) < 1e-5 && got.normal.distance(normal(source)) < 1e-5, "corner {corner}");
        place.insert(i, source);
    }
    for shape in &model.shapes {
        let moved: std::collections::HashSet<u32> = shape.deltas.iter().map(|delta| delta.vertex).collect();
        assert_eq!(moved.len(), shape.deltas.len());
        let should = place.values().filter(|source| **source % 7 == 0 && **source / 7 < 200).count();
        assert_eq!(moved.len(), should, "a shape moves a shared vertex in every material that uses it");
    }
}

/// Damages the sample avatar in ways that are the same in every run.
#[test]
fn damaged_files_do_no_harm() {
    let pip = Package::read_folder(&Path::new(env!("CARGO_MANIFEST_DIR")).join("../../avatars/pip")).unwrap();
    let mut random = 0x9E37_79B9_7F4A_7C15u64;
    let mut next = |below: usize| {
        random ^= random << 13;
        random ^= random >> 7;
        random ^= random << 17;
        (random % below as u64) as usize
    };
    let model = pip.file("pip.vrm").unwrap();
    let text = 20 + u32::from_le_bytes(model[12..16].try_into().unwrap()) as usize;
    // Unpacking the textures would take most of the time.
    let mut description: Value = serde_json::from_slice(&model[20..text]).unwrap();
    for material in description["materials"].as_array_mut().unwrap() {
        *material = json!({ "name": material["name"] });
    }
    (description["textures"], description["images"]) = (json!([]), json!([]));
    let model = glb(&description, &model[text + 8..]);
    // The JSON says where everything is, so most of the damage goes there.
    let text = 20 + u32::from_le_bytes(model[12..16].try_into().unwrap()) as usize;
    let digits: Vec<usize> = (20..text).filter(|&i| model[i].is_ascii_digit()).collect();
    let start = Instant::now();
    let (mut survivors, mut panics, mut slowest) = (0, 0, Duration::ZERO);
    for round in 0..100 {
        let mut damaged = model.clone();
        for _ in 0..1 + next(4) {
            match round % 4 {
                0 => damaged[text + next(model.len() - text)] = next(256) as u8,
                1 => damaged[20 + next(text - 20)] = next(256) as u8,
                _ => damaged[digits[next(digits.len())]] = b'0' + next(10) as u8,
            }
        }
        let mut package = pip.clone();
        package.files.insert("pip.vrm".into(), damaged);
        let one = Instant::now();
        match catch_unwind(AssertUnwindSafe(|| play(&package))) {
            Ok(Ok(())) => survivors += 1,
            Ok(Err(_)) => {}
            Err(_) => panics += 1,
        }
        slowest = slowest.max(one.elapsed());
    }
    println!("{survivors} survivors, {panics} panics, slowest {slowest:?}, all {:?}", start.elapsed());
    assert!(survivors > 20, "only {survivors} got past the first checks");
}
