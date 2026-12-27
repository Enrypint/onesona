//! Loads the sample avatars the way games do.

use std::collections::{HashMap, HashSet};
use std::path::Path;
use std::sync::Arc;

use glam::{Mat4, Vec3};
use serde_json::{Value, json};
use sona::HumanBone::*;
use sona::check::check;
use sona::instance::Mood;
use sona::strike::Strike;
use sona::{Avatar, Basis, HumanBone, Instance, Package, Posture, Rig, Stance};

fn sample(name: &str) -> Package {
    Package::read_folder(&Path::new(env!("CARGO_MANIFEST_DIR")).join("../../avatars").join(name)).unwrap()
}

fn pip() -> Package {
    sample("pip")
}

#[test]
fn loads_without_problems_after_a_zip() {
    for package in ["pip", "rusk"].map(sample) {
        let zip = package.zip().unwrap();
        let unzipped = Package::unzip(&zip).unwrap();
        assert_eq!(unzipped.files, package.files);
        assert_eq!(unzipped.zip().unwrap(), zip, "the same files give the same package");
        let avatar = Avatar::load(&unzipped, "", 512).unwrap();
        assert_eq!(check(&avatar, ""), []);
        assert!(avatar.model.images.iter().all(|image| image.width.max(image.height) <= 512));
    }
}

#[test]
fn expressions_move_each_vertex_once() {
    for avatar in ["pip", "rusk"].map(|name| Avatar::load(&sample(name), "", 1).unwrap()) {
        for name in ["blink", "aa", "happy", "angry", "surprised"] {
            let shape = avatar.model.shapes.iter().find(|shape| shape.name == name).expect(name);
            let vertices: HashSet<u32> = shape.deltas.iter().map(|delta| delta.vertex).collect();
            assert_eq!(vertices.len(), shape.deltas.len(), "{name} is bound to several meshes, and each counts once");
        }
    }
}

#[test]
fn games_can_change_it() {
    let package = pip();
    let bone = |game: &str| package.manifest(game).unwrap().props["Lantern"].bone.clone();
    assert_ne!(bone("minecraft"), bone("bonelab"));
    Avatar::load(&package, "minecraft", 1).unwrap();
}

#[test]
fn too_many_toggles_are_refused() {
    let mut package = pip();
    let load = |package: &Package| Avatar::load(package, "crowded", 1).map(|avatar| avatar.toggles.len());
    let had = load(&package).unwrap();
    for (count, fits) in [(64, true), (65, false)] {
        let more: HashMap<String, Value> = (had..count).map(|i| (format!("Toggle {i}"), json!({}))).collect();
        package.files.insert("games/crowded.json".into(), json!({ "toggles": more }).to_string().into_bytes());
        assert_eq!(load(&package).is_ok(), fits, "{count} toggles");
    }
}

#[test]
fn fits_a_hero_with_long_legs() {
    let avatar = Arc::new(Avatar::load(&pip(), "", 1).unwrap());
    let own = |bone: HumanBone| avatar.model.human[bone].map(|i| avatar.model.bones[i].rest);
    let raised = |bone: HumanBone| match bone {
        LeftToes | RightToes => -0.03,
        LeftFoot | RightFoot => 0.05,
        LeftLowerLeg | RightLowerLeg => 0.3,
        _ => 0.6,
    };
    let rest = std::array::from_fn(|i| {
        let bone = HumanBone::ALL[i];
        own(bone).map(|rest| Mat4::from_translation(Vec3::Y * raised(bone)) * rest)
    });
    let mut rig = Rig::new(Basis::ENGINE, &rest);
    rig.follow_joints = true;
    let mut instance = Instance::new(avatar.clone(), Arc::new(rig));
    instance.update(Some(&rest.map(|bone| bone.unwrap_or(Mat4::NAN))), Mat4::IDENTITY, 0.0);
    let ends = |heights: Vec<f32>| {
        let ends = heights.iter().fold([f32::MAX, f32::MIN], |[low, high], y| [low.min(*y), high.max(*y)]);
        assert!(ends[1] > ends[0]);
        ends
    };
    let [ground, top] = ends(avatar.model.vertices.iter().map(|vertex| vertex.position.y).collect());
    let [soles, ears] = ends(instance.vertices().iter().map(|vertex| vertex.position[1]).collect());
    assert!((soles - ground).abs() < 0.01, "the soles are at {soles} and not at {ground}");
    assert!((ears - top - 0.6).abs() < 0.01, "only the legs grow, not the head");
}

