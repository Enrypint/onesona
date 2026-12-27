//! Opens a small figure in every form that people send around. Its bones are named as in many avatars for VRChat.

use std::fs;
use std::io::{Cursor, Write};
use std::path::Path;

use flate2::{Compression, write::GzEncoder};
use rars::ArchiveVersion;
use sona::{Avatar, HumanBone, Package};
use sona_convert::{Answer, Error, Offer, Opened, is_somebody, open};
use twox_hash::XxHash64;

const DOLL: &[u8] = include_bytes!("doll.fbx");

fn png(alpha: u8) -> Vec<u8> {
    let mut bytes = Cursor::new(Vec::new());
    let picture = image::RgbaImage::from_pixel(8, 8, image::Rgba([200, 100, 50, alpha]));
    picture.write_to(&mut bytes, image::ImageFormat::Png).unwrap();
    bytes.into_inner()
}

fn avatar(path: &Path, which: &[&str]) -> (Opened, Avatar) {
    let which: Vec<String> = which.iter().map(|name| name.to_string()).collect();
    match open(&[path.to_owned()], &which) {
        Ok(Answer::Avatar(opened)) => {
            let avatar = Avatar::load(&opened.package, "", 64).unwrap();
            (opened, avatar)
        }
        Ok(Answer::Choose(names)) => panic!("there are several: {names:?}"),
        Err(error) => panic!("{error}"),
    }
}

fn bone(avatar: &Avatar, human: HumanBone) -> &str {
    &avatar.model.bones[avatar.model.human[human].unwrap_or_else(|| panic!("{human:?} is missing"))].name
}

fn top(avatar: &Avatar) -> f32 {
    avatar.model.vertices.iter().map(|vertex| vertex.position.y).fold(f32::MIN, f32::max)
}

#[test]
fn a_model_finds_its_textures_nearby() {
    let folder = tempfile::tempdir().unwrap();
    fs::create_dir_all(folder.path().join("FBX")).unwrap();
    fs::create_dir_all(folder.path().join("Textures")).unwrap();
    fs::write(folder.path().join("FBX/Doll.fbx"), DOLL).unwrap();
    for (name, alpha) in [("skin_color", 255), ("Cloth_Normal", 255), ("Cloth", 0)] {
        fs::write(folder.path().join(format!("Textures/{name}.png")), png(alpha)).unwrap();
    }
    let (opened, avatar) = avatar(&folder.path().join("FBX/Doll.fbx"), &[]);
    assert!(opened.missing.is_empty());
    assert_eq!((avatar.manifest.id.as_str(), avatar.manifest.name.as_str()), ("local.doll", "Doll"));
    assert_eq!(bone(&avatar, HumanBone::LeftUpperLeg), "Left leg");
    assert_eq!(bone(&avatar, HumanBone::LeftLowerLeg), "Left knee");
    assert_eq!(bone(&avatar, HumanBone::RightHand), "Right wrist");
    assert!(avatar.model.materials.iter().all(|material| material.texture.is_some()));
    assert!(avatar.model.shapes.iter().any(|shape| shape.name == "blink" && !shape.deltas.is_empty()));
    assert_eq!(avatar.manifest.springs.keys().collect::<Vec<_>>(), ["Tail"]);
    // Standing on the ground in metres, looking along +Z with the left hand at +X, and with open eyes.
    assert!((top(&avatar) - 1.87).abs() < 0.01, "{}", top(&avatar));
    let left = avatar.model.human[HumanBone::LeftHand].unwrap();
    assert!((avatar.model.bones[left].rest.w_axis.x - 0.8).abs() < 0.001);
    let foot = avatar.model.vertices.iter().map(|vertex| vertex.position.z).fold(f32::MIN, f32::max);
    assert!(foot > 0.09 && foot < 0.3, "{foot}");
}

/// A Unity package of files with their paths and notes. Each file gets its number in the list as its id.
fn unity_package(files: &[(&str, Vec<u8>, String)]) -> Vec<u8> {
    let mut archive = tar::Builder::new(GzEncoder::new(Vec::new(), Compression::fast()));
    let mut add = |path: String, bytes: &[u8]| {
        let mut header = tar::Header::new_gnu();
        header.set_size(bytes.len() as u64);
        archive.append_data(&mut header, path, bytes).unwrap();
    };
    for (i, (path, bytes, notes)) in files.iter().enumerate() {
        let guid = guid(i);
        add(format!("{guid}/asset"), bytes);
        add(format!("{guid}/asset.meta"), format!("fileFormatVersion: 2\nguid: {guid}\n{notes}").as_bytes());
        add(format!("{guid}/pathname"), format!("Assets/{path}\n00").as_bytes());
    }
    archive.into_inner().unwrap().finish().unwrap()
}

fn guid(file: usize) -> String {
    format!("{:032x}", file + 1)
}

fn id(class: &str, path: &str) -> i64 {
    let end = if class == "GameObject" { String::new() } else { format!("/{class}") };
    XxHash64::oneshot(0, format!("Type:{class}->//RootNode/root{path}{end}0").as_bytes()) as i64
}

