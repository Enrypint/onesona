//! Converts the sample avatar for a stand-in game: skeletons with the names, axes and sizes of the real one.

use std::path::Path;

use glam::{Mat3, Mat4, Vec2, Vec3};
use sona::manifest::Trigger;
use sona::{Avatar, HumanBone};

use crate::convert::{GAME, convert};
use crate::fit::{Fit, human_bone, to_actor};
use crate::game::{Game, Weapons};
use crate::package::{Package, Writer};
use crate::skeletal::*;
use crate::*;

/// Joints of a figure that hangs its arms at an angle, in actor space: name, parent and place. Only the left side.
const FIGURE: [(&str, &str, [f32; 3]); 21] = [
    ("", "", [0.0, 0.0, 0.0]),
    ("pelvis", "", [0.0, 0.0, 0.0]),
    ("spine", "pelvis", [0.0, 0.0, 8.0]),
    ("spine1", "spine", [-1.0, 0.0, 18.0]),
    ("spine2", "spine1", [-2.0, 0.0, 29.0]),
    ("neck", "spine2", [-1.0, 0.0, 46.0]),
    ("head", "neck", [1.0, 0.0, 53.0]),
    ("l clavicle", "neck", [-1.0, -3.0, 43.0]),
    ("l upperarm", "l clavicle", [-1.0, -14.0, 42.0]),
    ("l forearm", "l upperarm", [-3.0, -31.0, 26.0]),
    ("l hand", "l forearm", [2.0, -47.0, 9.0]),
    ("l finger0", "l hand", [5.0, -47.0, 7.0]),
    ("l finger01", "l finger0", [8.0, -48.0, 5.0]),
    ("l finger1", "l hand", [5.0, -52.0, 3.0]),
    ("l finger11", "l finger1", [6.0, -55.0, 0.0]),
    ("l finger4", "l hand", [0.0, -52.0, 3.0]),
    ("l finger41", "l finger4", [0.0, -55.0, 0.0]),
    ("l thigh", "pelvis", [0.0, -8.0, -4.0]),
    ("l calf", "l thigh", [1.0, -9.0, -40.0]),
    ("l foot", "l calf", [-3.0, -10.0, -73.0]),
    ("l toe0", "l foot", [16.0, -10.0, -83.0]),
];

/// Bones whose X axis points at the next joint, like those of the game.
fn skeleton(prefix: &str, place: Place) -> Vec<Bone> {
    let mut joints: Vec<(String, String, Vec3)> = Vec::new();
    for (name, parent, at) in FIGURE {
        joints.push((name.into(), parent.into(), at.into()));
        if name.starts_with("l ") {
            let right = |name: &str| name.strip_prefix("l ").map_or(name.to_owned(), |name| format!("r {name}"));
            joints.push((right(name), right(parent), Vec3::from(at) * Vec3::new(1.0, -1.0, 1.0)));
        }
    }
    let find = |name: &str| joints.iter().position(|joint| joint.0 == name).unwrap();
    let to_mesh = place.matrix().inverse();
    let bone = |(name, parent, at): &(String, String, Vec3)| {
        let child = joints.iter().rfind(|joint| joint.1 == *name && !name.is_empty());
        let x = child.map_or(Vec3::Z, |child| (child.2 - *at).normalize());
        let y = Vec3::Y.cross(x).try_normalize().unwrap_or(Vec3::X);
        let rest = to_mesh * Mat4::from_translation(*at) * Mat4::from_mat3(Mat3::from_cols(x, y, x.cross(y)));
        Bone { name: format!("{prefix} {name}").trim().into(), parent: find(parent), rest }
    };
    joints.iter().map(bone).collect()
}

fn write_stand_in(folder: &Path, package: &str, mesh: &str, bones: Vec<Bone>, place: Place) {
    let point = |x: f32| Vertex { position: Vec3::X * x, normal: Vec3::Z, uv: Vec2::ZERO, influences: vec![(0, 1.0)] };
    let vertices = vec![point(0.0), point(1.0), point(2.0)];
    let mut writer = Writer::new();
    let animation = writer.import("Characters.animAvg", "MeshAnimation");
    write_mesh(
        &mut writer,
        mesh,
        &Mesh { bones, place, vertices, sections: vec![(0, vec![[0, 1, 2]])] },
        &[0],
        animation,
        &Tuning::PLAIN,
    );
    fs::write(folder.join("Animations").join(format!("{package}.ukx")), writer.finish()).unwrap();
}

