//! Drives a stick figure through the engine and checks where its bones and triangles end up.

use std::sync::Arc;

use HumanBone::*;
use glam::{Mat3, Mat4, Quat, Vec2, Vec3};
use sona::instance::view;
use sona::manifest::{Look, Manifest, Reaction, Tier, Toggle, Trigger};
use sona::model::*;
use sona::pose::Pose;
use sona::{Avatar, Basis, HUMAN_BONES, HumanBone, Instance, Package, Rig, Stance, look::Change};

const FIGURE: [(HumanBone, Option<HumanBone>, [f32; 3]); 13] = [
    (Hips, None, [0.0, 1.0, 0.0]),
    (Chest, Some(Hips), [0.0, 0.3, 0.0]),
    (Head, Some(Chest), [0.0, 0.3, 0.0]),
    (LeftUpperArm, Some(Chest), [0.2, 0.2, 0.0]),
    (LeftLowerArm, Some(LeftUpperArm), [0.3, 0.0, 0.0]),
    (LeftHand, Some(LeftLowerArm), [0.3, 0.0, 0.0]),
    (RightUpperArm, Some(Chest), [-0.2, 0.2, 0.0]),
    (RightLowerArm, Some(RightUpperArm), [-0.3, 0.0, 0.0]),
    (RightHand, Some(RightLowerArm), [-0.3, 0.0, 0.0]),
    (LeftUpperLeg, Some(Hips), [0.1, 0.0, 0.0]),
    (LeftLowerLeg, Some(LeftUpperLeg), [0.0, -0.5, 0.0]),
    (RightUpperLeg, Some(Hips), [-0.1, 0.0, 0.0]),
    (RightLowerLeg, Some(RightUpperLeg), [0.0, -0.5, 0.0]),
];

/// One triangle per bone, each its own part named after the bone, and a tail that swings.
fn figure() -> Model {
    let mut model = Model::default();
    let mut add = |name: &str, parent: Option<usize>, position: [f32; 3]| {
        let local = Transform { position: position.into(), rotation: Quat::IDENTITY, scale: Vec3::ONE };
        model.bones.push(Bone { name: name.into(), parent, local, rest: Mat4::IDENTITY });
        model.bones.len() - 1
    };
    let mut human = HumanMap::default();
    for (bone, parent, position) in FIGURE {
        human[bone] = Some(add(bone.name(), parent.and_then(|parent| human[parent]), position));
    }
    let tail = add("tail", human[Hips], [0.0, 0.0, -0.1]);
    model.human = human;
    model.update_rest();
    for (i, bone) in model.bones.iter().enumerate() {
        let start = model.indices.len() as u32;
        for corner in [Vec3::ZERO, Vec3::X * 0.01, Vec3::Y * 0.01] {
            model.indices.push(model.vertices.len() as u32);
            model.vertices.push(SkinVertex {
                position: bone.rest.transform_point3(corner),
                normal: Vec3::Z,
                uv: Vec2::ZERO,
                joints: [i as u16, 0, 0, 0],
                weights: [1.0, 0.0, 0.0, 0.0],
            });
        }
        let end = start + 3;
        model.parts.push(Part::new(&bone.name, 0, start..end));
    }
    let material = |name: &str| Material {
        name: name.into(),
        color: [1.0; 4],
        emissive: [0.0; 3],
        texture: None,
        emissive_texture: None,
        normal_texture: None,
        alpha: Alpha::Opaque,
        double_sided: false,
        shading: Shading::Lit,
    };
    model.materials = vec![material("day"), material("night")];
    model.shapes = vec![Shape { name: "ouch".into(), deltas: vec![Delta { vertex: 0, position: Vec3::Y, normal: Vec3::ZERO }] }];
    let joint = Joint { bone: tail, tail: Vec3::NEG_Z * 0.3, stiffness: 1.0, drag: 0.4, gravity: Vec3::ZERO, radius: 0.0 };
    model.springs = vec![Spring { joints: vec![joint], colliders: Vec::new() }];
    model
}