fn doll_for_unity() -> Vec<u8> {
    let [fbx, cloth, picture] = [0, 2, 3].map(guid);
    let bones = [("Hips", "Hips"), ("Spine", "Spine"), ("Head", "Head"), ("LeftUpperLeg", "Left leg"), ("Jaw", "Tail")];
    let bones = bones.map(|(human, bone)| format!("    - boneName: {bone}\n      humanName: {human}\n")).concat();
    let notes = format!(
        "ModelImporter:\n  externalObjects:\n  - first:\n      type: UnityEngine:Material\n      name: Cloth\n    \
         second: {{fileID: 2100000, guid: {cloth}, type: 2}}\n  humanDescription:\n    human:\n{bones}"
    );
    let material = |name: &str, more: &str| {
        let text = format!(
            "%YAML 1.1\n%TAG !u! tag:unity3d.com,2011:\n--- !u!21 &2100000\nMaterial:\n  m_Name: {name}\n  m_SavedProperties:\n    \
             m_TexEnvs:\n    - _MainTex:\n        m_Texture: {{fileID: 2800000, guid: {picture}, type: 3}}\n    m_Floats:\n    \
             {more}\n    m_Colors:\n    - _Color: {{r: 1, g: 0.5, b: 0, a: 1}}\n"
        );
        text.into_bytes()
    };
    let instance = 4444883950080617664i64;
    let inside = |source: i64| (source ^ instance) & i64::MAX;
    let change = |class: &str, path: &str, key: &str, value: &str| {
        let target = id(class, path);
        format!(
            "    - target: {{fileID: {target}, guid: {fbx},\n        type: 3}}\n      propertyPath: {key}\n      value: {value}\n      \
             objectReference: {{fileID: 0}}\n"
        )
    };
    let changes = [
        change("GameObject", "/Hat", "m_IsActive", "0"),
        change("SkinnedMeshRenderer", "/Body", "m_BlendShapeWeights.Array.data[0]", "50"),
        change("Transform", "", "m_LocalScale.y", "0.5"),
    ]
    .concat();
    let root = inside(id("GameObject", ""));
    let tail = inside(id("Transform", "/Armature/Hips/Tail"));
    let hips = inside(id("Transform", "/Armature/Hips"));
    let prefab = format!(
        "%YAML 1.1\n%TAG !u! tag:unity3d.com,2011:\n--- !u!1001 &{instance}\nPrefabInstance:\n  m_Modification:\n    \
         m_TransformParent: {{fileID: 0}}\n    m_Modifications:\n{changes}    m_RemovedComponents: []\n  \
         m_SourcePrefab: {{fileID: 100100000, guid: {fbx}, type: 3}}\n--- !u!114 &5\nMonoBehaviour:\n  \
         m_GameObject: {{fileID: {root}}}\n  m_Enabled: 1\n  rootTransform: {{fileID: {tail}}}\n  pull: 0.4\n  spring: 0.5\n  \
         stiffness: 0\n  gravity: 0.2\n  radius: 0.03\n  immobileType: 1\n  immobile: 0.9\n  endpointPosition: {{x: 0.02, y: 0.1, z: 0}}\n  \
         limitType: 1\n  maxAngleX: 30\n  limitRotation: {{x: 20, y: 0, z: 20}}\n  \
         limitRotationXCurve:\n    m_Curve:\n    - time: 0\n      value: 0.5\n    - time: 1\n      value: 1\n  colliders:\n  - {{fileID: 6}}\n--- !u!114 &6\n\
         MonoBehaviour:\n  m_GameObject: {{fileID: {root}}}\n  m_Enabled: 1\n  rootTransform: {{fileID: {hips}}}\n  shapeType: 2\n  \
         radius: 0.5\n  position: {{x: 0.1, y: 0, z: 0}}\n  rotation: {{x: 0, y: 0, z: 0, w: 1}}\n"
    );
    unity_package(&[
        ("Doll/Doll.fbx", DOLL.to_vec(), notes),
        ("Doll/Skin.mat", material("Skin", "- _Cutoff: 0.5"), String::new()),
        ("Doll/Cloth.mat", material("Cloth", "- _DstBlend: 10"), String::new()),
        ("Doll/Fabric.png", png(128), String::new()),
        ("Doll/Prefab/Doll.prefab", prefab.clone().into_bytes(), String::new()),
        ("Other/Prefab/Doll.prefab", (prefab + "  weight: 1\n").into_bytes(), String::new()),
        ("Doll/Readme.txt", b"hello".to_vec(), String::new()),
    ])
}

