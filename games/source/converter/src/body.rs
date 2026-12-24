//! Prepares an avatar's mesh for the game's model compiler: fewer bones, three weights per vertex, pieces small enough
//! to compile, and a material slot of its own for everything that is hidden through its material.

use std::collections::{HashMap, HashSet};
use std::hash::{DefaultHasher, Hash, Hasher};

use glam::{Mat3, Mat4, Quat, Vec2, Vec3, Vec3Swizzles};
use sona::Avatar;
use sona::HumanBone::{
    self, LeftEye, LeftHand, LeftLowerArm, LeftMiddleProximal, LeftShoulder, LeftUpperArm, RightEye, RightHand, RightLowerArm,
    RightMiddleProximal, RightShoulder, RightUpperArm,
};
use sona::model::{Joint, SkinVertex};

use crate::skeleton::{Biped, Bone, Fitted, is_finger, local, moved};

const MAX_SLOTS: usize = 32;
const MAX_PIECES: usize = 32;
/// One of the engine's 96 flex controllers opens the mouth during voice chat.
const MAX_SHAPES: usize = 95;
const MAX_SHAPED_VERTICES: usize = 10_000;
/// The compiler's time grows with the square of a piece's size. Larger pieces are for avatars that need too many.
const PIECE_VERTICES: [usize; 2] = [8_000, 16_000];
/// The compiler drops influences below this.
const MIN_WEIGHT: f32 = 0.05;
/// Shapes that the game itself drives.
const GAME_SHAPES: [&str; 2] = ["blink", "aa"];

pub struct Body {
    /// The bones of the game's character, then one for every spring.
    pub bones: Vec<Bone>,
    pub game_bones: usize,
    /// The human bone that each bone of the game's character stands for.
    pub human: Vec<Option<HumanBone>>,
    pub pelvis: usize,
    pub head: usize,
    pub jiggles: Vec<Jiggle>,
    pub vertices: Vec<Vertex>,
    pub slots: Vec<Slot>,
    pub pieces: Vec<Piece>,
    pub shapes: Vec<Shape>,
    /// How the game hides each part of the avatar's model. Parts that never change have no switch.
    pub switches: Vec<Option<Switch>>,
    pub eyes: Vec3,
}

pub struct Vertex {
    pub position: Vec3,
    pub normal: Vec3,
    pub uv: Vec2,
    /// Heaviest first, at most three, adding up to one.
    pub weights: Vec<(usize, f32)>,
}

