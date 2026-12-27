//! Turns one avatar into one package: meshes, materials, sounds, and an object that tells the mod what they are for.

use anyhow::{Context, Result};
use glam::{Mat4, Vec3};
use sona::look::Change;
use sona::manifest::Tier;
use sona::{Avatar, HumanBone, Package};
use sona_native::settings::Settings;

use crate::face;
use crate::fit::Fit;
use crate::game::{Game, Weapons, is_limb};
use crate::geometry::{Cut, Cutter, Piece, heaviest};
use crate::package::{Ref, Value, Writer};
use crate::skeletal::{Bone, Place, rotation, write_mesh};
use crate::{sound, surface};

pub const GAME: &str = "postal2";
/// How the game's scripts attach a head to the head bone (PersonPawn.SetupHead, AWDude).
const HEAD_BONE: HumanBone = HumanBone::Head;
const HEAD_OFFSET: Vec3 = Vec3::new(-0.8, -2.0, 0.0);
const HEAD_ROTATION: [i32; 3] = [0, -16384, 16384];
/// The game's own scale (Head.uc).
const UNITS_PER_METER: f32 = 80.0;
/// How large the hands before the eyes are, measured like `hand_size`. The game's own have 3.0 with every weapon, and paws
/// may be a little larger. Whole arms get this thickness, because thick sleeves would cover the view.
const HAND_SIZE: f32 = 3.75;
/// The bone of the arms that takes the place of the weapon's first bone. It must not have the name of an animated bone.
const ARMS_ROOT: &str = "SonaRoot";

pub struct Converted {
    pub id: String,
    pub name: String,
    pub bytes: Vec<u8>,
    pub summary: String,
}

/// What an avatar changes, in the order of `kind` in SonaAvatar.uc.
#[derive(Default)]
struct Edits {
    look: Vec<i32>,
    kind: Vec<i32>,
    target: Vec<i32>,
    value: Vec<f32>,
}

/// What the mod has to move by itself, over all meshes. Mesh 0 is the body, 1 the head and the rest are arms.
#[derive(Default)]
struct Movers {
    shape: Vec<i32>,
    shape_mesh: Vec<i32>,
    shape_bone: Vec<String>,
    slide: [Vec<f32>; 3],
    spring_mesh: Vec<i32>,
    spring_bone: Vec<String>,
    spring_share: Vec<f32>,
}