fn avatar(manifest: Manifest) -> Arc<Avatar> {
    Arc::new(Avatar::assemble(manifest, &Package::default(), |_| Ok(figure())).unwrap().0)
}

fn rest_pose(model: &Model) -> [Option<Mat4>; HUMAN_BONES] {
    std::array::from_fn(|i| model.human.0[i].map(|bone| model.bones[bone].rest))
}

fn filled(pose: &[Option<Mat4>; HUMAN_BONES]) -> Pose {
    pose.map(|bone| bone.unwrap_or(Mat4::NAN))
}

fn vertex(instance: &Instance, bone: HumanBone) -> Vec3 {
    let bone = instance.avatar().model.human[bone].unwrap();
    instance.vertices()[bone * 3].position.into()
}

fn assert_near(actual: Vec3, expected: Vec3) {
    assert!(actual.distance(expected) < 1e-3, "{actual} is not {expected}");
}

#[test]
fn rest_pose_leaves_the_mesh_alone() {
    let avatar = avatar(Manifest::default());
    let rest = rest_pose(&avatar.model);
    let mut instance = Instance::new(avatar.clone(), Arc::new(Rig::new(Basis::ENGINE, &rest)));
    instance.update(Some(&filled(&rest)), Mat4::IDENTITY, 0.016);
    for (vertex, rest) in instance.vertices().iter().zip(&avatar.model.vertices) {
        assert_near(vertex.position.into(), rest.position);
    }
    assert_eq!(instance.game_scale(), 1.0);
}

#[test]
fn mirrored_game_space_round_trips() {
    // Z up, left-handed, centimetres, twice as tall as the avatar.
    let basis = Basis { axes: Mat3::from_cols(Vec3::Z, Vec3::X, Vec3::Y), meters_per_unit: 0.01 };
    let mirrored = Basis { axes: Mat3::from_cols(Vec3::Z, Vec3::NEG_X, Vec3::Y), ..basis };
    for basis in [basis, mirrored] {
        let avatar = avatar(Manifest::default());
        let big = rest_pose(&avatar.model).map(|bone| {
            bone.map(|mut bone| {
                bone.w_axis = (bone.w_axis.truncate() * 2.0).extend(1.0);
                basis.export(bone)
            })
        });
        let mut pose = filled(&big);
        pose[Head as usize] *= basis.export(Mat4::from_rotation_y(1.0));
        let mut instance = Instance::new(avatar, Arc::new(Rig::new(basis, &big)));
        instance.update(Some(&pose), Mat4::IDENTITY, 0.016);
        assert_near(vertex(&instance, Hips), basis.exporter().transform_point3(Vec3::Y));
        assert!((instance.game_scale() - 2.0).abs() < 1e-3);
        let head = basis.import(instance.bone(Head).unwrap());
        assert_near(head.transform_vector3(Vec3::Z), Quat::from_rotation_y(1.0) * Vec3::Z);
    }
}

#[test]
fn joints_follow_the_game_when_asked() {
    let avatar = avatar(Manifest::default());
    let rest = rest_pose(&avatar.model);
    let mut pose = filled(&rest);
    pose[LeftHand as usize].w_axis += (Vec3::X * 0.25).extend(0.0);
    let mut rig = Rig::new(Basis::ENGINE, &rest);
    rig.follow_joints = true;
    let mut instance = Instance::new(avatar, Arc::new(rig));
    instance.update(Some(&pose), Mat4::IDENTITY, 0.016);
    assert_near(vertex(&instance, LeftHand), pose[LeftHand as usize].w_axis.truncate());
}