/// A material of the compiled model.
#[derive(PartialEq)]
pub struct Slot {
    pub material: usize,
    /// The only part that uses this slot, when that part is hidden through its material.
    pub part: Option<usize>,
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Triangle {
    pub slot: usize,
    pub corners: [u32; 3],
}

pub struct Piece {
    pub name: String,
    pub kind: PieceKind,
    pub triangles: Vec<Triangle>,
}

#[derive(Clone, Copy, PartialEq)]
pub enum PieceKind {
    Fixed,
    Shaped,
    /// A bodygroup that starts out visible or not.
    Switched {
        visible: bool,
    },
}

pub struct Shape {
    pub name: String,
    /// The shape of the avatar's model.
    pub source: usize,
    /// How far each vertex moves and how its normal changes.
    pub deltas: HashMap<u32, (Vec3, Vec3)>,
}

pub enum Switch {
    Groups(Vec<String>),
    Slot(String),
}

/// A spring joint in the terms of the engine's jiggle bones.
pub struct Jiggle {
    pub bone: usize,
    pub length: f32,
    pub stiffness: f32,
    pub damping: f32,
    pub weight: f32,
}

impl Slot {
    pub fn name(&self) -> String {
        self.part.map_or_else(|| format!("m{}", self.material), |part| format!("m{}_{part}", self.material))
    }
}

impl Body {
    /// Springs that would take the skeleton beyond `max_bones` stay stiff.
    pub fn new(avatar: &Avatar, fitted: &Fitted, max_bones: usize) -> Result<Self, String> {
        let model = &avatar.model;
        let (bones, jiggles, owner) = skeleton(avatar, fitted, max_bones);
        let blend = |vertex: &SkinVertex| {
            let influences = vertex.joints.iter().zip(vertex.weights).filter(|(_, weight)| *weight > 0.0);
            influences.fold(Mat4::ZERO, |sum, (&joint, weight)| sum + fitted.palette[joint as usize] * weight)
        };
        let vertices = model.vertices.iter().map(|vertex| Vertex {
            position: blend(vertex).transform_point3(vertex.position),
            normal: turned(blend(vertex), vertex.normal),
            uv: vertex.uv,
            weights: simplify(
                vertex.joints.iter().zip(vertex.weights).map(|(&joint, weight)| (owner[joint as usize], weight)),
                fitted.pelvis,
            ),
        });
        let vertices: Vec<Vertex> = vertices.collect();
        let shapes = choose_shapes(avatar).into_iter().map(|(source, name)| {
            let deltas = model.shapes[source].deltas.iter().map(|delta| {
                let vertex = &model.vertices[delta.vertex as usize];
                let normal = turned(blend(vertex), vertex.normal + delta.normal);
                let bend = normal - vertices[delta.vertex as usize].normal;
                (delta.vertex, (blend(vertex).transform_vector3(delta.position), bend))
            });
            Shape { name, source, deltas: deltas.collect() }
        });
        let shapes: Vec<Shape> = shapes.collect();
        let moving: HashSet<u32> = shapes.iter().flat_map(|shape| shape.deltas.keys().copied()).collect();
        let (slots, pieces, switches) = cut(avatar, &moving)?;

        let place = |bone| Some(fitted.places[model.human[bone]?].w_axis.truncate());
        // Without eye bones: where the game's own characters have their eyes, seen from the joint of the head.
        let guess = bones[fitted.head].world.w_axis.truncate() + Vec3::new(0.0, -4.5, 3.3);
        let eyes = place(LeftEye).zip(place(RightEye)).map_or(guess, |(left, right)| (left + right) / 2.0);
        let (game_bones, pelvis, head) = (fitted.bones.len(), fitted.pelvis, fitted.head);
        Ok(Self {
            bones,
            game_bones,
            human: fitted.human.clone(),
            pelvis,
            head,
            jiggles,
            vertices,
            slots,
            pieces,
            shapes,
            switches,
            eyes,
        })
    }