#[test]
fn a_prefab_looks_as_in_unity() {
    let folder = tempfile::tempdir().unwrap();
    let path = folder.path().join("doll.unitypackage");
    fs::write(&path, doll_for_unity()).unwrap();
    let Ok(Answer::Choose(names)) = open(std::slice::from_ref(&path), &[]) else { panic!("there are two prefabs") };
    assert_eq!(names, ["Doll/Prefab/Doll", "Other/Prefab/Doll"]);

    let (_, avatar) = avatar(&path, &["Doll/Prefab/Doll"]);
    // Half as tall. The head sinks by a tenth with the whole shape, and half of the shape is there from the beginning.
    assert!((top(&avatar) - 1.75 * 0.5).abs() < 0.1, "{}", top(&avatar));
    let hat = &avatar.manifest.toggles["Hat"];
    assert!(!hat.on && hat.look.show == ["Hat"]);
    let spring = &avatar.manifest.springs["Tail"];
    // Half of the strength goes into the bounce. What walking moves, it hardly notices.
    let numbers = [&spring.stiffness, &spring.drag, &spring.gravity].map(|number| number.at(0.0));
    assert_eq!((numbers, spring.calm, spring.follow), ([0.2, 0.5, 0.1], 0.9, 0.0));
    let limit = spring.limit.as_ref().unwrap();
    let turned = limit.rotation.each_ref().map(|angle| angle.at(0.0));
    assert_eq!((limit.shape, limit.angle.at(0.0), turned), (sona::manifest::LimitShape::Cone, 30.0, [9.4, -3.4, -19.7]));
    let end = spring.end.unwrap();
    assert!(end[0] < 0.0 && end[1] > 0.0, "Unity's X axis points the other way: {end:?}");
    assert_eq!(spring.colliders, ["Hips"]);
    let floor = &avatar.manifest.colliders["Hips"];
    assert_eq!((floor.bone.as_str(), floor.shape), ("hips", sona::manifest::ColliderShape::Plane));
    let [tail] = &avatar.model.springs[..] else { panic!("there is one tail") };
    assert_eq!(tail.colliders.len(), 1);
    assert_eq!(bone(&avatar, HumanBone::LeftUpperLeg), "Left leg");
    assert_eq!(avatar.model.human[HumanBone::Jaw], None, "a tail is no jaw");
    let material = |name: &str| avatar.model.materials.iter().find(|material| material.name == name).unwrap();
    assert!(matches!(material("Cloth").alpha, sona::model::Alpha::Blend));
    assert!(matches!(material("Skin").alpha, sona::model::Alpha::Opaque));
    assert!((material("Skin").color[1] - 0.5).abs() < 0.01);
}

/// A clip that changes one thing for good.
fn clip(name: &str, path: &str, class: u32, attribute: &str, value: &str) -> Vec<u8> {
    let (floats, things) = match value.starts_with('{') {
        true => {
            let curve = format!(
                "\n  - curve:\n    - time: 0\n      value: {value}\n    attribute: {attribute}\n    path: {path}\n    classID: {class}"
            );
            (" []".to_owned(), curve)
        }
        false => {
            let keys = format!("      - time: 0\n        value: 7\n      - time: 1\n        value: {value}\n");
            (
                format!("\n  - curve:\n      m_Curve:\n{keys}    attribute: {attribute}\n    path: {path}\n    classID: {class}"),
                " []".to_owned(),
            )
        }
    };
    let text = format!(
        "%YAML 1.1\n--- !u!74 &7400000\nAnimationClip:\n  m_Name: {name}\n  m_FloatCurves:{floats}\n  m_PPtrCurves:{things}\n"
    );
    text.into_bytes()
}

/// An animator with one layer for each list of states. A state has a clip and the condition under which it plays. The first
/// one of a layer takes back what was chosen when the animator comes to it.
fn animator(layers: &[&[(usize, &str, u32, f32)]]) -> Vec<u8> {
    let mut text = "%YAML 1.1\n--- !u!91 &1\nAnimatorController:\n  m_AnimatorParameters:\n  - m_Name: Hat\n    m_Type: 4\n    \
                    m_DefaultBool: 0\n  m_AnimatorLayers:\n"
        .to_owned();
    let mut objects = String::new();
    for (i, states) in layers.iter().enumerate() {
        let machine = 100 * (i + 1);
        text += &format!(
            "  - m_Name: L{i}\n    m_StateMachine: {{fileID: {machine}}}\n    m_BlendingMode: 0\n    m_DefaultWeight: 1\n"
        );
        objects += &format!("--- !u!1107 &{machine}\nAnimatorStateMachine:\n  m_DefaultState: {{fileID: {}}}\n", machine + 1);
        objects += "  m_AnyStateTransitions:\n";
        (0..states.len()).for_each(|k| objects += &format!("  - {{fileID: {}}}\n", machine + 51 + k));
        for (k, (file, parameter, mode, limit)) in states.iter().enumerate() {
            let (state, way, guid) = (machine + 1 + k, machine + 51 + k, guid(*file));
            let behaviours = if k == 0 { format!("\n  - {{fileID: {}}}", machine + 99) } else { " []".into() };
            if k == 0 {
                objects += &format!(
                    "--- !u!114 &{}\nMonoBehaviour:\n  parameters:\n  - type: 0\n    name: {parameter}\n    value: 0\n",
                    machine + 99
                );
            }
            objects += &format!(
                "--- !u!1102 &{state}\nAnimatorState:\n  m_Name: S{k}\n  m_StateMachineBehaviours:{behaviours}\n  m_WriteDefaultValues: 1\n  m_Motion: {{fileID: 7400000, guid: {guid}, type: 2}}\n\
                 --- !u!1101 &{way}\nAnimatorStateTransition:\n  m_Conditions:\n  - m_ConditionMode: {mode}\n    m_ConditionEvent: {parameter}\n    \
                 m_EventTreshold: {limit}\n  m_DstState: {{fileID: {state}}}\n"
            );
        }
    }
    (text + &objects).into_bytes()
}