#[test]
fn limbs_stretch_to_the_games_joints() {
    let avatar = avatar(Manifest::default());
    // A character twice as tall whose upper arms are three times as long.
    let mut rest =
        rest_pose(&avatar.model).map(|bone| bone.map(|bone| Mat4 { w_axis: (bone.w_axis.truncate() * 2.0).extend(1.0), ..bone }));
    for bone in [LeftLowerArm, LeftHand] {
        rest[bone as usize].as_mut().unwrap().w_axis.x += 0.3;
    }
    let mut rig = Rig::new(Basis::ENGINE, &rest);
    rig.follow_joints = true;
    let mut instance = Instance::new(avatar.clone(), Arc::new(rig));
    instance.update(Some(&filled(&rest)), Mat4::IDENTITY, 0.016);
    let corner =
        |bone: HumanBone, corner: usize| Vec3::from(instance.vertices()[avatar.model.human[bone].unwrap() * 3 + corner].position);
    let size = |bone: HumanBone, axis: usize| corner(bone, axis).distance(corner(bone, 0)) / 0.01;
    assert_near(corner(LeftHand, 0), rest[LeftHand as usize].unwrap().w_axis.truncate());
    assert!((size(LeftUpperArm, 1) - 3.0).abs() < 0.01, "three times as long");
    assert!((size(LeftUpperArm, 2) - 2.0).abs() < 0.01, "and as thick as everything else");
    assert!((size(Head, 1) - 2.0).abs() < 0.01);
}

#[test]
fn tails_keep_their_shape_on_stretched_limbs() {
    let avatar = avatar(Manifest::default());
    // A character twice as tall whose chest sits right above the hips.
    let mut rest =
        rest_pose(&avatar.model).map(|bone| bone.map(|bone| Mat4 { w_axis: (bone.w_axis.truncate() * 2.0).extend(1.0), ..bone }));
    rest[Chest as usize].as_mut().unwrap().w_axis.y = 2.1;
    let mut rig = Rig::new(Basis::ENGINE, &rest);
    rig.follow_joints = true;
    let mut instance = Instance::new(avatar.clone(), Arc::new(rig));
    let mut pose = filled(&rest);
    let turn = Quat::from_rotation_x(0.5);
    pose[Hips as usize] *= Mat4::from_quat(turn);
    instance.update(Some(&pose), Mat4::IDENTITY, 0.016);
    let corner = |bone: usize, corner: usize| Vec3::from(instance.vertices()[bone * 3 + corner].position);
    let hips = avatar.model.human[Hips].unwrap();
    let tail = FIGURE.len();
    assert!(corner(hips, 2).distance(corner(hips, 0)) < 0.01, "the hips are squashed");
    assert_near(corner(tail, 0), Vec3::Y * 2.0 + turn * Vec3::NEG_Z * 0.2);
    assert_near((corner(tail, 1) - corner(tail, 0)) / 0.01, Vec3::X * 2.0);
    assert_near((corner(tail, 2) - corner(tail, 0)) / 0.01, turn * Vec3::Y * 2.0);
}

#[test]
fn arms_line_up_when_rest_poses_differ() {
    let avatar = avatar(Manifest::default());
    // The game rests with hanging arms and has no elbows, like a blocky character.
    let mut rest = rest_pose(&avatar.model);
    for bone in [LeftLowerArm, LeftHand, RightLowerArm, RightHand, LeftLowerLeg] {
        rest[bone as usize] = None;
    }
    let mut instance = Instance::new(avatar, Arc::new(Rig::new(Basis::ENGINE, &rest)));
    instance.update(Some(&filled(&rest)), Mat4::IDENTITY, 0.016);
    let shoulder = vertex(&instance, LeftUpperArm);
    assert_near(vertex(&instance, LeftLowerArm), shoulder - Vec3::Y * 0.3);
    assert!(vertex(&instance, LeftHand).z > shoulder.z, "the elbow bends forward");
}