pub fn convert(package: &Package, game: &Game, settings: &Settings) -> Result<Converted> {
    let avatar = Avatar::load(package, GAME, settings.max_texture)?;
    let model = &avatar.model;
    let mut out = Writer::new();
    let (materials, nothing) = surface::write(&mut out, model);
    let parts: Vec<Ref> = model.parts.iter().map(|part| materials[part.material]).collect();

    let looks = || avatar.toggles.iter().chain(&avatar.reactions);
    let mut chosen: Vec<usize> = looks().flat_map(|look| look.shapes.iter().map(|(shape, _)| *shape)).collect();
    chosen.sort();
    chosen.dedup();
    let mut shapes = chosen.clone();
    shapes.extend(face::shapes(model).filter(|shape| !chosen.contains(shape)));

    let fit = Fit::new(model, &game.body, f32::INFINITY);
    let cutter = Cutter { avatar: &avatar, fit: &fit, shapes: &shapes };
    let mut movers = Movers::default();

    let place = game.body.place;
    let body = cutter.cut(Cut::Body, game.body.bones.clone(), |bone| fit.bones[bone], place, place.matrix().inverse())?;
    let animation = game.body.animation.as_ref().map_or(0, |path| out.import(path, "MeshAnimation"));
    let body_mesh = write_mesh(&mut out, "Body", &body.mesh, &parts, animation, &game.body.tuning);
    movers.add(0, &body, &chosen);

    let neck = game.body.bones.iter().find(|bone| crate::fit::human_bone(&bone.name) == Some(HEAD_BONE));
    let neck = rigid(place.matrix() * neck.context("the game's body has no head bone")?.rest);
    let to_head = (neck * Mat4::from_translation(HEAD_OFFSET) * Mat4::from_mat3(rotation(HEAD_ROTATION))).inverse();
    let bones = face::bones(model, &fit.matrices, to_head, rigid(game.head), game.lip);
    let head = cutter.cut(Cut::Head, bones.clone(), |bone| face::bone_of(model, &bones, bone), Place::NONE, to_head)?;
    let sequences = face::write_sequences(&mut out, model, &head);
    let head_mesh = write_mesh(&mut out, "Head", &head.mesh, &parts, sequences, &game.body.tuning);
    movers.add(1, &head, &chosen);

    let (mut arms, mut arms_bone, mut weapons, mut weapon_arms, mut arm_triangles) = (vec![], vec![], vec![], vec![], 0);
    for rig in &game.weapons {
        let piece = cut_arms(&avatar, rig, &shapes)?;
        weapons.extend(rig.names.clone());
        weapon_arms.extend(rig.names.iter().map(|_| arms.len() as i32));
        movers.add(2 + arms.len(), &piece, &chosen);
        arm_triangles = arm_triangles.max(triangles(&piece));
        let name = format!("Arms{}", arms.len());
        arms.push(write_mesh(&mut out, &name, &piece.mesh, &parts, 0, &rig.skeleton.tuning));
        arms_bone.push(rig.skeleton.bones[0].name.clone());
    }

    let manifest = &avatar.manifest;
    let (mut sounds, mut sound_look) = (Vec::new(), Vec::new());
    for (i, reaction) in manifest.reactions.values().enumerate() {
        for path in &reaction.play {
            let name = format!("Sound{}", sounds.len());
            sounds.push(sound::write(&mut out, &name, &avatar.sounds[path]).with_context(|| path.clone())?);
            sound_look.push((manifest.toggles.len() + i) as i32);
        }
    }

    let mut edits = Edits::default();
    looks().enumerate().for_each(|(i, look)| edits.add(i as i32, look, &chosen));
    let worn = settings.toggles.get(&manifest.id);
    let toggle_on =
        manifest.toggles.iter().map(|(name, toggle)| *worn.and_then(|worn| worn.get(name)).unwrap_or(&toggle.on) as i32);
    let reactions = || manifest.reactions.values();
    let tier = |tier: Option<Tier>| tier.map_or(0, |tier| tier as i32 + 1);
    let [slide_x, slide_y, slide_z] = &movers.slide;
    let values = [
        ("Id", Value::Text(&manifest.id)),
        ("Title", Value::Text(&manifest.name)),
        ("OwnScale", Value::Float(UNITS_PER_METER / fit.tallness)),
        ("Body", Value::Object(body_mesh)),
        ("Head", Value::Object(head_mesh)),
        ("Arms", Value::Objects(&arms)),
        ("ArmsBone", Value::Names(&arms_bone)),
        ("Weapons", Value::Texts(&weapons)),
        ("WeaponArms", Value::Ints(&weapon_arms)),
        ("Nothing", Value::Object(nothing)),
        ("Materials", Value::Objects(&materials)),
        ("PartMaterial", Value::Ints(&model.parts.iter().map(|part| part.material as i32).collect::<Vec<_>>())),
        ("PartOptional", Value::Ints(&avatar.optional.iter().map(|optional| *optional as i32).collect::<Vec<_>>())),
        ("Toggles", Value::Texts(&manifest.toggles.keys().cloned().collect::<Vec<_>>())),
        ("ToggleOn", Value::Ints(&toggle_on.collect::<Vec<_>>())),
        ("Reactions", Value::Texts(&manifest.reactions.keys().cloned().collect::<Vec<_>>())),
        ("ReactionOn", Value::Ints(&reactions().map(|reaction| reaction.on as i32).collect::<Vec<_>>())),
        ("ReactionTier", Value::Ints(&reactions().map(|reaction| tier(reaction.tier)).collect::<Vec<_>>())),
        ("ReactionSeconds", Value::Floats(&reactions().map(|reaction| reaction.seconds).collect::<Vec<_>>())),
        ("EditLook", Value::Ints(&edits.look)),
        ("EditKind", Value::Ints(&edits.kind)),
        ("EditTarget", Value::Ints(&edits.target)),
        ("EditValue", Value::Floats(&edits.value)),
        ("Sounds", Value::Objects(&sounds)),
        ("SoundLook", Value::Ints(&sound_look)),
        ("Shapes", Value::Int(chosen.len() as i32)),
        ("ShapeOf", Value::Ints(&movers.shape)),
        ("ShapeMesh", Value::Ints(&movers.shape_mesh)),
        ("ShapeBone", Value::Names(&movers.shape_bone)),
        ("SlideX", Value::Floats(slide_x)),
        ("SlideY", Value::Floats(slide_y)),
        ("SlideZ", Value::Floats(slide_z)),
        ("SpringMesh", Value::Ints(&movers.spring_mesh)),
        ("SpringBone", Value::Names(&movers.spring_bone)),
        ("SpringShare", Value::Floats(&movers.spring_share)),
    ];
    out.add("Sona.SonaAvatar", "Avatar", |package, object| object.properties(package, &values));

    let summary = format!(
        "  body {} triangles, head {}, arms {} for {} weapons\n  {} toggles, {} reactions, {} sounds, {} swinging bones",
        triangles(&body),
        triangles(&head),
        arm_triangles,
        weapons.len(),
        manifest.toggles.len(),
        manifest.reactions.len(),
        sounds.len(),
        movers.spring_bone.len(),
    );
    Ok(Converted { id: manifest.id.clone(), name: manifest.name.clone(), bytes: out.finish(), summary })
}