#[test]
fn buttons_of_the_menu_become_toggles() {
    let (yes, no, is, is_not) = (1, 2, 6, 7);
    let instance = 4444883950080617664i64;
    let root = (id("GameObject", "") ^ instance) & i64::MAX;
    let file = |file: usize, number: i64| format!("{{fileID: {number}, guid: {}, type: 2}}", guid(file));
    let prefab = format!(
        "%YAML 1.1\n--- !u!1001 &{instance}\nPrefabInstance:\n  m_Modification:\n    m_TransformParent: {{fileID: 0}}\n    m_Modifications: []\n  \
         m_SourcePrefab: {}\n--- !u!114 &5\nMonoBehaviour:\n  m_GameObject: {{fileID: {root}}}\n  VisemeBlendShapes: []\n  \
         baseAnimationLayers:\n  - type: 5\n    animatorController: {}\n  expressionsMenu: {}\n  expressionParameters: {}\n",
        file(0, 100100000),
        file(2, 9100000),
        file(3, 11400000),
        file(5, 11400000),
    );
    let button = |name: &str, parameter: &str, value: u32| {
        format!(
            "  - name: {name}\n    type: 102\n    parameter:\n      name: {parameter}\n    value: {value}\n    subMenu: {{fileID: 0}}\n    subParameters: []\n"
        )
    };
    let menu =
        |controls: String| format!("%YAML 1.1\n--- !u!114 &11400000\nMonoBehaviour:\n  controls:\n{controls}").into_bytes();
    let inner = format!(
        "  - name: Colours\n    type: 103\n    parameter:\n      name: \n    value: 1\n    subMenu: {}\n",
        file(4, 11400000)
    );
    let parameters =
        "%YAML 1.1\n--- !u!114 &11400000\nMonoBehaviour:\n  parameters:\n  - name: Hat\n    valueType: 2\n    defaultValue: 1\n";
    let material = |name: &str| {
        format!("%YAML 1.1\n--- !u!21 &2100000\nMaterial:\n  m_Name: {name}\n  m_SavedProperties:\n    m_TexEnvs: []\n")
            .into_bytes()
    };
    let layers = animator(&[
        &[(6, "Hat", no, 0.0), (7, "Hat", yes, 0.0)],
        &[(8, "Colour", is_not, 2.0), (9, "Colour", is, 2.0)],
        &[(8, "GestureLeft", is, 0.0), (10, "GestureLeft", is, 4.0), (10, "GestureLeft", is, 5.0)],
    ]);
    let files = [
        ("Doll.fbx", DOLL.to_vec()),
        ("Doll.prefab", prefab.into_bytes()),
        ("Effects.controller", layers),
        (
            "Menu.asset",
            menu(button("<b>Hat</b>", "Hat", 1) + &inner + &button("Dance", "VRCEmote", 1) + &button("Eyes", "EyeTracking", 1)),
        ),
        ("Colours.asset", menu(button("Red", "Colour", 1) + &button("Night", "Colour", 2))),
        ("Parameters.asset", parameters.into()),
        ("Off.anim", clip("Off", "Hat", 1, "m_IsActive", "0")),
        ("On.anim", clip("On", "Hat", 1, "m_IsActive", "1")),
        ("Nothing.anim", clip("Nothing", "Nobody", 1, "m_IsActive", "1")),
        ("Night.anim", clip("Night", "Body", 137, "m_Materials.Array.data[0]", &file(11, 2100000))),
        ("F_sleepy.anim", clip("F_sleepy", "Body", 137, "blendShape.vrc.blink", "80")),
        ("Dark.mat", material("Dark")),
    ];
    let files: Vec<(&str, Vec<u8>, String)> = files.into_iter().map(|(path, bytes)| (path, bytes, String::new())).collect();
    let folder = tempfile::tempdir().unwrap();
    let path = folder.path().join("doll.unitypackage");
    fs::write(&path, unity_package(&files)).unwrap();

    let (_, avatar) = avatar(&path, &[]);
    let toggles = &avatar.manifest.toggles;
    let [hat, night, sleepy] = &toggles.values().collect::<Vec<_>>()[..] else { panic!("{:?}", toggles.keys()) };
    assert_eq!(toggles.keys().collect::<Vec<_>>(), ["Hat", "Night", "Sleepy"]);
    assert!(hat.on && hat.look.show == ["Hat"] && hat.look.group.is_empty());
    assert!(!night.on && night.look.materials["Skin"] == "Dark");
    assert_eq!((sleepy.on, sleepy.look.shapes["vrc.blink"], sleepy.look.shapes.len()), (false, 0.8, 1));
    // Who sleeps looks sleepy, and nothing says how the dead look.
    let reactions: Vec<_> = avatar.manifest.reactions.iter().map(|(name, reaction)| (name.as_str(), reaction.on)).collect();
    assert_eq!(reactions, [("Sleepy", sona::Trigger::Sleeping), ("Eyes closed", sona::Trigger::Dead)]);
}

fn zip(name: &str, bytes: &[u8]) -> Vec<u8> {
    let mut writer = zip::ZipWriter::new(Cursor::new(Vec::new()));
    writer.start_file(name, zip::write::SimpleFileOptions::default()).unwrap();
    writer.write_all(bytes).unwrap();
    writer.finish().unwrap().into_inner()
}

fn seven_zip(name: &str, bytes: &[u8]) -> Vec<u8> {
    let mut writer = sevenz_rust2::ArchiveWriter::new(Cursor::new(Vec::new())).unwrap();
    writer.push_archive_entry(sevenz_rust2::ArchiveEntry::new_file("Read me.txt"), Some(&b"Hello"[..])).unwrap();
    writer.push_archive_entry(sevenz_rust2::ArchiveEntry::new_file(name), Some(bytes)).unwrap();
    writer.finish().unwrap().into_inner()
}