#[test]
fn legs_line_up_and_stay_on_the_ground() {
    let avatar = avatar(Manifest::default());
    let straight = rest_pose(&avatar.model);
    let mut apart = straight;
    for (upper, lower, side) in [(LeftUpperLeg, LeftLowerLeg, 0.3), (RightUpperLeg, RightLowerLeg, -0.3)] {
        let hip = straight[upper as usize].unwrap().w_axis;
        apart[lower as usize].as_mut().unwrap().w_axis = hip + Vec3::new(side, -0.4, 0.0).extend(0.0);
    }
    let stand = |rest| Instance::new(avatar.clone(), Arc::new(Rig::new(Basis::ENGINE, rest)));
    let mut instance = stand(&apart);
    instance.update(Some(&filled(&apart)), Mat4::IDENTITY, 0.016);
    assert_near(vertex(&instance, LeftLowerLeg), Vec3::new(0.4, 0.5, 0.0));
    assert_near(vertex(&instance, RightLowerLeg), Vec3::new(-0.4, 0.5, 0.0));

    let walk = |rest| {
        let mut instance = stand(rest);
        instance.stance = Stance { speed: 2.0, airborne: false };
        instance.update(None, Mat4::IDENTITY, 0.1);
        instance
    };
    for (one, other) in walk(&apart).vertices().iter().zip(walk(&straight).vertices()) {
        assert_near(one.position.into(), other.position.into());
    }
}

#[test]
fn walks_by_itself_without_a_pose() {
    let avatar = avatar(Manifest::default());
    let mut instance = Instance::new(avatar.clone(), Arc::new(Rig::new(Basis::ENGINE, &rest_pose(&avatar.model))));
    let mut knee = |stance: Stance| {
        instance.stance = stance;
        let steps = (0..120).map(|_| {
            instance.update(None, Mat4::IDENTITY, 1.0 / 60.0);
            vertex(&instance, LeftLowerLeg).z
        });
        steps.skip(60).fold((f32::MAX, f32::MIN), |(least, most), z| (least.min(z), most.max(z)))
    };
    let (least, most) = knee(Stance { speed: 1.4, airborne: false });
    assert!(least < -0.1 && most > 0.1, "the knee swings back and forth, not {least} to {most}");
    let (least, most) = knee(Stance::default());
    assert!(most - least < 0.01, "standing keeps the legs still");
    let shoulder = vertex(&instance, LeftUpperArm);
    assert!(vertex(&instance, LeftLowerArm).y < shoulder.y - 0.25, "the arms hang");
}

#[test]
fn views_leave_out_the_head_and_the_body() {
    let avatar = avatar(Manifest::default());
    let rig = Arc::new(Rig::new(Basis::ENGINE, &rest_pose(&avatar.model)));
    let instance = Instance::new(avatar.clone(), rig);
    let count = |view: u32| instance.draws().iter().filter(|draw| draw.views & view != 0).count();
    assert_eq!(count(view::FULL), avatar.model.parts.len());
    assert_eq!(count(view::HEADLESS), avatar.model.parts.len() - 1);
    assert_eq!(count(view::ARMS), 6);
    assert_eq!(count(view::LEFT_ARM), 3);
}

#[test]
fn looks_change_parts_materials_and_shapes() {
    let look = |json: serde_json::Value| -> Look { serde_json::from_value(json).unwrap() };
    let mut manifest = Manifest::default();
    let tail = look(serde_json::json!({ "show": ["tail"], "materials": { "day": "night" } }));
    manifest.toggles.insert("Tail".into(), Toggle { on: false, look: tail });
    let ouch = look(serde_json::json!({ "shapes": { "ouch": 1.0 } }));
    let ouch = Reaction { on: Trigger::Damaged, tier: Some(Tier::Big), seconds: 0.5, play: vec!["ouch.ogg".into()], look: ouch };
    manifest.reactions.insert("ouch".into(), ouch);

    let avatar = avatar(manifest);
    let rest = rest_pose(&avatar.model);
    let mut instance = Instance::new(avatar.clone(), Arc::new(Rig::new(Basis::ENGINE, &rest)));
    let parts = avatar.model.parts.len();
    assert_eq!(instance.draws().len(), parts - 1);
    let look = instance.look();
    instance.set_toggle(0, true);
    assert_eq!(instance.draws().len(), parts);
    assert!(instance.draws().iter().all(|draw| draw.material == 1));
    assert_ne!(instance.look(), look);

    assert!(instance.trigger(Trigger::Damaged, 0.1).is_empty());
    assert_eq!(instance.trigger(Trigger::Damaged, 0.5), ["ouch.ogg"]);
    let mut run = |seconds: f32| {
        (0..(seconds * 60.0) as u32).for_each(|_| instance.update(Some(&filled(&rest)), Mat4::IDENTITY, 1.0 / 60.0));
        vertex(&instance, Hips).y
    };
    assert!((run(0.4) - 2.0).abs() < 0.01);
    assert!((run(1.0) - 1.0).abs() < 0.01);
}