    /// Tells how shapes move a vertex. The lips of a closed mouth share their places but not this.
    pub fn motion(&self, vertex: u32) -> u64 {
        let mut hasher = DefaultHasher::new();
        for (i, shape) in self.shapes.iter().enumerate() {
            if let Some((delta, _)) = shape.deltas.get(&vertex) {
                (i, (*delta * 1000.0).round().as_ivec3().to_array()).hash(&mut hasher);
            }
        }
        hasher.finish()
    }
}

/// The game's bones and a jiggle bone for every spring joint. All other bones of the avatar never move on their own, so
/// their vertices go to the nearest bone above them. Returns that owner for every bone of the avatar's model.
fn skeleton(avatar: &Avatar, fitted: &Fitted, max_bones: usize) -> (Vec<Bone>, Vec<Jiggle>, Vec<usize>) {
    // If there are too many joints, every tail and strand of hair keeps its first ones.
    let mut joints: Vec<(usize, &Joint)> =
        avatar.model.springs.iter().flat_map(|spring| spring.joints.iter().enumerate()).collect();
    joints.sort_by_key(|(depth, _)| *depth);
    let room = max_bones.saturating_sub(fitted.bones.len());
    let joints: HashMap<usize, &Joint> = joints.into_iter().take(room).map(|(_, joint)| (joint.bone, joint)).collect();
    let mut bones = fitted.bones.clone();
    let mut jiggles = Vec::new();
    let mut owner: Vec<usize> = Vec::with_capacity(avatar.model.bones.len());
    for (i, bone) in avatar.model.bones.iter().enumerate() {
        let above = bone.parent.map_or(fitted.pelvis, |parent| owner[parent]);
        let place = fitted.places[i];
        let swinging = joints.get(&i).map(|joint| (*joint, place.transform_vector3(joint.tail)));
        owner.push(match (fitted.biped[i], swinging) {
            (Some(biped), _) => biped,
            (None, Some((joint, tail))) if tail.length() > 0.01 => {
                // Jiggle bones swing around their own Z.
                let turn = Mat4::from_quat(Quat::from_rotation_arc(Vec3::Z, tail.normalize()));
                let world = moved(turn, place.w_axis.truncate());
                let inches_per_meter = fitted.palette[i].determinant().cbrt();
                jiggles.push(Jiggle::new(bones.len(), joint, tail.length(), inches_per_meter));
                bones.push(Bone { name: format!("sona_{}", bones.len() - fitted.bones.len()), parent: Some(above), world });
                bones.len() - 1
            }
            _ => above,
        });
    }
    (bones, jiggles, owner)
}

impl Jiggle {
    /// The engine moves a joint's end by fixed distances 60 times a second. The game speeds it up all the time.
    fn new(bone: usize, joint: &Joint, length: f32, inches_per_meter: f32) -> Self {
        /// Beyond these the game's simulation blows up at 20 frames per second, where it stops anyway.
        const MAX_STIFFNESS: f32 = 1500.0;
        const MAX_DAMPING: f32 = 35.0;
        Self {
            bone,
            length,
            stiffness: (60.0 * joint.stiffness * inches_per_meter / length).min(MAX_STIFFNESS),
            damping: (60.0 * joint.drag).min(MAX_DAMPING),
            weight: (-60.0 * joint.gravity.y * inches_per_meter).max(0.0),
        }
    }
}

/// Adds up influences on the same bone and keeps what the engine can use. Without any, the vertex belongs to `otherwise`.
pub fn simplify(influences: impl Iterator<Item = (usize, f32)>, otherwise: usize) -> Vec<(usize, f32)> {
    let mut sums: Vec<(usize, f32)> = Vec::new();
    for (bone, weight) in influences.filter(|(_, weight)| *weight > 0.0) {
        match sums.iter_mut().find(|(known, _)| *known == bone) {
            Some((_, sum)) => *sum += weight,
            None => sums.push((bone, weight)),
        }
    }
    sums.sort_by(|a, b| b.1.total_cmp(&a.1));
    sums.truncate(3);
    let heaviest = sums.first().copied().unwrap_or((otherwise, 1.0));
    sums.retain(|(_, weight)| *weight >= MIN_WEIGHT);
    let total: f32 = sums.iter().map(|(_, weight)| weight).sum();
    if sums.is_empty() {
        vec![(heaviest.0, 1.0)]
    } else {
        sums.into_iter().map(|(bone, weight)| (bone, weight / total)).collect()
    }
}

/// The shapes that looks and the game need, and as many of the others as fit, for posing faces by hand.
fn choose_shapes(avatar: &Avatar) -> Vec<(usize, String)> {
    let shapes = &avatar.model.shapes;
    let used: HashSet<usize> = looks(avatar).flat_map(|change| &change.shapes).map(|(shape, _)| *shape).collect();
    let is_needed = |i: &usize| used.contains(i) || GAME_SHAPES.contains(&shapes[*i].name.as_str());
    let (needed, others): (Vec<usize>, Vec<usize>) = (0..shapes.len()).partition(is_needed);
    let mut moved: HashSet<u32> = HashSet::new();
    let mut names = HashSet::from(["jaw_drop".to_owned()]);
    let mut chosen = Vec::new();
    for i in needed.into_iter().chain(others).filter(|&i| !shapes[i].deltas.is_empty()).take(MAX_SHAPES) {
        let new = shapes[i].deltas.iter().filter(|delta| !moved.contains(&delta.vertex)).count();
        if is_needed(&i) || moved.len() + new <= MAX_SHAPED_VERTICES {
            moved.extend(shapes[i].deltas.iter().map(|delta| delta.vertex));
            chosen.push((i, unique(flex_name(&shapes[i].name), &mut names)));
        }
    }
    chosen
}

fn looks(avatar: &Avatar) -> impl Iterator<Item = &sona::look::Change> {
    avatar.toggles.iter().chain(&avatar.reactions)
}

/// The compiler reads the names of shapes as parts of formulas.
fn flex_name(name: &str) -> String {
    let name: String = name.chars().map(|c| if c.is_ascii_alphanumeric() { c.to_ascii_lowercase() } else { '_' }).collect();
    let is_number_or_function = !name.starts_with(|c: char| c == '_' || c.is_ascii_lowercase()) || name == "min" || name == "max";
    if is_number_or_function { format!("_{name}") } else { name }
}

/// Players see the names of bodygroups in the game's own menus. Quotes and foreign letters would break the compiler.
fn group_name(name: &str) -> String {
    let name: String = name.chars().filter(|c| c.is_ascii_alphanumeric() || " _-".contains(*c)).take(40).collect();
    if name.trim().is_empty() { "part".into() } else { name.trim().to_lowercase() }
}

fn unique(name: String, taken: &mut HashSet<String>) -> String {
    let mut free = name.clone();
    for number in 2.. {
        if taken.insert(free.clone()) {
            break;
        }
        free = format!("{name}_{number}");
    }
    free
}

/// Normals stay upright on a surface that is stretched in one direction.
fn turned(matrix: Mat4, normal: Vec3) -> Vec3 {
    (Mat3::from_mat4(matrix).inverse().transpose() * normal).normalize_or(Vec3::Z)
}

type Cut = (Vec<Slot>, Vec<Piece>, Vec<Option<Switch>>);

fn cut(avatar: &Avatar, moving: &HashSet<u32>) -> Result<Cut, String> {
    let model = &avatar.model;
    let switched: HashSet<usize> = looks(avatar).flat_map(|change| change.show.iter().chain(&change.hide)).copied().collect();
    let mut slots: Vec<Slot> = Vec::new();
    let (mut fixed, mut shaped, mut groups) = (Vec::new(), Vec::new(), Vec::new());
    for (i, part) in model.parts.iter().enumerate() {
        let corners = || triangles(avatar, i);
        let has_shapes = corners().flatten().any(|vertex| moving.contains(&vertex));
        let is_switched = switched.contains(&i);
        // The compiler has no shapes in bodygroups.
        let slot = Slot { material: part.material, part: (is_switched && has_shapes).then_some(i) };
        let slot = slots.iter().position(|known| *known == slot).unwrap_or_else(|| {
            slots.push(slot);
            slots.len() - 1
        });
        let of_part = corners().map(|corners| Triangle { slot, corners });
        if is_switched && !has_shapes {
            groups.push((i, of_part.collect::<Vec<_>>()));
        } else {
            of_part.for_each(|triangle| {
                let list = if triangle.corners.iter().any(|vertex| moving.contains(vertex)) { &mut shaped } else { &mut fixed };
                list.push(triangle);
            });
        }
    }
    if slots.len() > MAX_SLOTS {
        return Err(format!("The avatar needs {} materials, but the game allows {MAX_SLOTS}.", slots.len()));
    }
    for limit in PIECE_VERTICES {
        let mut names = HashSet::new();
        let mut pieces = Vec::new();
        let mut add = |kind: PieceKind, name: &str, triangles: &[Triangle]| -> Vec<String> {
            let new = split(triangles, limit).into_iter().map(|triangles| {
                let name = unique(name.to_owned(), &mut names);
                pieces.push(Piece { name: name.clone(), kind, triangles });
                name
            });
            new.collect()
        };
        add(PieceKind::Shaped, "face", &shaped);
        add(PieceKind::Fixed, "body", &fixed);
        let of_slot = |i: usize| Some(Switch::Slot(slots.iter().find(|slot| slot.part == Some(i))?.name()));
        let mut switches: Vec<Option<Switch>> = (0..model.parts.len()).map(of_slot).collect();
        for (i, triangles) in &groups {
            let kind = PieceKind::Switched { visible: !avatar.optional[*i] };
            switches[*i] = Some(Switch::Groups(add(kind, &group_name(&model.parts[*i].name), triangles)));
        }
        if pieces.len() <= MAX_PIECES {
            return Ok((slots, pieces, switches));
        }
    }
    Err("The avatar has too many triangles or switchable parts for this game.".into())
}

fn triangles(avatar: &Avatar, part: usize) -> impl Iterator<Item = [u32; 3]> {
    let all = avatar.model.indices[avatar.model.parts[part].range()].as_chunks::<3>().0;
    all.iter().copied().filter(|[a, b, c]| a != b && b != c && c != a)
}

/// Cuts a list of triangles, in order, so that no piece uses more than `limit` vertices.
pub fn split(triangles: &[Triangle], limit: usize) -> Vec<Vec<Triangle>> {
    let mut pieces: Vec<Vec<Triangle>> = Vec::new();
    let mut used: HashSet<u32> = HashSet::new();
    for triangle in triangles {
        let new = triangle.corners.iter().filter(|vertex| !used.contains(vertex)).count();
        if pieces.is_empty() || used.len() + new > limit {
            pieces.push(Vec::new());
            used.clear();
        }
        used.extend(triangle.corners);
        pieces.last_mut().expect("pushed above").push(*triangle);
    }
    pieces
}

/// The arms with everything worn on them, stretched onto the arms of the game's first-person weapons.
pub struct Arms {
    pub bones: Vec<Bone>,
    pub vertices: Vec<Vertex>,
    pub pieces: Vec<Piece>,
}

/// Largest radius around the bones of first-person arms, in inches. Thicker ones are narrowed, or they hide the view.
pub struct Slim {
    pub arm: f32,
    pub hand: f32,
    pub finger: f32,
}

impl Slim {
    /// As thick as the thickest sleeves of Garry's Mod. Its weapons leave room for any hand.
    pub const SLEEVES: Self = Self { arm: 3.5, hand: f32::INFINITY, finger: f32::INFINITY };
    /// As thick as the gloves that weapons are made for. Larger hands would hide their sights.
    pub const GLOVES: Self = Self { arm: 3.0, hand: 2.4, finger: 0.7 };