fn rar(version: ArchiveVersion, name: &str, bytes: &[u8]) -> Vec<u8> {
    let mut archive = rars::Builder::new(version).solid(true);
    for (name, bytes) in [("Read me.txt", &b"Hello"[..]), (name, bytes)] {
        archive.add_bytes(name.as_bytes().to_vec(), bytes.to_vec(), None, None).unwrap();
    }
    archive.to_bytes().unwrap()
}

#[test]
fn archives_open_without_unpacking() {
    let folder = tempfile::tempdir().unwrap();
    let package = unity_package(&[("Doll/Doll.fbx", DOLL.to_vec(), String::new())]);
    for (name, bytes) in [
        ("shop.zip", zip("inner.zip", &zip("models/Doll.fbx", DOLL))),
        ("shop.7z", seven_zip("inner.7z", &seven_zip("models/Doll.fbx", DOLL))),
        ("shop.rar", rar(ArchiveVersion::Rar50, "inner.zip", &zip("models/Doll.fbx", DOLL))),
        ("old.rar", rar(ArchiveVersion::Rar29, "inner.7z", &seven_zip("models/Doll.fbx", DOLL))),
        ("unity.rar", rar(ArchiveVersion::Rar50, "Кукла/doll.unitypackage", &package)),
    ] {
        let path = folder.path().join(name);
        fs::write(&path, bytes).unwrap();
        assert_eq!(avatar(&path, &[]).1.manifest.name, "Doll", "{name}");
    }
    // Nobody packs an avatar five times.
    let deep = (0..4).fold(DOLL.to_vec(), |inner, i| zip(if i == 0 { "Doll.fbx" } else { "inner.zip" }, &inner));
    let path = folder.path().join("deep.7z");
    fs::write(&path, seven_zip("inner.zip", &deep)).unwrap();
    assert!(matches!(open(&[path], &[]), Err(Error::NoModel)));

    // An author's own package goes through as it is.
    let package = avatar(&folder.path().join("shop.zip"), &[]).0.package;
    let path = folder.path().join("done.zip");
    fs::write(&path, zip("done.sona", &package.zip().unwrap())).unwrap();
    assert_eq!(avatar(&path, &[]).0.package.files, package.files);
    let author = folder.path().join("author");
    fs::create_dir(&author).unwrap();
    package.files.iter().for_each(|(name, bytes)| fs::write(author.join(name), bytes).unwrap());
    assert_eq!(avatar(&author, &[]).0.package.files, Package::read_folder(&author).unwrap().files);
}

#[test]
fn packages_are_opened_one_at_a_time() {
    let folder = tempfile::tempdir().unwrap();
    let path = folder.path().join("shop.zip");
    let mut writer = zip::ZipWriter::new(Cursor::new(Vec::new()));
    let package = |name: &str| unity_package(&[(&format!("Doll/{name}.fbx"), DOLL.to_vec(), String::new())]);
    let meta = b"fileFormatVersion: 2\nguid: 0123456789abcdef0123456789abcdef\n".to_vec();
    for (name, bytes) in [
        // As the cloud of Google names them.
        ("shop/Doll 1.0.unitypackage.gz", package("Doll")),
        ("shop/Doll 1.2.unitypackage", package("Other")),
        ("shop/Source.vrm", b"none".to_vec()),
        ("shop/Doll.fbx", DOLL.to_vec()),
        // A whole project, with a package of somebody else in it.
        ("shop/My 2.0 project/Assets/Mine.fbx", DOLL.to_vec()),
        ("shop/My 2.0 project/Assets/Mine.fbx.meta", meta.clone()),
        ("shop/My 2.0 project/Assets/Tool.unitypackage", package("Tool")),
        ("shop/My 2.0 project/Packages/tool/Assets/Tool.png.meta", meta),
        ("shop/My 2.0 project/Library/Cache/Old.fbx", DOLL.to_vec()),
    ] {
        writer.start_file(name, zip::write::SimpleFileOptions::default()).unwrap();
        writer.write_all(&bytes).unwrap();
    }
    fs::write(&path, writer.finish().unwrap().into_inner()).unwrap();
    let Ok(Answer::Choose(names)) = open(std::slice::from_ref(&path), &[]) else { panic!("there are several") };
    assert_eq!(names, ["Doll 1.0", "Doll 1.2", "My 2.0 project", "Source.vrm"]);
    // Every one of them has a single model, and the package says better what it is.
    for name in &names[..3] {
        assert_eq!(avatar(&path, &[name]).1.manifest.name, *name);
    }
    assert!(open(&[path], &["Nobody".into()]).is_err());
}

#[test]
fn there_is_something_to_see_before_the_choice() {
    let folder = tempfile::tempdir().unwrap();
    let write = |name: &str, bytes: &[u8]| fs::write(folder.path().join(name), bytes).unwrap();
    let package = |more: &str| unity_package(&[("Doll/Doll.fbx", DOLL.to_vec(), String::new()), (more, png(255), String::new())]);
    write("Doll 1.9.unitypackage", &package("Doll/skin_color.png"));
    write("Doll 1.10.unitypackage", &package("Doll/skin_color.png"));
    write("Doll 1.10 adult.unitypackage", &package("Doll/a picture that makes it larger.png"));
    write("Shader.unitypackage", &unity_package(&[("Shader/noise.png", png(255), String::new())]));
    let offer = Offer::new(&[folder.path().to_owned()]).unwrap();
    let bundles = offer.bundles();
    let told: Vec<_> = bundles.iter().map(|bundle| (&*bundle.name, bundle.is_old, bundle.is_likely)).collect();
    assert_eq!(told, [("Doll 1.10", false, true), ("Doll 1.10 adult", false, false), ("Doll 1.9", true, false)]);

    let bundle = &bundles[0].path;
    let models = offer.models(bundle).unwrap();
    assert_eq!(models.iter().map(|model| &*model.short).collect::<Vec<_>>(), ["Doll"]);
    let picture = image::load_from_memory(&offer.picture(bundle, &models[0].path, 60, 80).unwrap()).unwrap().into_rgba8();
    let filled = picture.pixels().filter(|pixel| pixel.0[3] > 200).count();
    assert!(picture.dimensions() == (60, 80) && (400..4000).contains(&filled), "{filled}");
    // The avatar gets a face for the list.
    let package = offer.take(bundle, &models[0].path).unwrap().package;
    assert!(package.files.contains_key("icon.png") && package.manifest("").unwrap().name == "Doll 1.10");
}