pub fn write_game(folder: &Path) {
    for name in ["Animations", "System"] {
        fs::create_dir_all(folder.join(name)).unwrap();
    }
    let body = Place { origin: Vec3::new(0.0, 0.0, 5.0), rotation: [0, -16384, 0], ..Place::NONE };
    write_stand_in(folder, "Characters", "Avg_Dude", skeleton("MALE01", body), body);
    // The first bone of a real head looks to the side.
    let root = Mat4::from_mat3(Mat3::from_cols(-Vec3::Y, Vec3::X, Vec3::Z));
    let lip = Bone { name: face::LIP.into(), parent: 0, rest: Mat4::from_translation(Vec3::new(7.0, 0.0, 3.0)) };
    let head = vec![Bone { name: "NODE_Parent".into(), parent: 0, rest: root }, lip];
    write_stand_in(folder, "MoreHeads", "AW_Dude", head, Place::NONE);
    let gun = Place { scale: Vec3::splat(0.5), origin: Vec3::new(3.0, 0.0, -9.0), rotation: [0, 8192, 0] };
    write_stand_in(folder, "MP_Weapons", "MP_LS_Shovel", skeleton("Bip01", gun), gun);
    write_stand_in(folder, "FP_Weapons", "FP_Dude_Foot", skeleton("Bip01", gun), gun);
}