#[test]
fn the_mouth_follows_the_voice() {
    let mut avatar = Arc::into_inner(avatar(Manifest::default())).unwrap();
    avatar.model.shapes[0].name = "aa".into();
    let rest = rest_pose(&avatar.model);
    let mut instance = Instance::new(Arc::new(avatar), Arc::new(Rig::new(Basis::ENGINE, &rest)));
    // The shape moves a vertex of the hips up by one metre.
    let mut speak = |loudness: f32| {
        instance.speech = loudness;
        (0..60).for_each(|_| instance.update(Some(&filled(&rest)), Mat4::IDENTITY, 1.0 / 60.0));
        vertex(&instance, Hips).y - 1.0
    };
    for (loudness, open) in [(0.0, 0.0), (0.5, 0.5), (3.0, 1.0), (0.0, 0.0)] {
        assert!((speak(loudness) - open).abs() < 0.01, "at {loudness}");
    }
}

#[test]
fn tail_lags_behind_and_settles() {
    let avatar = avatar(Manifest::default());
    let rest = rest_pose(&avatar.model);
    let mut instance = Instance::new(avatar, Arc::new(Rig::new(Basis::ENGINE, &rest)));
    let pose = filled(&rest);
    let tail = |instance: &Instance| Vec3::from(instance.vertices()[FIGURE.len() * 3 + 1].position).z;
    instance.update(Some(&pose), Mat4::IDENTITY, 0.016);
    let still = tail(&instance);
    for i in 1..=10 {
        instance.update(Some(&pose), Mat4::from_translation(Vec3::X * 0.1 * i as f32), 1.0 / 60.0);
    }
    assert!((tail(&instance) - still).abs() > 1e-3, "the tail swings while the character moves");
    for _ in 0..240 {
        instance.update(Some(&pose), Mat4::from_translation(Vec3::X), 1.0 / 60.0);
    }
    assert!((tail(&instance) - still).abs() < 1e-3, "the tail comes to rest");
}

#[test]
fn an_edited_avatar_carries_on() {
    let manifest = |json: serde_json::Value| -> Manifest { serde_json::from_value(json).unwrap() };
    let before = avatar(manifest(serde_json::json!({ "toggles": { "Tail": { "hide": ["tail"] } } })));
    let after = avatar(manifest(serde_json::json!({ "toggles": { "New": {}, "Tail": { "hide": ["tail", "head"] } } })));
    let parts = before.model.parts.len();
    let rig = Arc::new(Rig::new(Basis::ENGINE, &rest_pose(&before.model)));
    let mut instance = Instance::new(before, rig);
    instance.set_toggle(0, true);
    instance.change(after.clone());
    assert_eq!(instance.toggles(), [false, true]);
    assert_eq!(instance.draws().len(), parts - 2);

    let undressed: Look = serde_json::from_value(serde_json::json!({ "hide": ["chest"] })).unwrap();
    instance.hold(Change::resolve(&undressed, &after.model, |_, _, error| panic!("{error}")));
    assert_eq!(instance.draws().len(), parts - 3);
    instance.hold(Change::default());
    assert_eq!(instance.draws().len(), parts - 2);
}