#[test]
fn a_prefab_can_put_on_another_mesh() {
    let instance = 4444883950080617664i64;
    let fbx = guid(0);
    let body = id("SkinnedMeshRenderer", "/Body");
    let hat = XxHash64::oneshot(0, b"Type:Mesh->Hat0") as i64;
    let prefab = format!(
        "%YAML 1.1\n--- !u!1001 &{instance}\nPrefabInstance:\n  m_Modification:\n    m_TransformParent: {{fileID: 0}}\n    \
         m_Modifications:\n    - target: {{fileID: {body}, guid: {fbx}, type: 3}}\n      propertyPath: m_Mesh\n      value: \n      \
         objectReference: {{fileID: {hat}, guid: {fbx}, type: 3}}\n  m_SourcePrefab: {{fileID: 100100000, guid: {fbx}, type: 3}}\n"
    );
    let folder = tempfile::tempdir().unwrap();
    let path = folder.path().join("doll.unitypackage");
    let files = [("Doll.fbx", DOLL.to_vec(), String::new()), ("Doll.prefab", prefab.into_bytes(), String::new())];
    fs::write(&path, unity_package(&files)).unwrap();
    let (_, avatar) = avatar(&path, &[]);
    let triangles = |name: &str| -> usize {
        let parts = avatar.model.parts.iter().filter(|part| part.name == name);
        parts.flat_map(|part| &part.regions).map(|region| region.len()).sum()
    };
    assert!(triangles("Hat") > 0 && triangles("Body") == triangles("Hat"));
}

#[test]
fn clothes_are_nobody() {
    let folder = tempfile::tempdir().unwrap();
    let path = folder.path().join("Doll.fbx");
    fs::write(&path, DOLL).unwrap();
    let mut model = avatar(&path, &[]).1.model;
    assert!(is_somebody(&model));
    // Gloves and pads are made on a whole skeleton, but only hands and feet hold them.
    let whole = model.clone();
    let hand = model.human[HumanBone::LeftHand].unwrap() as u16;
    model.vertices.iter_mut().for_each(|vertex| vertex.joints = [hand; 4]);
    assert!(!is_somebody(&model));
    // A jacket has no head.
    let chest = model.human[HumanBone::Spine].unwrap() as u16;
    model.vertices.iter_mut().for_each(|vertex| vertex.joints = [chest; 4]);
    assert!(!is_somebody(&model));
    // Somebody with bones that nobody knows is not a thing.
    let mut stranger = whole;
    stranger.human = Default::default();
    assert!(is_somebody(&stranger));
    model.human = Default::default();
    assert!(!is_somebody(&model));
}