fn pip() -> sona::Package {
    sona::Package::read_folder(&Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../avatars/pip")).unwrap()
}

fn stand_in() -> (tempfile::TempDir, Game) {
    let folder = tempfile::tempdir().unwrap();
    write_game(folder.path());
    let game = Game::read(folder.path()).unwrap();
    (folder, game)
}

#[test]
fn skeletons_survive_the_file() {
    let (_folder, game) = stand_in();
    let expected = skeleton("MALE01", game.body.place);
    assert_eq!(game.body.animation.as_deref(), Some("Characters.animAvg"));
    // Turns are stored as quaternions, so places come back with a rounding error.
    assert!(game.lip.abs_diff_eq(Vec3::new(7.0, 0.0, 3.0), 1e-3), "{}", game.lip);
    assert!(game.head.transform_vector3(Vec3::X).abs_diff_eq(-Vec3::Y, 1e-3), "{}", game.head);
    assert_eq!(game.weapons[0].names, ["MP_LS_Shovel"]);
    for (bone, expected) in game.body.bones.iter().zip(&expected) {
        assert_eq!((&bone.name, bone.parent), (&expected.name, expected.parent));
        assert!(bone.rest.abs_diff_eq(expected.rest, 1e-3), "{}", bone.name);
    }
}

#[test]
fn names_of_game_bones_are_understood() {
    for (name, bone) in [
        ("MALE01 pelvis", Some(HumanBone::Hips)),
        ("MALE01 spine2", Some(HumanBone::UpperChest)),
        ("Bip01 L UpperArm", Some(HumanBone::LeftUpperArm)),
        ("bip01 r hand", Some(HumanBone::RightHand)),
        ("Bip01 R Finger12", Some(HumanBone::RightIndexDistal)),
        ("Bip01 L Toe0", Some(HumanBone::LeftToes)),
        ("MALE01", None),
        ("MESH_Barrel", None),
    ] {
        assert_eq!(human_bone(name), bone, "{name}");
    }
}

#[test]
fn joints_of_the_avatar_reach_those_of_the_game() {
    let (_folder, game) = stand_in();
    let avatar = Avatar::load(&pip(), GAME, 64).unwrap();
    let model = &avatar.model;
    let fit = Fit::new(model, &game.body, f32::INFINITY);
    let place = game.body.place.matrix();
    let at = |bone: usize| model.bones[bone].rest.w_axis.truncate();
    let game_joint = |name: &str| (place * game.body.bones[game.body.find(name).unwrap()].rest).w_axis.truncate();
    for (bone, name) in [
        (HumanBone::Hips, "MALE01 pelvis"),
        (HumanBone::LeftLowerArm, "MALE01 l forearm"),
        (HumanBone::RightFoot, "MALE01 r foot"),
    ] {
        let i = model.human[bone].unwrap();
        let joint = fit.matrices[i].transform_point3(model.bones[i].rest.w_axis.truncate());
        assert!(joint.distance(game_joint(name)) < 0.01, "{name}");
    }
    // The end of a limb and the start of the next one meet, whatever their lengths were.
    let (upper, lower) = (model.human[HumanBone::LeftUpperArm].unwrap(), model.human[HumanBone::LeftLowerArm].unwrap());
    let elbow = model.bones[lower].rest.w_axis.truncate();
    assert!(fit.matrices[upper].transform_point3(elbow).distance(fit.matrices[lower].transform_point3(elbow)) < 0.01);
    // Legs point where the game's do, and the soles stay on the ground, which is as deep as the game's lowest joint.
    let foot = model.human[HumanBone::LeftFoot].unwrap();
    let ankle = model.bones[foot].rest.w_axis.truncate();
    let ground = game.body.bones.iter().map(|bone| (place * bone.rest).w_axis.z).fold(f32::INFINITY, f32::min);
    assert!((fit.matrices[foot].transform_point3(Vec3::new(ankle.x, 0.0, ankle.z)).z - ground).abs() < 0.01);
    let shin = model.human[HumanBone::LeftLowerLeg].unwrap();
    assert!(fit.matrices[shin].transform_point3(ankle).distance(game_joint("MALE01 l foot")) < 0.01);
    // Thinner arms still reach the same joints.
    let thin = Fit::new(model, &game.body, 100.0);
    let hand = model.human[HumanBone::LeftHand].unwrap();
    let lower = thin.matrices[lower];
    assert!(lower.transform_point3(at(hand)).distance(game_joint("MALE01 l hand")) < 0.01);
    let across = |matrix: Mat4| matrix.transform_vector3((at(hand) - elbow).any_orthogonal_vector().normalize()).length();
    assert!((across(lower) - 100.0).abs() < 0.1 && across(fit.matrices[model.human[HumanBone::LeftLowerArm].unwrap()]) > 120.0);
    // Ears and tails keep their shape on a stretched body.
    for joint in model.springs.iter().flat_map(|spring| &spring.joints) {
        let size = |axis: Vec3| fit.matrices[joint.bone].transform_vector3(axis).length();
        assert!((size(Vec3::X) / size(Vec3::Y) - 1.0).abs() < 1e-3 && (size(Vec3::Z) / size(Vec3::Y) - 1.0).abs() < 1e-3);
    }
    // Forward stays forward.
    let forward = fit.matrices[model.human[HumanBone::Head].unwrap()].transform_vector3(Vec3::Z).normalize();
    assert!(forward.distance(Vec3::X) < 0.01 && to_actor().transform_vector3(Vec3::Y) == Vec3::Z);
}

#[test]
fn the_sample_avatar_becomes_a_package() {
    let (folder, game) = stand_in();
    let converted = convert(&pip(), &game, &Settings { max_texture: 64, ..Settings::default() }).unwrap();
    let path = folder.path().join("Sona_Test.ukx");
    fs::write(&path, &converted.bytes).unwrap();
    let package = Package::open(&path).unwrap();
    let meshes: Vec<&str> = package.of_class("SkeletalMesh").map(|mesh| mesh.name.as_str()).collect();
    assert_eq!(meshes, ["Body", "Head", "Arms0", "Arms1"]);
    let read =
        |name: &str| Skeleton::read(&package, package.of_class("SkeletalMesh").find(|mesh| mesh.name == name).unwrap()).unwrap();
    // The game finds its own bones by name and number, so they come first and stay unchanged.
    assert!(read("Body").bones.iter().zip(&game.body.bones).all(|(ours, theirs)| ours.name == theirs.name));
    assert_eq!(read("Head").animation.as_deref(), Some("Sona_Test.HeadAnims"));
    // Hats hang from the first bone, so it has to be turned like the game's.
    assert!(read("Head").bones[0].rest.abs_diff_eq(game.head, 1e-3));
    assert_eq!(read("Arms0").bones[0].name, "SonaRoot");
    assert!(read("Arms0").find("Bip01 l hand").is_some() && read("Arms0").find("Bip01 l foot").is_none());
    // The Dude kicks with his left leg.
    assert!(read("Arms1").find("Bip01 l foot").is_some() && read("Arms1").find("Bip01 r foot").is_none());
    assert_eq!(package.of_class("SonaAvatar").count(), 1);
    assert_eq!(package.of_class("Sound").count(), 4);
}

#[test]
fn numbers_match_the_scripts() {
    let script = include_str!("../../Sona/Classes/SonaWearer.uc");
    for (name, trigger) in [
        ("DAMAGED", Trigger::Damaged),
        ("DYING", Trigger::Dying),
        ("ATTACKING", Trigger::Attacking),
        ("KILLING", Trigger::Killing),
        ("DEAD", Trigger::Dead),
        ("LOW_HEALTH", Trigger::LowHealth),
        ("BURNING", Trigger::Burning),
    ] {
        assert!(script.contains(&format!("const {name} = {};", trigger as i32)), "{name}");
    }
}

#[test]
fn the_game_is_found_in_a_collection() {
    let folder = tempfile::tempdir().unwrap();
    let inner = folder.path().join("POSTAL2Complete");
    assert_eq!(game::within(folder.path()), None);
    write_game(&inner);
    assert_eq!(game::within(folder.path()).as_ref(), Some(&inner));
    assert_eq!(game::within(&inner).as_ref(), Some(&inner));
}

/// Run with `cargo test -p sona-postal2 -- --ignored`. It only reads the game, and writes the package to `OUTPUT` if set.
#[test]
#[ignore = "needs the game"]
fn the_sample_avatar_fits_the_real_game() {
    let game = Game::read(&game::find().unwrap()).unwrap();
    let hands = |skeleton: &Skeleton| ["l", "r"].iter().all(|side| skeleton.find(&format!("Bip01 {side} hand")).is_some());
    let kicks = |weapons: &Weapons| weapons.is_foot && weapons.names == ["FP_Dude_Foot"];
    assert_eq!(game.weapons.iter().filter(|weapons| kicks(weapons)).count(), 1);
    assert!(game.weapons.len() > 5 && game.weapons.iter().all(|weapons| weapons.is_foot || hands(&weapons.skeleton)));
    // Its animations leave out the right hand, so no other weapon can share its arms.
    assert!(game.weapons.iter().any(|weapons| weapons.names == ["LS_Sledgehammer"]));
    for name in ["MP_LS_Shovel", "MP_LS_Nothing", "ED_Axe_NEW", "FP_Dude_Foot"] {
        assert!(game.weapons.iter().any(|weapons| weapons.names.iter().any(|weapon| weapon == name)), "{name}");
    }
    let converted = convert(&pip(), &game, &Settings::default()).unwrap();
    println!("{}", converted.summary);
    if let Some(output) = std::env::var_os("OUTPUT") {
        fs::write(output, &converted.bytes).unwrap();
    }
}

/// GitHub has no compiler for the scripts, so the finished package is in the repository. It carries the text of what it was made of.
#[test]
fn the_package_was_made_of_these_scripts() {
    let folder = Path::new(env!("CARGO_MANIFEST_DIR")).join("../Sona");
    let package = fs::read(folder.join("Sona.u")).unwrap();
    let package = String::from_utf8_lossy(&package).replace("\r\n", "\n");
    let scripts: Vec<_> = fs::read_dir(folder.join("Classes")).unwrap().map(|entry| entry.unwrap().path()).collect();
    assert!(!scripts.is_empty());
    for script in scripts {
        let text = fs::read_to_string(&script).unwrap().replace("\r\n", "\n");
        // The compiler drops the default values, so `build.ps1` puts them into a comment first.
        let kept = match text.split_once("\ndefaultproperties") {
            Some((code, defaults)) => format!("{code}\n/*{defaults}*/"),
            None => text.trim_end().to_owned(),
        };
        assert!(package.contains(&kept), "{} has changed since Sona.u was made: run build.ps1", script.display());
    }
}

/// Every variable that the converter writes has to exist in the class that the game loads.
#[test]
fn variables_match_the_scripts() {
    for (source, class, script) in [
        (include_str!("convert.rs"), "SonaAvatar", include_str!("../../Sona/Classes/SonaAvatar.uc")),
        (include_str!("lib.rs"), "SonaIndex", include_str!("../../Sona/Classes/SonaIndex.uc")),
    ] {
        let known: Vec<&str> = script
            .lines()
            .filter_map(|line| line.strip_prefix("var ")?.split(';').next())
            .flat_map(|line| line.split([' ', ',']).skip(1))
            .collect();
        let written: Vec<&str> = source.match_indices("Value::").filter_map(|(at, _)| source[..at].rsplit('"').nth(1)).collect();
        assert!(written.len() > 4, "{class}");
        written.iter().for_each(|name| assert!(known.contains(name), "{class} has no {name}"));
    }
}