/// Arms, or a leg, that hang from the first bone of a weapon and follow the weapon's own animations.
fn cut_arms(avatar: &Avatar, rig: &Weapons, shapes: &[usize]) -> Result<Piece> {
    let skeleton = &rig.skeleton;
    let hand = if rig.is_foot { None } else { hand_size(avatar) };
    let fit = Fit::new(&avatar.model, skeleton, hand.map_or(f32::INFINITY, |hand| HAND_SIZE / hand));
    let place = skeleton.place.matrix();
    let size = place.determinant().abs().cbrt();
    let to_arms = (rigid(place * skeleton.bones[0].rest) * Mat4::from_scale(Vec3::splat(size))).inverse();

    let mut kept = vec![false; skeleton.bones.len()];
    kept[0] = true;
    for i in (1..skeleton.bones.len()).rev() {
        kept[i] |= is_limb(&skeleton.bones[i].name, rig.is_foot);
        kept[skeleton.bones[i].parent] |= kept[i];
    }
    let mut number = vec![0; skeleton.bones.len()];
    let mut bones = Vec::new();
    for (i, bone) in skeleton.bones.iter().enumerate().filter(|(i, _)| kept[*i]) {
        number[i] = bones.len();
        let name = if i == 0 { ARMS_ROOT.into() } else { bone.name.clone() };
        bones.push(Bone { name, parent: number[bone.parent], rest: to_arms * place * bone.rest });
    }
    let cutter = Cutter { avatar, fit: &fit, shapes };
    let cut = if rig.is_foot { Cut::Leg } else { Cut::Arms };
    cutter.cut(cut, bones, |bone| number[fit.bones[bone]], Place { scale: Vec3::splat(size), ..Place::NONE }, to_arms)
}

/// The usual distance of a hand's skin from the line between wrist and knuckles, without anything it holds.
fn hand_size(avatar: &Avatar) -> Option<f32> {
    use HumanBone::*;
    let model = &avatar.model;
    let (mut sum, mut count) = (0.0, 0);
    for (hand, knuckle) in [(LeftHand, LeftMiddleProximal), (RightHand, RightMiddleProximal)] {
        let Some(hand) = model.human[hand] else { continue };
        let at = |bone: usize| model.bones[bone].rest.w_axis.truncate();
        let from = model.human[knuckle].or(model.bones[hand].parent)?;
        let along = (at(from) - at(hand)).try_normalize()?;
        for (part, _) in model.parts.iter().zip(&avatar.optional).filter(|(_, optional)| !**optional) {
            for &vertex in &model.indices[part.range()] {
                if heaviest(model, vertex) == hand {
                    let offset = model.vertices[vertex as usize].position - at(hand);
                    sum += offset.reject_from_normalized(along).length_squared();
                    count += 1;
                }
            }
        }
    }
    (count > 0).then(|| (sum / count as f32).sqrt())
}

impl Movers {
    /// Shapes in sequences move by themselves; the mod only moves the `chosen` ones.
    fn add(&mut self, mesh: usize, piece: &Piece, chosen: &[usize]) {
        for mover in &piece.shapes {
            let Some(shape) = chosen.iter().position(|shape| *shape == mover.shape) else { continue };
            self.shape.push(shape as i32);
            self.shape_mesh.push(mesh as i32);
            self.shape_bone.push(piece.mesh.bones[mover.bone].name.clone());
            self.slide.iter_mut().zip(mover.slide.to_array()).for_each(|(axis, value)| axis.push(value));
        }
        for spring in &piece.springs {
            self.spring_mesh.push(mesh as i32);
            self.spring_bone.push(piece.mesh.bones[spring.bone].name.clone());
            self.spring_share.push(spring.share);
        }
    }
}

impl Edits {
    fn add(&mut self, look: i32, change: &Change, chosen: &[usize]) {
        let mut push = |kind: i32, target: usize, value: f32| {
            self.look.push(look);
            self.kind.push(kind);
            self.target.push(target as i32);
            self.value.push(value);
        };
        change.show.iter().for_each(|part| push(0, *part, 0.0));
        change.hide.iter().for_each(|part| push(1, *part, 0.0));
        change.materials.iter().for_each(|(from, to)| push(2, *from, *to as f32));
        let shape = |shape: usize| chosen.iter().position(|chosen| *chosen == shape).expect("every used shape was chosen");
        change.shapes.iter().for_each(|(name, weight)| push(3, shape(*name), *weight));
    }
}

fn triangles(piece: &Piece) -> usize {
    piece.mesh.sections.iter().map(|(_, triangles)| triangles.len()).sum()
}

/// The same place without its size.
fn rigid(matrix: Mat4) -> Mat4 {
    let (_, turn, place) = matrix.to_scale_rotation_translation();
    Mat4::from_rotation_translation(turn, place)
}