#[test]
fn vrcfury_comes_along() {
    let instance = 4444883950080617664i64;
    let inside = |class: &str, path: &str| (id(class, path) ^ instance) & i64::MAX;
    let (root, hat, fbx) = (inside("GameObject", ""), inside("GameObject", "/Hat"), guid(0));
    let tail = inside("GameObject", "/Armature/Hips/Tail");
    let component = |number: i64, parts: &str| {
        format!(
            "--- !u!114 &{number}\nMonoBehaviour:\n  m_GameObject: {{fileID: {root}}}\n  content:\n    rid: 1\n  references:\n    \
             version: 2\n    RefIds:\n{parts}"
        )
    };
    let part = |number: u32, kind: &str, data: &str| {
        let data: String = data.split("; ").map(|line| format!("        {line}\n")).collect();
        format!("    - rid: {number}\n      type: {{class: {kind}, ns: VF.Model, asm: VRCFury}}\n      data:\n{data}")
    };
    let shows = format!("version: 1; mode: 0; obj: {{fileID: {hat}}}");
    let toggle = "name: Clothes/Hats/Beret; state:;   actions:;   - rid: 2;   - rid: 3; defaultOn: 0; slider: 0; useGlobalParam: 0; \
                  enableExclusiveTag: 1; exclusiveTag: Hats";
    let prefab = format!(
        "%YAML 1.1\n--- !u!1001 &{instance}\nPrefabInstance:\n  m_Modification:\n    m_TransformParent: {{fileID: 0}}\n    \
         m_Modifications: []\n  m_SourcePrefab: {{fileID: 100100000, guid: {fbx}, type: 3}}\n--- !u!114 &5\nMonoBehaviour:\n  \
         m_GameObject: {{fileID: {root}}}\n  VisemeBlendShapes: []\n{}{}{}{}",
        component(
            6,
            &(part(1, "Toggle", toggle)
                + &part(2, "ObjectToggleAction", &shows)
                + &part(3, "BlendShapeAction", "blendShape: vrc.blink; blendShapeValue: 50; allRenderers: 1"))
        ),
        component(7, &(part(1, "Toggle", &toggle.replace("Beret", "Cap")) + &part(2, "ObjectToggleAction", &shows))),
        component(
            8,
            &(part(1, "ApplyDuringUpload", "action:;   actions:;   - rid: 2")
                + &part(2, "BlendShapeAction", "blendShape: Sink; blendShapeValue: 100; allRenderers: 1"))
        ),
        component(
            9,
            &part(
                1,
                "ArmatureLink",
                &format!("propBone: {{fileID: {tail}}}; linkTo:; - useBone: 1;   bone: 10; recursive: 0; alignPosition: 0")
            )
        ),
    );
    let folder = tempfile::tempdir().unwrap();
    let path = folder.path().join("doll.unitypackage");
    let bones = "    - boneName: Hips\n      humanName: Hips\n    - boneName: Head\n      humanName: Head\n";
    let notes = format!("ModelImporter:\n  humanDescription:\n    human:\n{bones}");
    // Clothes have bones, too, but nobody would take them for the avatar.
    let clothes = prefab.replace("VisemeBlendShapes", "Nothing");
    let files = [
        ("Doll.fbx", DOLL.to_vec(), notes),
        ("Doll.prefab", prefab.into_bytes(), String::new()),
        ("Clothes.prefab", clothes.into_bytes(), String::new()),
    ];
    fs::write(&path, unity_package(&files)).unwrap();

    let (_, avatar) = avatar(&path, &[]);
    assert_eq!(avatar.manifest.name, "Doll");
    let toggles = &avatar.manifest.toggles;
    assert_eq!(toggles.keys().collect::<Vec<_>>(), ["Beret", "Cap"]);
    let beret = &toggles["Beret"];
    assert_eq!((beret.on, &*beret.look.group, beret.look.shapes["vrc.blink"]), (false, "Hats", 0.5));
    // The hat is not there until somebody puts it on.
    assert_eq!(beret.look.show, ["Hat"]);
    // The tail grows out of the head now, and nothing is left of it where it was.
    let bones = &avatar.model.bones;
    let tails: Vec<_> = bones.iter().filter(|bone| bone.name.starts_with("Tail")).collect();
    let above = |parent: Option<usize>| std::iter::successors(parent, |&bone| bones[bone].parent).map(|bone| &*bones[bone].name);
    assert!(!tails.is_empty() && tails.iter().all(|tail| above(tail.parent).any(|name| name == "Head")));
}