#[test]
fn missing_legs_walk_by_themselves() {
    let avatar = Arc::new(Avatar::load(&pip(), "", 1).unwrap());
    let own = |bone: HumanBone| avatar.model.human[bone].map(|i| avatar.model.bones[i].rest);
    let rest = std::array::from_fn(|i| own(HumanBone::ALL[i]).filter(|_| [Hips, Chest, Head].contains(&HumanBone::ALL[i])));
    // The left leg after one second, and how far its foot swung forwards in that time.
    let walk = |hips: Mat4, speed: f32| {
        let mut instance = Instance::new(avatar.clone(), Arc::new(Rig::new(Basis::ENGINE, &rest)));
        instance.stance = Stance { speed, ..Stance::default() };
        let pose = rest.map(|bone| bone.map_or(Mat4::NAN, |bone| hips * bone));
        (0..60).fold((Vec3::ZERO, Vec3::ZERO, 0.0f32), |(.., swing), _| {
            instance.update(Some(&pose), Mat4::IDENTITY, 1.0 / 60.0);
            let [hip, foot] = [LeftUpperLeg, LeftFoot].map(|bone| instance.bone(bone).unwrap().w_axis.truncate());
            (hip, foot, swing.max((foot - hip).z))
        })
    };
    let ankle = own(LeftFoot).unwrap().w_axis.y;
    for low in [0.0, 0.05, 0.12] {
        let (_, foot, _) = walk(Mat4::from_translation(Vec3::NEG_Y * low), 0.0);
        assert!((foot.y - ankle).abs() < 0.01, "{low} lower, the foot is at {} and not at {ankle}", foot.y);
    }
    assert!(walk(Mat4::IDENTITY, 2.0).2 > walk(Mat4::IDENTITY, 0.0).2 + 0.05, "it takes steps");
    let lying = Mat4::from_translation(Vec3::Y * 0.2) * Mat4::from_rotation_x(1.5);
    let (hip, foot, _) = walk(lying, 2.0);
    assert!((foot - hip).normalize().dot(lying.transform_vector3(Vec3::NEG_Y)) > 0.95, "lying down, the legs follow the body");
}

#[test]
fn samples_walk_and_sit_like_animals() {
    for package in ["pip", "rusk"].map(sample) {
        let avatar = Arc::new(Avatar::load(&package, "", 1).unwrap());
        let own = |bone: HumanBone| avatar.model.human[bone].map(|i| avatar.model.bones[i].rest);
        let mut instance = Instance::new(avatar.clone(), Arc::new(Rig::new(Basis::ENGINE, &std::array::from_fn(|_| None))));
        let name = &avatar.manifest.name;
        let ankle = own(LeftFoot).unwrap().w_axis.y;
        for (posture, speed) in [(Posture::OnFours, 0.0), (Posture::OnFours, 1.5), (Posture::Sitting, 0.0)] {
            instance.stance = Stance { speed, posture };
            (0..120).for_each(|_| instance.update(None, Mat4::IDENTITY, 1.0 / 60.0));
            let place = |bone: HumanBone| instance.bone(bone).unwrap().w_axis.truncate();
            for bone in [LeftFoot, RightFoot, LeftHand, RightHand] {
                let height = place(bone).y;
                assert!((-0.02..ankle + 0.16).contains(&height), "{name}, {posture:?}: {bone:?} is at {height}");
            }
            let (hips, head) = (place(Hips), place(Head));
            assert!(head.z > hips.z + 0.05 && head.y > hips.y - 0.05, "{name}, {posture:?}: hips {hips}, head {head}");
            let shins = place(LeftLowerLeg).z - place(LeftUpperLeg).z;
            assert!(posture != Posture::Sitting || shins > 0.05, "{name} sits with bent knees");
            let lowest = instance.vertices().iter().map(|vertex| vertex.position[1]).fold(f32::MAX, f32::min);
            assert!(lowest > -0.25, "{name}, {posture:?}: something is {lowest} below the ground");
        }
    }
}