    fn around(&self, bone: HumanBone) -> f32 {
        match bone {
            LeftUpperArm | RightUpperArm | LeftLowerArm | RightLowerArm => self.arm,
            LeftHand | RightHand => self.hand,
            bone if is_finger(bone) => self.finger,
            _ => f32::INFINITY,
        }
    }
}

impl Arms {
    /// Puts the arms on the bones `kept` of `game`, the skeleton of the first-person arms. Skin between the shoulder and the
    /// body holds on to `chest` as well, if these arms have one in the same place as the body.
    pub fn new(body: &Body, game: &Biped, kept: &[usize], chest: Option<usize>, slim: &Slim) -> Self {
        let above = |i: usize| std::iter::successors(Some(i), |&i| body.bones[i].parent);
        let role = |i: usize| body.human.get(i).copied().flatten();
        // The bone of the body that does the same as a bone of the arms.
        let twin = |i: usize| match game.human[i] {
            Some(human) => body.human.iter().position(|known| *known == Some(human)),
            None => body.bones[..body.game_bones].iter().position(|bone| bone.name == game.bones[i].name),
        };
        let twins: Vec<Option<usize>> = (0..game.bones.len()).map(twin).collect();
        let is_of_arm = |i: usize| above(i).any(|i| matches!(role(i), Some(LeftShoulder | RightShoulder)));
        let place = |bone: usize| kept.iter().position(|&kept| kept == bone);
        // The nearest kept bone of the arm.
        let owner = |i: usize| match is_of_arm(i) {
            true => above(i).take_while(|&i| is_of_arm(i)).find_map(|i| place(twins.iter().position(|twin| *twin == Some(i))?)),
            false => None,
        };
        let owner = |i: usize| owner(i).or_else(|| place(chest?));

        // Half the thickness of the avatar around a bone, without buttons and loose ends.
        let radius = |i: usize| {
            let from_bone = body.bones[i].world.inverse();
            let own = body.vertices.iter().filter(|vertex| vertex.weights[0].0 == i);
            let mut radii: Vec<f32> = own.map(|vertex| from_bone.transform_point3(vertex.position).yz().length()).collect();
            radii.sort_by(f32::total_cmp);
            radii.get(radii.len() * 19 / 20).copied().unwrap_or_default()
        };
        let mut sizes = vec![Vec3::ONE; game.bones.len()];
        for &i in kept {
            let Some(own_bone) = twins[i] else { continue };
            // The middle finger tells the length of a hand.
            let next = match game.human[i] {
                Some(LeftHand) => game.find(LeftMiddleProximal),
                Some(RightHand) => game.find(RightMiddleProximal),
                _ => (0..game.bones.len()).find(|&next| game.bones[next].parent == Some(i) && twins[next].is_some()),
            };
            let length = |next: usize| Some((local(&game.bones, next).0.length(), local(&body.bones, twins[next]?).0.length()));
            sizes[i] = match next.and_then(length) {
                Some((stock, own)) if own > 0.01 => Vec3::splat((stock / own).clamp(0.2, 5.0)),
                _ => sizes[game.bones[i].parent.unwrap_or(i)],
            };
            let limit = game.human[i].map_or(f32::INFINITY, |bone| slim.around(bone));
            if limit.is_finite() {
                let across = sizes[i].x.min(limit / radius(own_bone).max(0.01));
                sizes[i] = Vec3::new(sizes[i].x, across, across);
            }
        }
        let stretch = |i: usize| {
            let i = kept[owner(i)?];
            Some(game.bones[i].world * Mat4::from_scale(sizes[i]) * body.bones[twins[i]?].world.inverse())
        };
        let stretches: Vec<Option<Mat4>> = (0..body.bones.len()).map(stretch).collect();

        // Some weapons show no more than the forearms.
        let arm = |i: usize| {
            matches!(role(i), Some(LeftUpperArm | RightUpperArm | LeftLowerArm | RightLowerArm | LeftHand | RightHand))
        };
        let is_on_arm = |vertex: &u32| {
            let mut above = above(body.vertices[*vertex as usize].weights[0].0);
            above.any(|i| arm(i) && kept.iter().any(|&kept| twins[kept] == Some(i)))
        };
        let pieces = body.pieces.iter().map(|piece| Piece {
            name: piece.name.clone(),
            // Only faces need shapes.
            kind: if piece.kind == PieceKind::Shaped { PieceKind::Fixed } else { piece.kind },
            triangles: piece.triangles.iter().filter(|triangle| triangle.corners.iter().all(is_on_arm)).copied().collect(),
        });
        let pieces = pieces.filter(|piece| !piece.triangles.is_empty()).collect();
        let vertices = body.vertices.iter().map(|vertex| {
            // What hangs on bones that these arms do not have goes along with the rest of the vertex.
            let held: Vec<(usize, f32)> = vertex.weights.iter().copied().filter(|(bone, _)| stretches[*bone].is_some()).collect();
            let share: f32 = held.iter().map(|(_, weight)| weight).sum();
            let scale = if held.len() == vertex.weights.len() || share == 0.0 { 1.0 } else { 1.0 / share };
            let place = held
                .iter()
                .fold(Mat4::ZERO, |sum, &(bone, weight)| sum + stretches[bone].expect("only these are held") * (weight * scale));
            Vertex {
                position: place.transform_point3(vertex.position),
                normal: turned(place, vertex.normal),
                uv: vertex.uv,
                weights: simplify(held.iter().filter_map(|&(bone, weight)| Some((owner(bone)?, weight * scale))), 0),
            }
        });
        let vertices = vertices.collect();
        let bones = kept.iter().map(|&i| Bone {
            parent: game.bones[i].parent.and_then(|parent| kept.iter().position(|&kept| kept == parent)),
            ..game.bones[i].clone()
        });
        Self { bones: bones.collect(), vertices, pieces }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn weights_fit_the_engine() {
        let weights = simplify([(1, 0.4), (2, 0.3), (1, 0.1), (3, 0.16), (4, 0.04)].into_iter(), 0);
        assert_eq!(weights.iter().map(|(bone, _)| *bone).collect::<Vec<_>>(), [1, 2, 3]);
        assert!((weights.iter().map(|(_, weight)| weight).sum::<f32>() - 1.0).abs() < 1e-6);
        assert_eq!(simplify(std::iter::empty(), 0), [(0, 1.0)]);
    }

    #[test]
    fn pieces_stay_below_the_limit() {
        let strip: Vec<Triangle> = (0..1000).map(|i| Triangle { slot: 0, corners: [i, i + 1, i + 2] }).collect();
        let pieces = split(&strip, 100);
        assert_eq!(pieces.concat(), strip);
        for piece in &pieces {
            let used: HashSet<u32> = piece.iter().flat_map(|triangle| triangle.corners).collect();
            assert!(used.len() <= 100);
        }
        assert_eq!(pieces.len(), 11);
    }
}