#[test]
fn what_is_tied_follows_its_holder() {
    let instance = 4444883950080617664i64;
    let inside = |class: &str, path: &str| (id(class, path) ^ instance) & i64::MAX;
    let place = |path: &str| inside("Transform", path);
    let (root, own) = (inside("GameObject", ""), inside("GameObject", "/Armature/Hips/Tail"));
    let fbx = guid(0);
    let (hips, tail) = (place("/Armature/Hips"), place("/Armature/Hips/Tail"));
    let head = place("/Armature/Hips/Spine/Head");
    let folder = tempfile::tempdir().unwrap();
    let path = folder.path().join("doll.unitypackage");
    let read = |components: &str| {
        let prefab = format!(
            "%YAML 1.1\n--- !u!1001 &{instance}\nPrefabInstance:\n  m_Modification:\n    m_TransformParent: {{fileID: 0}}\n    \
             m_Modifications: []\n  m_SourcePrefab: {{fileID: 100100000, guid: {fbx}, type: 3}}\n{components}"
        );
        let files = [("Doll.fbx", DOLL.to_vec(), String::new()), ("Doll.prefab", prefab.into_bytes(), String::new())];
        fs::write(&path, unity_package(&files)).unwrap();
        avatar(&path, &[]).1
    };
    let holder = |avatar: &Avatar, name: &str| {
        let bones = &avatar.model.bones;
        let bone = bones.iter().find(|bone| bone.name.starts_with(name)).unwrap();
        (bone.parent.map(|parent| bones[parent].name.clone()).unwrap_or_default(), bone.rest.w_axis.truncate())
    };

    let axes = |start: &str| ["X", "Y", "Z"].map(|axis| format!("  {start}{axis}: 1\n")).concat();
    let vrchats = |target: i64, holder: i64| {
        let source = |i: usize, node: i64, weight: f32| {
            format!(
                "    source{i}:\n      SourceTransform: {{fileID: {node}}}\n      Weight: {weight}\n      \
                 ParentPositionOffset: {{x: 0.1, y: 0.2, z: 0}}\n      ParentRotationOffset: {{x: 0, y: 0, z: 0}}\n"
            )
        };
        format!(
            "--- !u!114 &6\nMonoBehaviour:\n  m_GameObject: {{fileID: {root}}}\n  m_Enabled: 1\n  IsActive: 1\n  \
             GlobalWeight: 1\n  TargetTransform: {{fileID: {target}}}\n  FreezeToWorld: 0\n  Sources:\n{}{}{}    totalLength: 3\n    \
             overflowList: []\n{}{}",
            source(0, holder, 1.0),
            source(1, hips, 0.0),
            // Nobody counts what is not there.
            source(2, 0, 1.0),
            axes("AffectsPosition"),
            axes("AffectsRotation"),
        )
    };
    let unitys = format!(
        "--- !u!1 &20\nGameObject:\n  m_Name: Holder\n  m_IsActive: 1\n--- !u!4 &21\nTransform:\n  m_GameObject: {{fileID: 20}}\n  \
         m_LocalPosition: {{x: 0, y: 0, z: 0}}\n  m_LocalScale: {{x: 2, y: 2, z: 2}}\n  m_Father: {{fileID: {head}}}\n\
         --- !u!1773428102 &6\nParentConstraint:\n  m_GameObject: {{fileID: {own}}}\n  m_Enabled: 1\n  m_Weight: 1\n  \
         m_TranslationOffsets:\n  - {{x: 0.1, y: 0.2, z: 0}}\n  m_RotationOffsets:\n  - {{x: 0, y: 0, z: 0}}\n{}{}  m_Active: 1\n  \
         m_Sources:\n  - sourceTransform: {{fileID: 21}}\n    weight: 1\n",
        axes("m_AffectTranslation"),
        axes("m_AffectRotation"),
    );
    let whole = vrchats(tail, head);
    for (tied, name) in [(read(&whole), "Head"), (read(&unitys), "Holder")] {
        let ((above, at), (_, of_head)) = (holder(&tied, "Tail"), holder(&tied, "Head"));
        assert_eq!(above, name);
        // Unity's X axis points the other way, and the size of the holder does not matter.
        let [x, y, z] = (at - of_head).to_array();
        assert!((x + 0.1).abs() < 0.001 && (y - 0.2).abs() < 0.001 && z.abs() < 0.001, "{x} {y} {z}");
    }

    // What is held by half, in some directions, by nothing or by itself stays where it was.
    let before = holder(&read(""), "Tail");
    for (from, to) in [
        ("GlobalWeight: 1", "GlobalWeight: 0.5"),
        ("IsActive: 1", "IsActive: 0"),
        ("FreezeToWorld: 0", "FreezeToWorld: 1"),
        ("AffectsRotationY: 1", "AffectsRotationY: 0"),
        ("Weight: 0\n", "Weight: 1\n"),
        ("totalLength: 3", "totalLength: 0"),
        (&head.to_string(), &tail.to_string()),
        // Neither does a body hang on its own head.
        (&format!("TargetTransform: {{fileID: {tail}}}"), &format!("TargetTransform: {{fileID: {hips}}}")),
    ] {
        assert!(whole.contains(from));
        assert_eq!(holder(&read(&whole.replace(from, to)), "Tail"), before, "{to}");
    }

    // Physics from above go on in it.
    let bone = format!(
        "--- !u!114 &7\nMonoBehaviour:\n  m_GameObject: {{fileID: {root}}}\n  m_Enabled: 1\n  rootTransform: {{fileID: {hips}}}\n  \
         pull: 0.4\n  multiChildType: 0\n"
    );
    let springs = |components: &str| {
        let springs = read(components).manifest.springs;
        springs.values().map(|spring| spring.bone.clone()).collect::<Vec<_>>()
    };
    assert_eq!(springs(&bone), ["hips"]);
    assert_eq!(springs(&(bone + &whole)), ["hips", "Tail"]);
}

#[test]
fn a_model_beside_its_package_is_the_same_one() {
    let folder = tempfile::tempdir().unwrap();
    let write = |name: &str, bytes: &[u8]| fs::write(folder.path().join(name), bytes).unwrap();
    write("Doll.fbx", DOLL);
    write("doll.unitypackage", &unity_package(&[("Doll/Doll.fbx", DOLL.to_vec(), String::new())]));
    assert_eq!(avatar(folder.path(), &[]).1.manifest.name, "Doll");
    write("Doll 2.fbx", &[DOLL, &[0]].concat());
    let Ok(Answer::Choose(names)) = open(&[folder.path().to_owned()], &[]) else { panic!("there are two") };
    assert_eq!(names, ["Doll", "Doll 2"]);
}

#[test]
fn bad_files_are_named() {
    let folder = tempfile::tempdir().unwrap();
    let error = |name: &str, bytes: &[u8]| {
        let path = folder.path().join(name);
        fs::write(&path, bytes).unwrap();
        open(&[path], &[]).err().expect("it is no model")
    };
    assert!(matches!(error("a.txt", b"hello"), Error::NoModel));
    assert!(matches!(error("a.rar", b"Rar!"), Error::Damaged(name, _) if name == "a.rar"));
    assert!(matches!(error("a.7z", b"7z"), Error::Damaged(name, _) if name == "a.7z"));
    assert!(matches!(error("a.fbx", &DOLL[..DOLL.len() / 2]), Error::Damaged(name, _) if name == "a.fbx"));
    assert!(matches!(error("a.unitypackage", b"no archive"), Error::Damaged(..)));
    assert!(matches!(error("a.zip", b"no archive"), Error::Damaged(..)));
}

#[test]
fn locked_archives_say_so() {
    let folder = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/archives");
    let error = |name: &str| open(&[folder.join(name)], &[]).err().expect("nobody knows the password");
    for name in
        ["locked.zip", "locked-aes.zip", "locked.7z", "locked-names.7z", "locked.rar", "locked-old.rar", "locked-names.rar"]
    {
        assert!(matches!(error(name), Error::Locked(told) if told == name), "{name}: {}", error(name));
    }
    assert!(matches!(error("a.part1.rar"), Error::Packed(name) if name == "a.part1.rar"));
}