#[test]
fn bones_without_a_matrix_move_by_themselves() {
    let avatar = Arc::new(Avatar::load(&pip(), "", 1).unwrap());
    let own = |bone: HumanBone| avatar.model.human[bone].map(|i| avatar.model.bones[i].rest);
    let rest = std::array::from_fn(|i| own(HumanBone::ALL[i]));
    let mut pose = rest.map(|bone| bone.unwrap_or(Mat4::NAN));
    for bone in [LeftUpperLeg, LeftLowerLeg, LeftFoot, RightUpperLeg, RightLowerLeg, RightFoot] {
        pose[bone as usize] = Mat4::NAN;
    }
    let mut instance = Instance::new(avatar.clone(), Arc::new(Rig::new(Basis::ENGINE, &rest)));
    instance.stance = Stance { speed: 2.0, ..Stance::default() };
    let mut swing = [f32::MAX, f32::MIN];
    for _ in 0..90 {
        instance.update(Some(&pose), Mat4::IDENTITY, 1.0 / 60.0);
        let z = instance.bone(LeftFoot).unwrap().w_axis.z;
        swing = [swing[0].min(z), swing[1].max(z)];
    }
    assert!(swing[1] - swing[0] > 0.1, "the legs walk: {swing:?}");
    let hand = instance.bone(LeftHand).unwrap().w_axis.truncate();
    assert!(hand.distance(own(LeftHand).unwrap().w_axis.truncate()) < 0.01, "the arms stay where the game holds them");
    assert!(instance.vertices().iter().all(|vertex| vertex.position.iter().all(|axis| axis.is_finite())));
}

#[test]
fn nodes_that_hang_on_themselves_are_refused() {
    for nodes in [json!([{ "children": [1] }, { "children": [1] }]), json!([{ "children": [1, 2] }, { "children": [2] }, {}])] {
        let mut text = json!({ "asset": { "version": "2.0" }, "scenes": [{ "nodes": [0] }], "nodes": nodes }).to_string();
        text.push_str(&" ".repeat(text.len().next_multiple_of(4) - text.len()));
        let chunk = |kind: &[u8], data: &[u8]| [&(data.len() as u32).to_le_bytes(), kind, data].concat();
        let chunks = [chunk(b"JSON", text.as_bytes()), chunk(b"BIN\0", &[0; 4])].concat();
        let glb = [b"glTF".as_slice(), &2u32.to_le_bytes(), &(12 + chunks.len() as u32).to_le_bytes(), &chunks].concat();
        let error = sona::import::import(&glb, 1).err().unwrap().to_string();
        assert!(error.contains("more than one other node"), "{error}");
    }
}

#[test]
fn a_mood_shows_until_somebody_makes_another_face() {
    let avatar = Arc::new(Avatar::load(&sample("rusk"), "", 1).unwrap());
    let rig = Arc::new(Rig::new(Basis::ENGINE, &[None; sona::HUMAN_BONES]));
    let face = |mood: Mood, toggle: Option<&str>| {
        let mut instance = Instance::new(avatar.clone(), rig.clone());
        instance.mood = mood;
        if let Some(toggle) = toggle {
            instance.set_toggle(avatar.manifest.toggles.get_index_of(toggle).unwrap(), true);
        }
        (0..60).for_each(|_| instance.update(None, Mat4::IDENTITY, 0.01));
        instance.vertices().iter().map(|vertex| Vec3::from(vertex.position)).collect::<Vec<_>>()
    };
    let differ = |one: &[Vec3], other: &[Vec3]| one.iter().zip(other).any(|(one, other)| one.distance(*other) > 0.004);
    let calm = face(Mood::Calm, None);
    for mood in [Mood::Happy, Mood::Sad, Mood::Scared, Mood::Focused, Mood::Tired, Mood::Asleep] {
        assert!(differ(&calm, &face(mood, None)), "{mood:?}");
    }
    assert!(!differ(&face(Mood::Calm, Some("Smile")), &face(Mood::Asleep, Some("Smile"))), "the player's choice comes first");
}

