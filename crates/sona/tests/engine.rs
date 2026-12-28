//! Drives a stick figure through the engine and checks where its bones and triangles end up.

use std::sync::Arc;

use HumanBone::*;
use glam::{Mat3, Mat4, Quat, Vec2, Vec3};
use sona::instance::view;
use sona::manifest::{Look, Manifest, Reaction, Tier, Toggle, Trigger};
use sona::metal;
use sona::model::*;
use sona::paint::Wanted;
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
    figure_below(&[])
}

/// The same figure as exporters write it, with its hips below other bones.
fn figure_below(holders: &[&str]) -> Model {
    let mut model = Model::default();
    let mut add = |name: &str, parent: Option<usize>, position: [f32; 3]| {
        let local = Transform { position: position.into(), rotation: Quat::IDENTITY, scale: Vec3::ONE };
        model.bones.push(Bone { name: name.into(), parent, local, rest: Mat4::IDENTITY });
        model.bones.len() - 1
    };
    let mut human = HumanMap::default();
    let holder = holders.iter().fold(None, |above, name| Some(add(name, above, [0.0; 3])));
    for (bone, parent, position) in FIGURE {
        human[bone] = Some(add(bone.name(), parent.map_or(holder, |parent| human[parent]), position));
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
    let joint = Joint::from_vrm(tail, Vec3::NEG_Z * 0.3, 0.3, 1.0, 0.4, Vec3::ZERO);
    model.springs = vec![Spring { joints: vec![joint], colliders: Vec::new(), calm: 0.0, follow: 0.0 }];
    model
}

/// For avatars that want no pictures.
fn plain(_: Wanted) -> sona::Result<Image> {
    panic!("nobody asked for a picture")
}

fn avatar(manifest: Manifest) -> Arc<Avatar> {
    Arc::new(Avatar::assemble(manifest, &Package::default(), |_| Ok(figure()), plain).unwrap().0)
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
fn eyes_stay_in_their_own_face() {
    let mut own = figure();
    let local = Transform { position: Vec3::new(0.05, 0.1, 0.1), rotation: Quat::IDENTITY, scale: Vec3::ONE };
    own.bones.push(Bone { name: "eye".into(), parent: own.human[Head], local, rest: Mat4::IDENTITY });
    let eye = own.bones.len() - 1;
    own.human[LeftEye] = Some(eye);
    own.update_rest();
    let avatar = Arc::new(Avatar::assemble(Manifest::default(), &Package::default(), |_| Ok(own.clone()), plain).unwrap().0);
    let mut rest = rest_pose(&avatar.model);
    rest[LeftEye as usize].as_mut().unwrap().w_axis += Vec3::new(0.0, -0.05, 0.08).extend(0.0);
    let mut rig = Rig::new(Basis::ENGINE, &rest);
    rig.follow_joints = true;
    let mut instance = Instance::new(avatar.clone(), Arc::new(rig));
    instance.update(Some(&filled(&rest)), Mat4::IDENTITY, 0.016);
    let place = instance.bone(LeftEye).unwrap().w_axis.truncate();
    assert_near(place, avatar.model.bones[eye].rest.w_axis.truncate());
}

#[test]
fn hands_are_as_large_as_the_games() {
    let mut own = figure();
    let hand = own.human[LeftHand].unwrap();
    let local = Transform { position: Vec3::X * 0.1, rotation: Quat::IDENTITY, scale: Vec3::ONE };
    own.bones.push(Bone { name: "knuckle".into(), parent: Some(hand), local, rest: Mat4::IDENTITY });
    own.human[LeftMiddleProximal] = Some(own.bones.len() - 1);
    own.update_rest();
    let avatar = Arc::new(Avatar::assemble(Manifest::default(), &Package::default(), |_| Ok(own.clone()), plain).unwrap().0);
    for (palm, thick) in [(0.13, 1.3), (0.3, 1.5)] {
        let mut rest = rest_pose(&avatar.model);
        rest[LeftMiddleProximal as usize].as_mut().unwrap().w_axis.x += palm - 0.1;
        let mut rig = Rig::new(Basis::ENGINE, &rest);
        rig.follow_joints = true;
        let mut instance = Instance::new(avatar.clone(), Arc::new(rig));
        instance.update(Some(&filled(&rest)), Mat4::IDENTITY, 0.016);
        let corner = |corner: usize| Vec3::from(instance.vertices()[hand * 3 + corner].position);
        let [long, wide] = [1, 2].map(|axis| corner(axis).distance(corner(0)) / 0.01);
        assert!((long - palm * 10.0).abs() < 0.01, "the palm of {palm} m reaches the knuckles, but it is {long} times as long");
        assert!((wide - thick).abs() < 0.01, "{wide} times as wide");
    }
}

#[test]
fn paws_keep_their_shape_on_human_hands() {
    let mut own = figure();
    let mut add = |bone: HumanBone, parent: HumanBone, place: [f32; 3]| {
        let local = Transform { position: place.into(), rotation: Quat::IDENTITY, scale: Vec3::ONE };
        own.bones.push(Bone { name: bone.name().into(), parent: own.human[parent], local, rest: Mat4::IDENTITY });
        own.human[bone] = Some(own.bones.len() - 1);
    };
    for (knuckle, middle, side) in [
        (LeftIndexProximal, LeftIndexIntermediate, 0.05),
        (LeftMiddleProximal, LeftMiddleIntermediate, 0.0),
        (LeftLittleProximal, LeftLittleIntermediate, -0.05),
    ] {
        add(knuckle, LeftHand, [0.1, 0.0, side]);
        add(middle, knuckle, [0.1, 0.0, 0.0]);
    }
    own.update_rest();
    let avatar = Arc::new(Avatar::assemble(Manifest::default(), &Package::default(), |_| Ok(own.clone()), plain).unwrap().0);
    // The game's hand is half as long, narrow, and lies on its side.
    let mut rest = rest_pose(&avatar.model);
    let wrist = rest[LeftHand as usize].unwrap().w_axis.truncate();
    for bone in [
        LeftIndexProximal,
        LeftIndexIntermediate,
        LeftMiddleProximal,
        LeftMiddleIntermediate,
        LeftLittleProximal,
        LeftLittleIntermediate,
    ] {
        let place = &mut rest[bone as usize].as_mut().unwrap().w_axis;
        let way = place.truncate() - wrist;
        *place = (wrist + Vec3::new(way.x * 0.7, way.z * 0.1, 0.0)).extend(1.0);
    }
    let mut rig = Rig::new(Basis::ENGINE, &rest);
    (rig.follow_joints, rig.own_hands) = (true, true);
    let mut instance = Instance::new(avatar.clone(), Arc::new(rig));
    instance.update(Some(&filled(&rest)), Mat4::IDENTITY, 0.016);
    let place = |bone: HumanBone| instance.bone(bone).unwrap().w_axis.truncate() - wrist;
    assert_near(place(LeftHand), Vec3::ZERO);
    assert_near(place(LeftMiddleIntermediate), Vec3::X * 0.14);
    assert_near(place(LeftIndexProximal), Vec3::new(0.07, 0.035, 0.0));
    assert_near(place(LeftLittleProximal), Vec3::new(0.07, -0.035, 0.0));

    // A finger bends as far as the game's.
    let mut pose = filled(&rest);
    pose[LeftMiddleProximal as usize] *= Mat4::from_rotation_y(1.0);
    instance.update(Some(&pose), Mat4::IDENTITY, 0.016);
    let place = |bone: HumanBone| instance.bone(bone).unwrap().w_axis.truncate() - wrist;
    assert_near(place(LeftMiddleIntermediate) - place(LeftMiddleProximal), Quat::from_rotation_y(1.0) * Vec3::X * 0.07);
}

#[test]
fn forearms_turn_along_with_the_hands() {
    let avatar = avatar(Manifest::default());
    let rest = rest_pose(&avatar.model);
    let mut instance = Instance::new(avatar.clone(), Arc::new(Rig::new(Basis::ENGINE, &rest)));
    for (turn, bend) in [(1.5, 0.0), (-1.5, 0.7), (0.0, 0.7)] {
        let mut pose = filled(&rest);
        // The arm points along X.
        pose[LeftHand as usize] *= Mat4::from_quat(Quat::from_rotation_z(bend) * Quat::from_rotation_x(turn));
        instance.update(Some(&pose), Mat4::IDENTITY, 0.016);
        let arm = avatar.model.human[LeftLowerArm].unwrap() * 3;
        let [from, to] = [0, 2].map(|corner| Vec3::from(instance.vertices()[arm + corner].position));
        assert_near((to - from) / 0.01, Quat::from_rotation_x(turn / 2.0) * Vec3::Y);
    }
}

/// Adds a small triangle that hangs on a bone.
fn stick_on(model: &mut Model, name: &str, bone: HumanBone, place: [f32; 3]) {
    let joint = model.human[bone].unwrap() as u16;
    let (vertex, start) = (model.vertices.len() as u32, model.indices.len() as u32);
    for corner in [Vec3::ZERO, Vec3::X * 0.01, Vec3::Y * 0.01] {
        let position = Vec3::from(place) + corner;
        model.vertices.push(SkinVertex { position, joints: [joint, 0, 0, 0], ..model.vertices[0] });
    }
    model.indices.extend(vertex..vertex + 3);
    model.parts.push(Part::new(name, 0, start..start + 3));
}

#[test]
fn a_muzzle_is_seen_from_above() {
    let mut model = figure();
    for (eye, side) in [(LeftEye, 0.05), (RightEye, -0.05)] {
        let local = Transform { position: Vec3::new(side, 0.15, 0.0), rotation: Quat::IDENTITY, scale: Vec3::ONE };
        model.bones.push(Bone { name: eye.name().into(), parent: model.human[Head], local, rest: Mat4::IDENTITY });
        model.human[eye] = Some(model.bones.len() - 1);
    }
    model.update_rest();
    stick_on(&mut model, "face", Head, [0.0, 1.78, 0.1]);
    stick_on(&mut model, "chin", Head, [0.0, 1.5, 0.05]);
    stick_on(&mut model, "ear", Head, [0.1, 1.95, 0.0]);
    let dressed = |model: &Model| {
        let avatar = Avatar::assemble(Manifest::default(), &Package::default(), |_| Ok(model.clone()), plain).unwrap().0;
        let rig = Rig::new(Basis::ENGINE, &rest_pose(&avatar.model));
        Instance::new(Arc::new(avatar), Arc::new(rig))
    };
    assert!(dressed(&model).muzzle().is_none(), "the face is flat");

    stick_on(&mut model, "nose", Head, [0.0, 1.68, 0.28]);
    let instance = dressed(&model);
    let nose = instance.avatar().model.parts.iter().find(|part| part.name == "nose").unwrap().range();
    let seen: Vec<usize> =
        instance.draws().iter().filter(|draw| draw.views & view::MUZZLE != 0).map(|draw| draw.first_index as usize).collect();
    assert_eq!(seen, [nose.start]);
    let (eyes, dip) = instance.muzzle().unwrap();
    let eyes = eyes + Vec3::Y * 1.6;
    assert!(eyes.z > 0.1 && eyes.z < 0.28 && dip > 0.6, "in front of the face, and high above the nose: {eyes}, {dip}");
    let tip = Vec3::new(0.0, 1.69, 0.28) - eyes;
    assert!((-tip.y).atan2(tip.z) >= dip - 1e-3);
}

#[test]
fn a_scarf_is_not_in_the_way_of_other_eyes() {
    let mut model = figure();
    // Around the neck, on the belly, and a wing far behind.
    for (name, place) in [("scarf", [0.0, 1.6, 0.1]), ("badge", [0.0, 1.25, 0.1]), ("wing", [0.5, 1.6, -0.5])] {
        stick_on(&mut model, name, Chest, place);
    }
    let avatar = Arc::new(Avatar::assemble(Manifest::default(), &Package::default(), |_| Ok(model.clone()), plain).unwrap().0);
    let instance = Instance::new(avatar.clone(), Arc::new(Rig::new(Basis::ENGINE, &rest_pose(&avatar.model))));
    let hidden = |view: u32| {
        let shown = |part: &Part| {
            instance.draws().iter().any(|draw| draw.views & view != 0 && part.range().contains(&(draw.first_index as usize)))
        };
        avatar.model.parts.iter().filter(|part| !shown(part)).map(|part| part.name.as_str()).collect::<Vec<_>>()
    };
    assert_eq!((hidden(view::FULL), hidden(view::HEADLESS), hidden(view::OPEN)), (vec![], vec!["head"], vec!["head", "scarf"]));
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
fn what_holds_the_hips_is_no_tail() {
    let mut model = figure_below(&["Avatar", "Armature"]);
    let tail = model.bones.len() - 1;
    model.bones[tail].local.position.z = -0.5;
    model.update_rest();
    assert_eq!(model.tail().iter().map(|(bone, ..)| *bone).collect::<Vec<_>>(), [tail]);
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
        instance.stance = Stance { speed: 2.0, ..Stance::default() };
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
    let (least, most) = knee(Stance { speed: 1.4, ..Stance::default() });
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
    manifest.toggles.insert("Tail".into(), Toggle { look: tail, ..Toggle::default() });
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
fn only_what_moves_the_eyelids_stops_the_blinking() {
    let mut avatar = Arc::into_inner(avatar(Manifest::default())).unwrap();
    let shape = |name: &str, vertex: u32| Shape {
        name: name.into(),
        deltas: vec![Delta { vertex, position: Vec3::Y, normal: Vec3::ZERO }],
    };
    avatar.model.shapes = vec![shape("blink", 0), shape("coat", 3), shape("angry", 0)];
    let (avatar, rest) = (Arc::new(avatar), rest_pose(&figure()));
    let blinks = |worn: &str| {
        let mut instance = Instance::new(avatar.clone(), Arc::new(Rig::new(Basis::ENGINE, &rest)));
        let look: Look = serde_json::from_value(serde_json::json!({ "shapes": { worn: 0.5 } })).unwrap();
        instance.hold(Change::resolve(&look, &avatar.model, |_, _, error| panic!("{error}")));
        let mut most = 0.0f32;
        for _ in 0..600 {
            instance.update(Some(&filled(&rest)), Mat4::IDENTITY, 1.0 / 60.0);
            most = most.max(vertex(&instance, Hips).y - 1.0);
        }
        most > 0.8
    };
    assert!(blinks("coat") && !blinks("angry"));
}

#[test]
fn one_toggle_of_a_group_is_on() {
    let group = |name: &str| serde_json::json!({ "group": name });
    let toggles = serde_json::json!({ "Coat": {}, "Smile": group("Face"), "Cry": group("Face"), "Hat": group("Head") });
    let manifest = Manifest::read(&serde_json::json!({ "toggles": toggles })).unwrap();
    let switched = |name, on| manifest.switched(name, on).collect::<Vec<_>>();
    assert_eq!(switched("Cry", true), [("Smile", false), ("Cry", true)]);
    assert_eq!(switched("Cry", false), [("Cry", false)]);
    assert_eq!(switched("Coat", true), [("Coat", true)]);
    assert_eq!(switched("Gone", true), []);
}

#[test]
fn an_angry_face_takes_the_place_of_a_smile() {
    use serde_json::json;
    let looks = |group: &str| {
        let toggles = json!({ "Smile": { "shapes": { "smile": 1 }, "group": group }, "Coat": { "shapes": { "coat": 1 } } });
        let anger = json!({ "on": "attacking", "seconds": 0.5, "shapes": { "angry": 1 }, "group": group });
        let manifest = Manifest::read(&json!({ "toggles": toggles, "reactions": { "Anger": anger } })).unwrap();
        let mut model = figure();
        model.shapes = (0..3)
            .zip(["smile", "angry", "coat"])
            .map(|(i, name)| Shape {
                name: name.into(),
                deltas: vec![Delta { vertex: i * 3, position: Vec3::Y, normal: Vec3::ZERO }],
            })
            .collect();
        let avatar = Arc::new(Avatar::assemble(manifest, &Package::default(), |_| Ok(model.clone()), plain).unwrap().0);
        let rest = rest_pose(&avatar.model);
        let mut instance = Instance::new(avatar, Arc::new(Rig::new(Basis::ENGINE, &rest)));
        (0..2).for_each(|toggle| instance.set_toggle(toggle, true));
        let still: Vec<f32> = figure().vertices.iter().map(|vertex| vertex.position.y).collect();
        let wait = |instance: &mut Instance, frames: usize| {
            (0..frames).for_each(|_| instance.update(Some(&filled(&rest)), Mat4::IDENTITY, 1.0 / 60.0));
            [0, 3, 6].map(|i| (instance.vertices()[i].position[1] - still[i]).round())
        };
        let before = wait(&mut instance, 60);
        instance.trigger(Trigger::Attacking, 1.0);
        [before, wait(&mut instance, 27), wait(&mut instance, 60)]
    };
    let (smile, both, angry) = ([1.0, 0.0, 1.0], [1.0, 1.0, 1.0], [0.0, 1.0, 1.0]);
    assert_eq!(looks("Face"), [smile, angry, smile], "the coat stays on");
    assert_eq!(looks(""), [smile, both, smile]);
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

/// Which way the tail points while the character does what `path` says, after every frame.
fn tail_on_the_way(manifest: Manifest, frames: impl IntoIterator<Item = f32>, path: impl Fn(f32) -> Mat4) -> Vec<Vec3> {
    let avatar = avatar(manifest);
    let rest = rest_pose(&avatar.model);
    let mut instance = Instance::new(avatar, Arc::new(Rig::new(Basis::ENGINE, &rest)));
    let mut time = 0.0;
    let mut step = |dt: f32| {
        time += dt;
        instance.update(Some(&filled(&rest)), path(time), dt);
        path(time).transform_vector3(instance.bones()[FIGURE.len()].transform_vector3(Vec3::NEG_Z))
    };
    frames.into_iter().map(&mut step).collect()
}

fn frames(rate: f32, seconds: f32) -> impl Iterator<Item = f32> {
    (0..(rate * seconds) as u32).map(move |_| 1.0 / rate)
}

/// The manifest of a tail with these physics.
fn tail(settings: serde_json::Value) -> Manifest {
    let mut manifest = serde_json::json!({ "springs": { "Tail": { "bone": "tail", "end": [0, 0, -0.3], "calm": 0 } } });
    sona::manifest::merge(&mut manifest, &settings);
    Manifest::read(&manifest).unwrap()
}

#[test]
fn a_steady_walk_does_not_shake_the_tail() {
    let walk = |time: f32| Mat4::from_translation(Vec3::X * 3.0 * time);
    let uneven = [0.0162, 0.0171, 0.0166, 0.0168].into_iter().cycle().take(300);
    let rates = [30.0, 60.0, 75.0, 144.0, 240.0].map(|rate| frames(rate, 5.0).collect::<Vec<_>>());
    for steps in rates.into_iter().chain([uneven.collect()]) {
        let tail = tail_on_the_way(Manifest::default(), steps.iter().copied(), walk);
        let last = &tail[tail.len() / 2..];
        assert!(last[0].angle_between(Vec3::NEG_Z) > 0.1, "the tail lags behind");
        let shake = last.windows(2).map(|pair| pair[0].angle_between(pair[1])).fold(0.0, f32::max);
        assert!(shake < 0.002, "the tail jumps by {shake} at {} seconds a frame", steps[0]);
    }
}

#[test]
fn another_view_of_a_moment_leaves_the_tail_alone() {
    let avatar = avatar(Manifest::default());
    let rest = rest_pose(&avatar.model);
    let rig = Arc::new(Rig::new(Basis::ENGINE, &rest));
    let [mut once, mut twice] = [0; 2].map(|_| Instance::new(avatar.clone(), rig.clone()));
    let pose = filled(&rest);
    let elsewhere = pose.map(|bone| Mat4::from_rotation_y(0.5) * bone);
    for frame in 0..60 {
        let root = Mat4::from_translation(Vec3::X * frame as f32 * 0.05);
        once.update(Some(&pose), root, 0.011);
        twice.update(Some(&pose), root, 0.011);
        assert_eq!(once.bones(), twice.bones());
        twice.update(Some(&elsewhere), root, 0.0);
        assert_ne!(once.bones(), twice.bones());
    }
}

#[test]
fn a_tail_swings_the_same_at_every_frame_rate() {
    let turn = |time: f32| Mat4::from_rotation_y((time * 4.0).sin());
    let [slow, quick] = [60.0, 240.0].map(|rate| tail_on_the_way(Manifest::default(), frames(rate, 3.0), turn));
    for (i, tail) in slow.iter().enumerate().skip(10) {
        let apart = tail.angle_between(quick[i * 4 + 3]);
        assert!(apart < 0.03, "{apart} apart after {i} frames");
    }
}

#[test]
fn physics_of_the_author_replace_those_of_the_model() {
    use serde_json::json;
    let own = |settings| avatar(tail(json!({ "springs": { "Tail": settings } })));
    let spring = &own(json!({ "stiffness": 0.3, "colliders": [] })).model.springs;
    assert_eq!((spring.len(), spring[0].joints.len(), spring[0].joints[0].pull), (1, 1, 0.3));

    let hang = |settings| {
        let manifest = tail(json!({ "springs": { "Tail": settings }, "colliders": { "Floor": {
            "bone": "hips", "shape": "plane", "position": [0, -0.1, 0]
        } } }));
        let tail = tail_on_the_way(manifest, frames(60.0, 4.0), |_| Mat4::IDENTITY);
        tail.last().unwrap().angle_between(Vec3::NEG_Z).to_degrees()
    };
    let near = |angle: f32, wanted: f32| assert!((angle - wanted).abs() < 0.5, "{angle} is not {wanted}");
    near(hang(json!({ "stiffness": 0.2, "gravity": 0.2 })), 45.0);
    near(hang(json!({ "stiffness": 0.2, "gravity": 0.2, "falloff": 1 })), 0.0);
    near(hang(json!({ "stiffness": 0.2, "gravity": 0.2, "limit": { "angle": 20 } })), 20.0);
    near(hang(json!({ "stiffness": 0.2, "gravity": 0.2, "limit": { "shape": "hinge", "rotation": [0, 90, 0] } })), 0.0);
    // The floor is 10 cm below the joint and the tail 30 cm long. A joint gives in a little.
    let on_floor = hang(json!({ "stiffness": 0.2, "gravity": 0.2, "radius": 0, "colliders": ["Floor"] }));
    assert!((19.4..24.0).contains(&on_floor), "{on_floor}");

    let walk = |time: f32| Mat4::from_translation(Vec3::X * 3.0 * time);
    let lag = |calm: f32| {
        let manifest = tail(json!({ "springs": { "Tail": { "calm": calm } } }));
        tail_on_the_way(manifest, frames(60.0, 3.0), walk).last().unwrap().angle_between(Vec3::NEG_Z)
    };
    assert!(lag(1.0) < 1e-3 && lag(0.7) > 0.05 && lag(0.0) > 2.0 * lag(0.7), "{} {} {}", lag(1.0), lag(0.7), lag(0.0));
}

#[test]
fn numbers_change_along_a_chain() {
    let along: sona::manifest::Along = serde_json::from_value(serde_json::json!([1, 0.5, 0])).unwrap();
    assert_eq!([-1.0, 0.0, 0.25, 0.5, 1.0, 2.0].map(|place| along.at(place)), [1.0, 1.0, 0.75, 0.5, 0.0, 0.0]);
    assert_eq!(sona::manifest::Along::from(0.3).at(0.7), 0.3);
}

#[test]
fn a_charm_on_a_skirt_counts_to_its_length() {
    let mut model = figure();
    for (name, parent) in [("skirt", "hips"), ("fold", "skirt"), ("hem", "fold"), ("charm", "fold"), ("key", "charm")] {
        let parent = model.bones.iter().position(|bone| bone.name == parent);
        let local = Transform { position: Vec3::NEG_Y * 0.1, rotation: Quat::IDENTITY, scale: Vec3::ONE };
        model.bones.push(Bone { name: name.into(), parent, local, rest: Mat4::IDENTITY });
    }
    model.update_rest();
    // Only the last of its bones is turned to one side.
    let limit = serde_json::json!({ "shape": "hinge", "rotation": [[0, 0, 0, 45], 0, 0] });
    let manifest = |springs| Manifest::read(&serde_json::json!({ "springs": springs })).unwrap();
    let joints = |springs| {
        let avatar = Avatar::assemble(manifest(springs), &Package::default(), |_| Ok(model.clone()), plain).unwrap().0;
        let joints = avatar.model.springs.iter().find(|spring| spring.joints.len() == 3).unwrap().joints.iter();
        let turn = |limit: sona::model::Limit| (limit.axes * Vec3::Y).angle_between(Vec3::NEG_Y).to_degrees().round();
        joints.map(|joint| (model.bones[joint.bone].name.as_str(), joint.limit.map(turn))).collect::<Vec<_>>()
    };
    let skirt = serde_json::json!({ "bone": "skirt", "fork": "still", "limit": limit });
    let alone = joints(serde_json::json!({ "Skirt": { "bone": "skirt", "limit": limit, "skip": ["charm"] } }));
    assert_eq!(alone, [("skirt", Some(0.0)), ("fold", Some(0.0)), ("hem", Some(45.0))]);
    // The charm swings on its own, but it is longer than the hem, and the fold that carries both keeps still.
    let with_charm = joints(serde_json::json!({ "Skirt": skirt, "Charm": { "bone": "charm" } }));
    assert_eq!(with_charm, [("skirt", Some(0.0)), ("fold", None), ("hem", Some(0.0))]);
}

#[test]
fn players_decide_how_much_a_tail_swings() {
    let avatar = avatar(Manifest::default());
    let rest = rest_pose(&avatar.model);
    let rig = Arc::new(Rig::new(Basis::ENGINE, &rest));
    let [still, half, full] = [0.0, 0.5, 1.0].map(|swing| {
        let mut instance = Instance::new(avatar.clone(), rig.clone());
        instance.swing = swing;
        instance.update(Some(&filled(&rest)), Mat4::IDENTITY, 0.0);
        (0..3).for_each(|_| instance.update(Some(&filled(&rest)), Mat4::from_translation(Vec3::X * 0.2), 1.0 / 60.0));
        let forward = instance.bones()[FIGURE.len()].z_axis.truncate();
        forward.angle_between(Vec3::Z)
    });
    assert!(still < 1e-3 && full > 0.2, "{still} and {full}");
    assert!((half - full / 2.0).abs() < 1e-3, "{half} is not half of {full}");
}

#[test]
fn a_larger_head_leaves_the_body_alone() {
    let avatar = avatar(Manifest::default());
    let rest = rest_pose(&avatar.model);
    let mut instance = Instance::new(avatar, Arc::new(Rig::new(Basis::ENGINE, &rest)));
    instance.head = 1.5;
    instance.update(Some(&filled(&rest)), Mat4::IDENTITY, 0.0);
    assert_near(instance.eyes().unwrap(), Vec3::new(0.005, 0.005, 0.0));
    let head = instance.avatar().model.human[Head].unwrap();
    let corner =
        |bone: usize| Vec3::from(instance.vertices()[bone * 3 + 1].position) - Vec3::from(instance.vertices()[bone * 3].position);
    assert_near(vertex(&instance, Head), Vec3::Y * 1.6);
    assert_near(corner(head), Vec3::X * 0.015);
    assert_near(corner(instance.avatar().model.human[Chest].unwrap()), Vec3::X * 0.01);
}

#[test]
fn authors_say_which_bone_is_which() {
    let assemble = |bones: serde_json::Value| {
        let manifest = serde_json::from_value(serde_json::json!({ "bones": bones })).unwrap();
        Avatar::assemble(manifest, &Package::default(), |_| Ok(figure()), plain).unwrap()
    };
    let (avatar, problems) = assemble(serde_json::json!({ "head": "tail", "leftHand": "" }));
    assert!(problems.is_empty());
    assert_eq!(avatar.model.human[Head], avatar.model.bone("tail"));
    assert_eq!(avatar.model.human[LeftHand], None);

    // The bone of the hips becomes the chest, so nothing else is the hips.
    let (avatar, _) = assemble(serde_json::json!({ "chest": "hips" }));
    assert_eq!((avatar.model.human[Chest], avatar.model.human[Hips]), (Some(0), None));

    let (_, problems) = assemble(serde_json::json!({ "head": "nose", "nose": "head" }));
    let places: Vec<String> = problems.iter().map(|problem| problem.at.join(".")).collect();
    assert_eq!(places, ["model.bones.head", "bones.nose"]);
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

#[test]
fn hidden_parts_wait_for_a_look() {
    let manifest = serde_json::json!({
        "parts": { "head": { "hidden": true }, "hips": { "hidden": true }, "chest": {} },
        "toggles": { "Head": { "show": ["head"] } },
    });
    let avatar = avatar(serde_json::from_value(manifest).unwrap());
    let mut instance = Instance::new(avatar.clone(), Arc::new(Rig::new(Basis::ENGINE, &rest_pose(&avatar.model))));
    let all = avatar.model.parts.len();
    assert_eq!(instance.draws().len(), all - 2);
    instance.set_toggle(0, true);
    assert_eq!(instance.draws().len(), all - 1);
}

#[test]
fn materials_look_as_their_author_says() {
    let mut model = figure();
    let image = |color: [u8; 4]| Image::new(1, 1, color.to_vec());
    model.images = vec![image([255, 0, 0, 255]), image([9, 9, 9, 255])];
    (model.materials[0].texture, model.materials[1].texture) = (Some(0), Some(0));
    let made = std::cell::Cell::new(0);
    let assemble = |manifest: serde_json::Value| {
        let picture = |wanted: Wanted| match wanted {
            Wanted::File("new.png") => Ok(image([0, 0, 200, 255])),
            Wanted::File(path) => Err(sona::Error::MissingFile(path.to_owned())),
            Wanted::Toned(image, tone) => {
                made.set(made.get() + 1);
                Ok(tone.paint(image))
            }
        };
        Avatar::assemble(Manifest::read(&manifest).unwrap(), &Package::default(), |_| Ok(model.clone()), picture).unwrap()
    };
    let look = |material: &Material, model: &Model| model.images[material.texture.unwrap()].pixels[..3].to_vec();

    // Both turn the same picture in the same way, so there is one new one, and the old ones went.
    let tone = serde_json::json!({ "hue": 120 });
    let (avatar, problems) = assemble(serde_json::json!({ "materials": { "day": tone, "night": tone } }));
    assert!(problems.is_empty() && made.get() == 1 && avatar.model.images.len() == 1);
    assert_eq!(look(&avatar.model.materials[1], &avatar.model), [0, 255, 0]);

    let (avatar, problems) = assemble(serde_json::json!({ "materials": {
        "day": { "texture": "new.png", "brightness": 0.5, "color": "#ff8000", "glow": "#00ff00", "transparency": "blend", "opacity": 0.25,
            "shading": "unlit", "doubleSided": true },
        "night": { "transparency": "cutout", "cutoff": 0.3 },
    } }));
    let [day, night] = &avatar.model.materials[..] else { panic!("there are two") };
    assert!(problems.is_empty() && look(day, &avatar.model) == [0, 0, 100] && look(night, &avatar.model) == [255, 0, 0]);
    assert_eq!((day.color, day.emissive), ([1.0, 128.0 / 255.0, 0.0, 0.25], [0.0, 1.0, 0.0]));
    assert!(day.alpha == Alpha::Blend && day.shading == Shading::Unlit && day.double_sided);
    assert_eq!(night.alpha, Alpha::Mask { cutoff: 0.3 });

    let (avatar, problems) = assemble(serde_json::json!({
        "materials": { "day": { "color": "#00ff00" }, "chrome": { "copy": "day", "shading": "metal" }, "lost": { "copy": "noon" } },
        "toggles": { "Chrome": { "materials": { "day": "chrome" } } },
    }));
    let chrome = &avatar.model.materials[2];
    assert!(
        chrome.name == "chrome" && chrome.shading == Shading::Metal && chrome.color == [1.0; 4],
        "it begins like the model's own"
    );
    assert_eq!(avatar.toggles[0].materials, [(0, 2)]);
    assert!(problems.len() == 1 && problems[0].at == ["materials", "lost", "copy"]);

    let (_, problems) =
        assemble(serde_json::json!({ "materials": { "day": { "texture": "gone.png" }, "noon": {} }, "parts": { "horn": {} } }));
    let places: Vec<_> = problems.iter().map(|problem| problem.at.join(".")).collect();
    assert_eq!(places, ["materials.day.texture", "materials.noon", "parts.horn"]);
    let wrong = serde_json::json!({ "materials": { "day": { "color": "red" } } });
    assert!(Manifest::read(&wrong).unwrap_err().to_string().contains("no colour like"));
}

#[test]
fn metal_follows_who_looks_at_it() {
    let mut manifest = Manifest::default();
    manifest.materials.insert("night".into(), serde_json::from_value(serde_json::json!({ "shading": "metal" })).unwrap());
    let look = serde_json::from_value(serde_json::json!({ "materials": { "day": "night" } })).unwrap();
    manifest.toggles.insert("Chrome".into(), Toggle { look, ..Toggle::default() });
    let avatar = avatar(manifest);
    let (materials, images) = metal::drawn(&avatar.model);
    assert_eq!((materials[0].texture, materials[1].texture, images.len()), (None, Some(0), 1), "one more picture");

    let mut instance = Instance::new(avatar.clone(), Arc::new(Rig::new(Basis::ENGINE, &rest_pose(&avatar.model))));
    let seen_from = |instance: &mut Instance, side: f32| {
        instance.camera = Some(Mat4::from_rotation_y(side) * Mat4::from_translation(Vec3::new(0.0, 1.0, -3.0)));
        instance.update(None, Mat4::from_translation(Vec3::ZERO), 0.0);
        instance.vertices()[0].uv
    };
    assert_eq!(seen_from(&mut instance, 3.0), [0.0; 2], "only metal moves its picture");
    instance.set_toggle(0, true);
    let (front, side) = (seen_from(&mut instance, 3.1), seen_from(&mut instance, 2.4));
    assert!(Vec2::from(front).distance(side.into()) > 0.05, "{front:?} and {side:?}");
    instance.set_toggle(0, false);
    assert_eq!(seen_from(&mut instance, 2.4), [0.0; 2]);
}

#[test]
fn new_colours_cannot_fill_the_memory() {
    let mut model = figure();
    model.images = vec![Image::new(2048, 2048, vec![200; 2048 * 2048 * 4])];
    let sample = Material { texture: Some(0), ..model.materials[0].clone() };
    model.materials = (0..200).map(|i| Material { name: i.to_string(), ..sample.clone() }).collect();
    let materials: serde_json::Map<_, _> = (0..200).map(|i| (i.to_string(), serde_json::json!({ "hue": i + 1 }))).collect();
    let manifest = serde_json::from_value(serde_json::json!({ "materials": materials })).unwrap();
    let picture = |wanted: Wanted| match wanted {
        // The pixels do not matter here, only how many there are.
        Wanted::Toned(image, _) => Ok(image.clone()),
        Wanted::File(_) => unreachable!(),
    };
    let result = Avatar::assemble(manifest, &Package::default(), |_| Ok(model.clone()), picture);
    assert!(matches!(result, Err(sona::Error::TooMany { .. })));
}
