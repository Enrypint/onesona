//! Converts the sample avatar up to the point where the game's compiler takes over, and reads the files back.
#![cfg(windows)]

use std::collections::{HashMap, HashSet};
use std::io::Read;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::{Duration, SystemTime};

use glam::{EulerRot, Mat4, Quat, Vec3};
use gmcl_sona_win64::job::{Job, Options, Plan, file, tidy, write_assets, write_sources};
use gmcl_sona_win64::share::pack;
use gmcl_sona_win64::{addon, skeleton};
use lzma_rust2::LzmaReader;
use serde_json::Value;
use sona::{Avatar, HumanBone, Package};
use sona_native::library::Loaded;

const PIP: &str = "dev.sona.pip";

fn sample() -> Loaded {
    let package = Package::read_folder(Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../avatars/pip").as_ref()).unwrap();
    let bytes = package.zip().unwrap();
    let avatar = Arc::new(Avatar::load(&package, "garrysmod", 512).unwrap());
    Loaded { number: 1, avatar, hash: blake3::hash(&bytes).to_hex().to_string(), package: bytes.into() }
}

struct Converted {
    folder: tempfile::TempDir,
    files: HashMap<String, Vec<u8>>,
    id: String,
}

fn convert(options: Options) -> Converted {
    let loaded = sample();
    let folder = tempfile::tempdir().unwrap();
    let plan = Plan { game: folder.path().into(), options, max_texture: 512 };
    let id = plan.build_id(PIP, &loaded.hash);
    let (body, kinds) = write_sources(&loaded, &plan.options, &id, folder.path()).unwrap();
    let files = write_assets(&loaded, &plan, &id, &body, &kinds, 0).into_iter().collect();
    Converted { folder, files, id }
}

/// A mesh, a pose or a set of shapes, as the compiler reads it.
struct Smd {
    names: Vec<String>,
    parents: Vec<Option<usize>>,
    /// World matrices of the bones in every frame.
    frames: Vec<Vec<Mat4>>,
    triangles: Vec<(String, [Corner; 3])>,
    /// Vertices with their place and normal, by time.
    shapes: Vec<HashMap<usize, (Vec3, Vec3)>>,
}

#[derive(Clone, Debug)]
struct Corner {
    place: Vec3,
    weights: Vec<(usize, f32)>,
}

impl Smd {
    fn read(path: PathBuf) -> Self {
        let text = std::fs::read_to_string(&path).unwrap_or_else(|error| panic!("{}: {error}", path.display()));
        assert!(text.is_ascii());
        let mut smd = Self { names: vec![], parents: vec![], frames: vec![], triangles: vec![], shapes: vec![] };
        let mut lines = text.lines();
        assert_eq!(lines.next(), Some("version 1"));
        while let Some(section) = lines.next() {
            let mut content = lines.by_ref().take_while(|line| *line != "end");
            while let Some(line) = content.next() {
                let numbers = |line: &str| -> Vec<f32> {
                    let numbers: Vec<f32> = line.split_whitespace().map(|word| word.parse().unwrap()).collect();
                    assert!(numbers.iter().all(|number| number.is_finite()));
                    numbers
                };
                match (section, line.strip_prefix("time ")) {
                    ("nodes", _) => {
                        let (_, rest) = line.split_once('"').unwrap();
                        let (name, parent) = rest.split_once('"').unwrap();
                        smd.names.push(name.to_owned());
                        smd.parents.push(usize::try_from(parent.trim().parse::<i32>().unwrap()).ok());
                    }
                    ("skeleton", Some(time)) => {
                        assert_eq!(time.parse(), Ok(smd.frames.len()));
                        smd.frames.push(Vec::new());
                    }
                    ("skeleton", None) => {
                        let v = numbers(line);
                        let turn = Quat::from_euler(EulerRot::ZYX, v[6], v[5], v[4]);
                        let local = Mat4::from_rotation_translation(turn, Vec3::new(v[1], v[2], v[3]));
                        let frame = smd.frames.last_mut().unwrap();
                        assert_eq!(v[0] as usize, frame.len());
                        frame.push(smd.parents[frame.len()].map_or(local, |parent| frame[parent] * local));
                    }
                    ("triangles", _) => {
                        let corners = [(); 3].map(|()| {
                            let v = numbers(content.next().unwrap());
                            assert_eq!(v.len(), 10 + v[9] as usize * 2);
                            let weights = v[10..].chunks(2).map(|pair| (pair[0] as usize, pair[1])).collect();
                            Corner { place: Vec3::new(v[1], v[2], v[3]), weights }
                        });
                        smd.triangles.push((line.to_owned(), corners));
                    }
                    ("vertexanimation", Some(time)) => {
                        smd.shapes.resize_with(time.parse::<usize>().unwrap() + 1, HashMap::new);
                    }
                    ("vertexanimation", None) => {
                        let v = numbers(line);
                        let vertex = (Vec3::new(v[1], v[2], v[3]), Vec3::new(v[4], v[5], v[6]));
                        smd.shapes.last_mut().unwrap().insert(v[0] as usize, vertex);
                    }
                    _ => panic!("unknown section {section}"),
                }
            }
        }
        smd
    }

    fn place(&self, bone: &str) -> Vec3 {
        let i = self.names.iter().position(|name| name == bone).unwrap_or_else(|| panic!("no bone {bone}"));
        self.frames[0][i].w_axis.truncate()
    }
}

/// The commands of a script, each with its words and everything in its braces.
fn commands(script: &str) -> Vec<Vec<String>> {
    let mut words = Vec::new();
    for line in script.lines() {
        assert_eq!(line.matches('"').count() % 2, 0, "{line}");
        for (i, piece) in line.split('"').enumerate() {
            if i % 2 == 1 { words.push(piece.to_owned()) } else { words.extend(piece.split_whitespace().map(str::to_owned)) }
        }
    }
    let mut commands: Vec<Vec<String>> = Vec::new();
    let mut depth = 0;
    for word in words {
        depth += i32::from(word == "{") - i32::from(word == "}");
        if depth == 0 && word.starts_with('$') { commands.push(vec![word]) } else { commands.last_mut().unwrap().push(word) }
    }
    assert_eq!(depth, 0);
    commands
}

#[test]
fn the_reference_stands_upright() {
    let bones = skeleton::reference().bones;
    let place = |name: &str| bones.iter().find(|bone| bone.name.ends_with(name)).unwrap().world.w_axis.truncate();
    assert!((place("Head1").z - 64.6).abs() < 0.1, "{}", place("Head1"));
    assert!((place("L_Foot").z - 4.3).abs() < 0.1);
    // The left hand is on the character's left, which is +X for someone who faces -Y.
    assert!((place("L_Hand") - Vec3::new(22.7, 2.3, 40.8)).length() < 0.2, "{}", place("L_Hand"));
    assert!((place("L_Hand") * Vec3::new(-1.0, 1.0, 1.0) - place("R_Hand")).length() < 0.1);
}

#[test]
fn the_avatar_stands_in_the_games_pose() {
    let own = convert(Options::default());
    let [reference, avatar] =
        ["reference", "proportions"].map(|name| Smd::read(own.folder.path().join(name).with_extension("smd")));
    assert_eq!(reference.names, avatar.names);
    for (i, name) in reference.names.iter().enumerate() {
        let (game, own) =
            (reference.frames[0][i].to_scale_rotation_translation(), avatar.frames[0][i].to_scale_rotation_translation());
        // Animations only fit when nothing but places differ.
        assert!(game.1.dot(own.1).abs() > 0.99999, "{name} is turned");
    }
    let leg = "ValveBiped.Bip01_L_Thigh";
    let height = sample().avatar.model.bones[sample().avatar.model.human[HumanBone::LeftUpperLeg].unwrap()].rest.w_axis.y;
    assert!((avatar.place(leg).z * 0.0254 - height).abs() < 0.01, "the avatar has its own size");
    assert!(avatar.place("ValveBiped.Bip01_L_Hand").x > 5.0);
    let segment = |smd: &Smd| (smd.place("ValveBiped.Bip01_L_Finger11") - smd.place("ValveBiped.Bip01_L_Finger1")).normalize();
    assert!(segment(&avatar).dot(segment(&reference)) > 0.999, "fingers are half closed, as in the game");

    let stretched = convert(Options { own_proportions: false, ..Options::default() });
    let stretched = Smd::read(stretched.folder.path().join("proportions.smd"));
    for bone in
        ["Pelvis", "Head1", "L_Hand", "R_Hand", "L_Foot", "R_Foot", "L_Finger2"].map(|name| format!("ValveBiped.Bip01_{name}"))
    {
        assert!((stretched.place(&bone) - reference.place(&bone)).length() < 0.05, "{bone}");
    }
}

#[test]
fn the_compiler_gets_what_it_can_use() {
    let converted = convert(Options::default());
    let open = |name: &str| Smd::read(converted.folder.path().join(name));
    for kind in ["body", "friend", "foe", "arms"] {
        let script = std::fs::read_to_string(converted.folder.path().join(format!("{kind}.qc"))).unwrap();
        assert!(script.is_ascii());
        let script = commands(&script);
        let all = |command: &str| script.iter().filter(|words| words[0] == command).map(|words| &words[1..]).collect::<Vec<_>>();
        assert_eq!(all("$modelname")[0][0], format!("sona/{}/{kind}.mdl", converted.id));
        assert!(all("$modelname")[0][0].len() < 64);

        let defined: Vec<&String> = all("$definebone").iter().map(|words| &words[0]).collect();
        assert!(defined.len() <= 255);
        let mut pieces = all("$body");
        let shaped = all("$model");
        let switched = all("$bodygroup");
        assert!(pieces.len() + shaped.len() + switched.len() <= 32);
        pieces.extend(&shaped);
        let mut meshes: Vec<&String> = pieces.iter().map(|words| &words[1]).collect();
        meshes.extend(switched.iter().map(|words| words.iter().find(|word| word.ends_with(".smd")).unwrap()));
        let mut materials = HashSet::new();
        for mesh in meshes {
            let mesh = open(mesh);
            assert_eq!(mesh.names.iter().collect::<Vec<_>>(), defined);
            assert!(!mesh.triangles.is_empty());
            for (material, corners) in &mesh.triangles {
                materials.insert(material.clone());
                for corner in corners {
                    assert!((1..=3).contains(&corner.weights.len()));
                    assert!((corner.weights.iter().map(|(_, weight)| weight).sum::<f32>() - 1.0).abs() < 1e-4);
                    assert!(corner.weights.iter().all(|(bone, _)| *bone < defined.len()));
                }
            }
        }
        assert!(materials.len() <= 32);
        for material in &materials {
            check_material(&converted, material);
        }

        for (command, position) in [("$bonemerge", 0), ("$attachment", 1), ("$ikchain", 1), ("$jigglebone", 0), ("$hbox", 1)] {
            for words in all(command) {
                assert!(defined.contains(&&words[position]), "{command} {}", words[position]);
            }
        }
        if kind == "arms" {
            continue;
        }
        assert_eq!(script.iter().find(|words| words[0] == "$sequence").unwrap()[1], "ragdoll", "the server poses ragdolls by it");
        assert_eq!(all("$jigglebone").len(), defined.len() - skeleton::reference().bones.len());
        for words in all("$model") {
            check_shapes(&open(&words[1]), &open(&words[1].replace(".smd", ".vta")), words);
        }
        let controllers: Vec<&[String]> =
            all("$model").iter().flat_map(|words| words.windows(6)).filter(|w| w[0] == "flexcontroller").collect();
        let names: HashSet<&String> = controllers.iter().map(|words| &words[5]).collect();
        let flexes = shaped.iter().flat_map(|words| words.windows(4)).filter(|w| w[0] == "flex" && w[2] == "frame");
        assert!(flexes.map(|words| &words[1]).all(|name| names.contains(name)), "every shape has a slider");
        assert_eq!(names.len(), controllers.len(), "every slider exists once");
        assert!(names.len() <= 96);
        check_ragdoll(&open("physics.smd"), &open("proportions.smd"), all("$collisionjoints")[0]);
    }
}

fn check_material(converted: &Converted, name: &str) {
    let text =
        |path: String| String::from_utf8(converted.files.get(&path).unwrap_or_else(|| panic!("no {path}")).clone()).unwrap();
    let material = text(format!("materials/models/sona/{}/{name}.vmt", converted.id));
    let words: Vec<&str> = material.split('"').skip(1).step_by(2).collect();
    for pair in words[1..].chunks(2).filter(|pair| pair[1].starts_with("models/")) {
        let texture = &converted.files[&format!("materials/{}.vtf", pair[1])];
        let texture = vtf::from_bytes(texture).unwrap();
        assert!(texture.highres_image.decode(0).is_ok(), "{} of {name}", pair[0]);
    }
}

/// Every vertex of the mesh has to find itself in the first frame, because the compiler matches them by place.
fn check_shapes(mesh: &Smd, shapes: &Smd, words: &[String]) {
    let flexes = words.windows(4).filter(|words| words[0] == "flex" && words[2] == "frame").count();
    assert_eq!(shapes.frames.len(), flexes + 1);
    assert_eq!(shapes.shapes.len(), flexes + 1);
    for (_, corners) in &mesh.triangles {
        for corner in corners {
            assert!(shapes.shapes[0].values().any(|(place, _)| place.distance(corner.place) < 1e-4));
        }
    }
    for shape in &shapes.shapes[1..] {
        assert!(shape.keys().all(|vertex| shapes.shapes[0].contains_key(vertex)));
    }
}

/// Bodies are closed and bulge outwards everywhere, and joints connect bones that have a body.
fn check_ragdoll(physics: &Smd, avatar: &Smd, words: &[String]) {
    let mut solids: HashMap<usize, Vec<[Vec3; 3]>> = HashMap::new();
    for (_, corners) in &physics.triangles {
        solids.entry(corners[0].weights[0].0).or_default().push(corners.each_ref().map(|corner| corner.place));
    }
    assert_eq!(solids.len(), 18);
    for (bone, triangles) in &solids {
        let name = &physics.names[*bone];
        let key = |v: Vec3| (v * 1000.0).round().as_ivec3().to_array();
        let mut edges = HashSet::new();
        for [a, b, c] in triangles {
            for (from, to) in [(a, b), (b, c), (c, a)] {
                assert!(edges.insert((key(*from), key(*to))), "{name} has a double edge");
            }
            let normal = (*b - *a).cross(*c - *a).normalize();
            assert!(triangles.iter().flatten().all(|corner| normal.dot(*corner - *a) < 0.01), "{name} is dented");
        }
        assert!(edges.iter().all(|(from, to)| edges.contains(&(*to, *from))), "{name} has a hole");
        assert!(triangles.iter().flatten().all(|corner| corner.distance(avatar.frames[0][*bone].w_axis.truncate()) < 40.0));
        assert!(words.iter().filter(|word| *word == name).count() >= 2);
    }
}

#[test]
fn the_archive_lists_what_it_holds() {
    let files = [("models/sona/a.mdl", vec![1u8; 5]), ("sound/sona/b.ogg", vec![2; 3])];
    let archive = addon::pack("Pip", &files.iter().map(|(path, content)| (path.to_string(), content.clone())).collect());
    assert_eq!(&archive[..5], b"GMAD\x03");
    let mut at = 5 + 8 + 8 + 1;
    let text = |at: &mut usize| {
        let end = *at + archive[*at..].iter().position(|byte| *byte == 0).unwrap();
        String::from_utf8(archive[std::mem::replace(at, end + 1)..end].to_vec()).unwrap()
    };
    assert_eq!([(); 3].map(|()| text(&mut at)), ["Pip", "{}", "Sona"]);
    at += 4;
    let mut content: Vec<u8> = Vec::new();
    for (path, bytes) in &files {
        at += 4;
        assert_eq!(text(&mut at), *path);
        assert_eq!(archive[at..at + 8], (bytes.len() as u64).to_le_bytes());
        at += 8 + 4;
        content.extend(bytes);
    }
    assert_eq!(archive[at..at + 4], [0; 4]);
    assert_eq!(archive[at + 4..archive.len() - 4], content);
}

#[test]
fn the_archive_travels_packed() {
    let archive = vec![7; 100_000];
    let packed = pack(&archive).unwrap();
    assert!(packed.len() < 1000);
    // The game reads the size from here before it unpacks anything.
    assert_eq!(packed[5..13], 100_000u64.to_le_bytes());
    let mut unpacked = Vec::new();
    LzmaReader::new_mem_limit(&packed[..], u32::MAX, None).unwrap().read_to_end(&mut unpacked).unwrap();
    assert_eq!(unpacked, archive);
}

#[test]
fn only_builds_that_are_needed_stay() {
    let game = tempfile::tempdir().unwrap();
    let plan = |max_texture| Plan { game: game.path().into(), options: Options::default(), max_texture };
    let build = |avatar: &str, max_texture| plan(max_texture).build_id(avatar, "package");
    let place = |build: &str| file(game.path(), build);
    std::fs::create_dir_all(place("-").parent().unwrap()).unwrap();
    // Pip is ready, Robin's build is only wanted yet, and nobody has Wren any more.
    let builds =
        [(PIP, 512), (PIP, 1024), ("robin", 512), ("robin", 1024), ("wren", 512)].map(|(avatar, size)| build(avatar, size));
    for (hours, build) in (1..).zip(&builds) {
        for extension in ["gma", "lzma"] {
            let file = std::fs::File::create(place(build).with_extension(extension)).unwrap();
            file.set_modified(SystemTime::now() - Duration::from_secs(hours * 3600)).unwrap();
        }
    }
    tidy(game.path(), &[(PIP.into(), build(PIP, 1024)), ("robin".into(), build("robin", 2048))]);
    let stays = |extension| builds.each_ref().map(|build| place(build).with_extension(extension).is_file());
    assert_eq!(stays("gma"), [false, true, true, false, false]);
    assert_eq!(stays("lzma"), stays("gma"));
}

#[test]
fn a_conversion_waits_for_the_right_version() {
    let plan = Plan { game: "nowhere".into(), options: Options::default(), max_texture: 512 };
    let mut job = Job::new(PIP, &plan.build_id(PIP, "the next version"), plan);
    job.start(sample().into());
    assert!(job.is_waiting());
    job.cancel();
    assert!(!job.is_waiting() && job.progress().contains("cancelled"));
}

#[test]
fn the_description_names_real_groups_and_materials() {
    let converted = convert(Options::default());
    let description: Value =
        serde_json::from_slice(&converted.files[&format!("data_static/sona/{}.json", converted.id)]).unwrap();
    let script = std::fs::read_to_string(converted.folder.path().join("body.qc")).unwrap();
    let script = commands(&script);
    let is_group = |name: &str| script.iter().any(|words| words[0] == "$bodygroup" && words[1] == name);
    let slots = description["slots"].as_object().unwrap();
    for part in description["parts"].as_array().unwrap() {
        assert!(part["groups"].as_object().into_iter().flatten().all(|(name, _)| is_group(name)));
        assert!(part["slot"].as_str().is_none_or(|slot| slots.contains_key(slot)));
    }
    let avatar = sample().avatar;
    assert_eq!(description["toggles"].as_array().unwrap().len(), avatar.toggles.len());
    let sounds = description["reactions"].as_array().unwrap().iter().flat_map(|reaction| reaction["sounds"].as_array().unwrap());
    for sound in sounds {
        assert!(converted.files.contains_key(&format!("sound/sona/{}/{}", converted.id, sound.as_str().unwrap())));
    }
    let swaps =
        description["toggles"].as_array().unwrap().iter().flat_map(|toggle| toggle["look"]["materials"].as_array().unwrap());
    for swap in swaps {
        assert!(converted.files.contains_key(&format!("materials/models/sona/{}/m{}.vmt", converted.id, swap[1])));
    }
}

/// Runs the whole conversion with the real compiler. `SONA_GARRYSMOD` is the folder of a game or a dedicated server.
#[test]
#[ignore = "needs Garry's Mod or its dedicated server"]
fn the_real_compiler_accepts_the_avatar() {
    let game = PathBuf::from(std::env::var_os("SONA_GARRYSMOD").expect("SONA_GARRYSMOD is set"));
    let plan = Plan { game, options: Options::default(), max_texture: 1024 };
    let loaded = sample();
    let build = plan.build_id(PIP, &loaded.hash);
    let mut job = Job::new(PIP, &build, plan);
    job.start(loaded.into());
    loop {
        let progress: Value = serde_json::from_str(&job.progress()).unwrap();
        match progress["state"].as_str().unwrap() {
            "working" => std::thread::sleep(std::time::Duration::from_millis(200)),
            state => return assert_eq!(state, "done", "{progress}"),
        }
    }
}