#[test]
fn everybody_gets_into_the_poses_of_pictures_without_a_limb_inside_another() {
    let file = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../games/casualties-unknown/poses.json");
    let poses: Value = serde_json::from_slice(&std::fs::read(file).unwrap()).unwrap();
    let pictures = poses["pictures"].as_object().unwrap();
    let poses: HashMap<&str, Arc<Strike>> = pictures
        .iter()
        .map(|(name, pose)| (name.as_str(), Arc::new(serde_json::from_value(pose.clone()).expect(name))))
        .collect();
    assert_eq!(poses.len(), 9);
    for name in ["pip", "rusk"] {
        let avatar = Arc::new(Avatar::load(&sample(name), "", 1).unwrap());
        let mut instance = Instance::new(avatar.clone(), Arc::new(Rig::new(Basis::ENGINE, &[None; sona::HUMAN_BONES])));
        let rest = |bone: HumanBone| avatar.model.bones[avatar.model.human[bone].unwrap()].rest.w_axis;
        for picture in ["menu0", "load2"] {
            instance.strike(Some(poses[picture].clone()));
            instance.update(None, Mat4::IDENTITY, 0.01);
            assert!(instance.overlap().unwrap() < 0.03, "{name} in {picture}: {:?}", instance.overlap());
            let place = |bone: HumanBone| instance.bones()[avatar.model.human[bone].unwrap()].w_axis;
            assert!(place(Hips).y < rest(Hips).y * 0.6, "{name} sits in {picture}");
            for foot in [LeftFoot, RightFoot] {
                assert!((place(foot).y - rest(foot).y).abs() < 0.05, "{name} has the feet on the ground in {picture}");
            }
        }
        instance.strike(None);
        instance.update(None, Mat4::IDENTITY, 0.01);
        assert!(instance.overlap().is_none());
    }
}

#[test]
fn a_tail_lies_where_a_picture_wants_it() {
    for name in ["pip", "rusk"] {
        let avatar = Arc::new(Avatar::load(&sample(name), "", 1).unwrap());
        let bones = avatar.model.tail();
        assert!(bones.len() > 5, "{name}");
        let mut instance = Instance::new(avatar.clone(), Arc::new(Rig::new(Basis::ENGINE, &[None; sona::HUMAN_BONES])));
        instance.swing = 0.0;
        instance.tail = Some([Vec3::X, Vec3::X]);
        instance.update(None, Mat4::IDENTITY, 0.01);
        let place = |bone: usize| instance.bones()[bone].w_axis.truncate();
        let (first, last) = (place(bones[0].0), place(bones[bones.len() - 1].0));
        assert!((last - first).normalize().dot(Vec3::X) > 0.99, "{name}");
    }
}

#[test]
fn every_vertex_belongs_to_a_limb_or_the_tail() {
    let avatar = Avatar::load(&pip(), "", 1).unwrap();
    let model = &avatar.model;
    let shares = |bones: u64| model.shares(bones).collect::<Vec<u8>>();
    assert!(shares(!0).iter().all(|share| *share > 250));

    let place = |bone: HumanBone| model.bones[model.human[bone].unwrap()].rest.w_axis;
    let tail = shares(1 << sona::model::TAIL);
    let behind = |vertex: &sona::model::SkinVertex| vertex.position.z < place(Hips).z;
    assert!(tail.iter().any(|share| *share > 250));
    assert!(model.vertices.iter().zip(&tail).all(|(vertex, share)| *share < 250 || behind(vertex)));

    let fingers = RightThumbMetacarpal as u32..=RightLittleDistal as u32;
    let hand = shares(fingers.fold(1 << RightHand as u32, |bones, finger| bones | 1 << finger));
    let wrist = place(RightHand).x;
    assert!(hand.iter().any(|share| *share > 250));
    assert!(model.vertices.iter().zip(&hand).all(|(vertex, share)| *share < 250 || vertex.position.x < wrist + 0.05));
}
