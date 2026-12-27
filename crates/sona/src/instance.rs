//! One character in a scene: its pose, its look and the triangles to draw.

use std::collections::BTreeSet;
use std::f32::consts::PI;
use std::sync::Arc;

use glam::{Mat4, Quat, Vec2, Vec3};
use serde::Deserialize;

use crate::Avatar;
use crate::gait::{Gait, Stance};
use crate::human::{HUMAN_BONES, HumanBone};
use crate::look::Change;
use crate::manifest::{Tier, Trigger};
use crate::metal::mirrored;
use crate::model::{Model, Shading};
use crate::pose::{Pose, Retarget, Rig, Turns};
use crate::spring::Springs;
use crate::strike::{Strike, Struck};

#[repr(C)]
#[derive(Clone, Copy, Debug, Default)]
pub struct Vertex {
    pub position: [f32; 3],
    pub normal: [f32; 3],
    pub uv: [f32; 2],
}

/// A run of indices with one material.
#[repr(C)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Draw {
    pub first_index: u32,
    pub index_count: u32,
    pub material: u32,
    /// Combination of [`view`] flags this run belongs to.
    pub views: u32,
}

pub mod view {
    /// The whole avatar.
    pub const FULL: u32 = 1;
    /// First person with a visible body: everything but the head.
    pub const HEADLESS: u32 = 2;
    /// First person with only the arms.
    pub const ARMS: u32 = 4;
    pub const LEFT_ARM: u32 = 8;
    pub const RIGHT_ARM: u32 = 16;
    /// The same as [`HEADLESS`], but without scarves and collars. For cameras that are not at the avatar's own eyes.
    pub const OPEN: u32 = 32;
    /// What somebody sees of their own muzzle, see [`super::Instance::muzzle`].
    pub const MUZZLE: u32 = 64;

    /// The views each [`Region`](crate::model::Region) appears in.
    pub(super) const OF_REGION: [u32; 6] = [
        FULL | HEADLESS | OPEN,
        FULL,
        FULL | HEADLESS | OPEN | ARMS | LEFT_ARM,
        FULL | HEADLESS | OPEN | ARMS | RIGHT_ARM,
        FULL | HEADLESS,
        FULL | MUZZLE,
    ];
}

/// What a face shows while neither the player nor a reaction has chosen something else.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Mood {
    #[default]
    Calm,
    Happy,
    Sad,
    Scared,
    Focused,
    Tired,
    Asleep,
    Amazed,
}

impl Mood {
    pub const ALL: [Self; 8] =
        [Self::Calm, Self::Happy, Self::Sad, Self::Scared, Self::Focused, Self::Tired, Self::Asleep, Self::Amazed];

    /// The shapes that show it and how far. The best set comes first, and an avatar takes the first one it has all of.
    fn shapes(self) -> &'static [&'static [(&'static str, f32)]] {
        match self {
            Self::Calm => &[],
            Self::Happy => &[&[("happy", 1.0)], &[("relaxed", 1.0)], &[("smile", 1.0)]],
            // Raised brows over eyes that are half shut look sad, too.
            Self::Sad => &[&[("sad", 1.0)], &[("surprised", 0.45), ("blink", 0.4)], &[("blink", 0.4)]],
            Self::Scared => &[&[("surprised", 1.0)]],
            Self::Amazed => &[&[("surprised", 0.7)]],
            Self::Focused => &[&[("angry", 0.9)]],
            Self::Tired => &[&[("blink", 0.55)]],
            Self::Asleep => &[&[("blink", 1.0)]],
        }
    }

    /// How far the ears lie back and hang to the sides, in radians. Of an animal, one sees that first.
    fn ears(self) -> Vec2 {
        match self {
            Self::Calm | Self::Happy | Self::Amazed => Vec2::ZERO,
            Self::Sad => Vec2::new(0.75, 0.55),
            Self::Scared => Vec2::new(1.0, 0.2),
            Self::Focused => Vec2::new(0.35, 0.0),
            Self::Tired => Vec2::new(0.4, 0.35),
            Self::Asleep => Vec2::new(0.5, 0.4),
        }
    }
}

/// Names of shapes that make a face, although no lid moves.
const FACES: [&str; 6] = ["happy", "angry", "sad", "relaxed", "surprised", "smile"];

/// The smallest and the largest [`Instance::head`] that players may choose.
pub const HEADS: [f32; 2] = [0.5, 2.0];

/// Time constant of blend shape transitions, in seconds.
const EASE: f32 = 0.06;
const BLINK: f32 = 0.16;
/// Ears take longer than a face.
const EARS_EASE: f32 = 0.14;

pub struct Instance {
    avatar: Arc<Avatar>,
    rig: Arc<Rig>,
    retarget: Retarget,
    /// Size multiplier on top of the avatar's own proportions.
    pub scale: f32,
    /// What the avatar does while it gets no pose.
    pub stance: Stance,
    /// How loud the avatar speaks, from 0 to 1. It opens the mouth, whatever the face does otherwise.
    pub speech: f32,
    pub mood: Mood,
    /// Where the tail goes at its beginning and at its end, in the game's space. Without it, the tail goes where it does at rest.
    pub tail: Option<[Vec3; 2]>,
    /// How much ears, tails and cloth swing, from 0 to 1.
    pub swing: f32,
    /// Size of the head with everything on it, compared to the rest.
    pub head: f32,
    /// Who looks at the avatar, in the world and in engine space, looking along Z. Metal needs to know. Without it, somebody
    /// stands in front of the avatar.
    pub camera: Option<Mat4>,
    gait: Gait,
    time: f32,
    toggles: Vec<bool>,
    /// Seconds each reaction still lasts.
    reactions: Vec<f32>,
    /// A pose for a picture, which goes before every other one, and how this avatar holds it.
    strike: Option<Arc<Strike>>,
    struck: Option<Struck>,
    /// See [`Model::tail`] and [`Model::ears`].
    tail_bones: Vec<(usize, f32, Vec3)>,
    ear_bones: Vec<(usize, bool)>,
    /// See [`Mood::ears`]. They are on their way to where the mood wants them.
    ears: Vec2,
    /// Whether the player or a reaction has chosen a face, so that the mood does not show.
    has_face: bool,
    /// A look worn over all others.
    held: Change,
    weights: Vec<f32>,
    eyes: Option<Vec3>,
    blink: Option<usize>,
    /// Shapes that move the eyelids. Nobody blinks while one of them is worn.
    holds_eyes: Vec<bool>,
    mouth: Option<usize>,
    next_blink: f32,
    random: u32,
    globals: Vec<Mat4>,
    turns: Turns,
    springs: Springs,
    /// Position and normal of every vertex after blend shapes.
    shaped: Vec<(Vec3, Vec3)>,
    vertices: Vec<Vertex>,
    draws: Vec<Draw>,
    /// Vertices that mirror their surroundings.
    metal: Vec<u32>,
    /// Counts the changes of `draws`.
    look: u32,
}

impl Instance {
    pub fn new(avatar: Arc<Avatar>, rig: Arc<Rig>) -> Self {
        let model = &avatar.model;
        let blink = model.shapes.iter().position(|shape| shape.name == "blink");
        let mut instance = Self {
            retarget: Retarget::new(&rig, model),
            scale: 1.0,
            stance: Stance::default(),
            speech: 0.0,
            mood: Mood::Calm,
            tail: None,
            strike: None,
            struck: None,
            tail_bones: model.tail(),
            ear_bones: model.ears(),
            ears: Vec2::ZERO,
            has_face: false,
            swing: 1.0,
            head: 1.0,
            camera: None,
            gait: Gait::default(),
            time: 0.0,
            toggles: avatar.manifest.toggles.values().map(|toggle| toggle.on).collect(),
            reactions: vec![0.0; avatar.reactions.len()],
            held: Change::default(),
            weights: vec![0.0; model.shapes.len()],
            eyes: model.eyes(),
            blink,
            holds_eyes: model.lids(),
            mouth: model.shapes.iter().position(|shape| shape.name == "aa"),
            next_blink: 2.0,
            random: 0x9E37_79B9,
            globals: Vec::new(),
            turns: [None; HUMAN_BONES],
            springs: Springs::default(),
            shaped: model.vertices.iter().map(|v| (v.position, v.normal)).collect(),
            vertices: model.vertices.iter().map(|v| Vertex { uv: v.uv.into(), ..Vertex::default() }).collect(),
            draws: Vec::new(),
            metal: Vec::new(),
            look: 0,
            avatar,
            rig,
        };
        instance.redraw();
        instance
    }

    pub fn avatar(&self) -> &Arc<Avatar> {
        &self.avatar
    }

    pub fn toggles(&self) -> &[bool] {
        &self.toggles
    }

    pub fn set_toggle(&mut self, index: usize, on: bool) {
        if let Some(toggle) = self.toggles.get_mut(index).filter(|toggle| **toggle != on) {
            *toggle = on;
            self.redraw();
        }
    }

    /// Puts on a new version of the avatar, as after an edit. Toggles, reactions and movement carry on where they still fit.
    pub fn change(&mut self, avatar: Arc<Avatar>) {
        let old = std::mem::replace(self, Self::new(avatar, self.rig.clone()));
        let (now, before) = (&self.avatar.manifest, &old.avatar.manifest);
        for (on, name) in self.toggles.iter_mut().zip(now.toggles.keys()) {
            *on = before.toggles.get_index_of(name).map_or(*on, |i| old.toggles[i]);
        }
        for (left, name) in self.reactions.iter_mut().zip(now.reactions.keys()) {
            *left = before.reactions.get_index_of(name).map_or(0.0, |i| old.reactions[i]);
        }
        if self.weights.len() == old.weights.len() {
            self.weights = old.weights;
            self.reshape();
        }
        self.scale = old.scale;
        self.stance = old.stance;
        self.speech = old.speech;
        self.mood = old.mood;
        self.tail = old.tail;
        self.strike = old.strike;
        self.ears = old.ears;
        self.swing = old.swing;
        self.head = old.head;
        self.camera = old.camera;
        self.gait = old.gait;
        self.time = old.time;
        self.next_blink = old.next_blink;
        self.springs = old.springs;
        self.look = old.look.wrapping_add(1);
        self.redraw();
    }

    /// Holds a pose for a picture instead of the game's, until the next call.
    pub fn strike(&mut self, pose: Option<Arc<Strike>>) {
        if !pose.as_ref().zip(self.strike.as_ref()).is_some_and(|(new, old)| Arc::ptr_eq(new, old)) {
            (self.strike, self.struck) = (pose, None);
        }
    }

    /// How deep limbs are inside of each other in the pose for a picture, in metres.
    pub fn overlap(&self) -> Option<f32> {
        self.struck.as_ref().map(|struck| struck.overlap)
    }

    fn mood(&self) -> Mood {
        self.strike.as_ref().map_or(self.mood, |strike| strike.mood)
    }

    /// Clothes make limbs thicker, so other clothes need another way to hold the same pose.
    fn hold_pose(&mut self) {
        let Some(strike) = self.strike.as_ref().filter(|_| self.struck.is_none()) else { return };
        let model = &self.avatar.model;
        let mut shown = vec![false; model.vertices.len()];
        for draw in self.draws.iter().filter(|draw| draw.views & view::FULL != 0) {
            let corners = &model.indices[draw.first_index as usize..][..draw.index_count as usize];
            corners.iter().for_each(|corner| shown[*corner as usize] = true);
        }
        self.struck = strike.fit(model, &shown);
    }

    /// Wears `look` over all others until the next call. Editors show a look this way while it is being changed.
    pub fn hold(&mut self, look: Change) {
        self.held = look;
        self.redraw();
    }

    /// Reports something that happened in the game and returns the sounds to play.
    ///
    /// For events `value` is the strength: damage as a share of full health. For states it is 1 when the state
    /// starts and 0 when it ends.
    pub fn trigger(&mut self, trigger: Trigger, value: f32) -> Vec<String> {
        let avatar = self.avatar.clone();
        let mut sounds = Vec::new();
        for (i, reaction) in avatar.manifest.reactions.values().enumerate() {
            if reaction.on != trigger || reaction.tier.is_some_and(|tier| tier != Tier::of(value)) {
                continue;
            }
            let was_active = self.reactions[i] > 0.0;
            self.reactions[i] = match (trigger.is_state(), value > 0.0) {
                (true, true) => f32::INFINITY,
                (true, false) => 0.0,
                (false, _) => reaction.seconds,
            };
            let starts = self.reactions[i] > 0.0 && !(trigger.is_state() && was_active);
            if starts && !reaction.play.is_empty() {
                sounds.push(reaction.play[self.random() as usize % reaction.play.len()].clone());
            }
        }
        self.redraw();
        sounds
    }

    /// Moves the avatar to `pose` and recomputes the vertices.
    ///
    /// `root` places the character in the game's world, which makes springs react to movement.
    /// Without a pose the avatar moves by itself, as [`Instance::stance`] says.
    pub fn update(&mut self, pose: Option<&Pose>, root: Mat4, dt: f32) {
        self.time += dt;
        self.gait.advance(self.stance, dt);
        self.expire_reactions(dt);
        self.ease_shapes(dt);
        self.hold_pose();
        let ears = if self.has_face { Vec2::ZERO } else { self.mood().ears() };
        self.ears = self.ears.lerp(ears, 1.0 - (-dt / EARS_EASE).exp());
        let model = &self.avatar.model;
        let size = Mat4::from_scale(Vec3::splat(self.scale));
        self.turns = self.retarget.apply(&self.rig, model, pose, &self.gait, self.struck.as_ref(), &mut self.globals);
        if self.head != 1.0 {
            enlarge_head(model, &mut self.globals, self.head);
        }
        if self.ears.length() > 0.01 {
            lay_ears(model, &mut self.globals, &self.ear_bones, self.ears);
        }
        let wanted = self.tail.map(|ways| ways.map(|way| self.rig.basis.axes * way));
        if let Some(ways) = self.strike.as_ref().and_then(|strike| strike.tail()).or(wanted) {
            let ways = ways.map(|way| way.normalize_or(Vec3::NEG_Z));
            lay_tail(model, &mut self.globals, &self.tail_bones, ways);
        }
        self.springs.update(model, &mut self.globals, self.rig.basis.import(root) * size, self.swing, dt);
        self.skin(self.rig.basis.exporter() * size);
        self.mirror(root);
    }

    pub fn vertices(&self) -> &[Vertex] {
        &self.vertices
    }

    pub fn draws(&self) -> &[Draw] {
        &self.draws
    }

    /// Changes whenever [`Instance::draws`] does.
    pub fn look(&self) -> u32 {
        self.look
    }

    /// Matrix of every bone in the current pose, relative to the model and in engine space.
    pub fn bones(&self) -> &[Mat4] {
        &self.globals
    }

    /// Where a bone is in the game's model space, turned as far as it turned from the rig's rest pose.
    /// Games put held items here.
    pub fn bone(&self, bone: HumanBone) -> Option<Mat4> {
        let mut place = self.retarget.locate(&self.avatar.model, &self.globals, &self.turns, bone)?;
        place.w_axis = (place.w_axis.truncate() * self.scale).extend(1.0);
        Some(self.rig.basis.export(place))
    }

    /// The way from the joint of the head to the eyes while the avatar looks ahead, in the game's model space.
    pub fn eyes(&self) -> Option<Vec3> {
        self.eyes.map(|eyes| self.rig.basis.exporter().transform_vector3(eyes * self.scale * self.head))
    }

    /// From where the avatar sees its own muzzle, in the same way as [`Self::eyes`], and how far its tip is below the horizon there, in
    /// radians. None for a flat face.
    pub fn muzzle(&self) -> Option<(Vec3, f32)> {
        let sight = self.avatar.model.muzzle.as_ref()?;
        let size = self.scale * self.head * self.retarget.head_size(&self.rig);
        Some((self.rig.basis.exporter().transform_vector3(sight.eyes * size), sight.dip))
    }

    /// The scale at which the avatar is as tall as the game's own character.
    pub fn game_scale(&self) -> f32 {
        self.retarget.fit
    }

    fn active(&self) -> impl Iterator<Item = &Change> {
        let toggles = self.avatar.toggles.iter().zip(&self.toggles).filter(|(_, on)| **on).map(|(change, _)| change);
        let reactions =
            self.avatar.reactions.iter().zip(&self.reactions).filter(|(_, left)| **left > 0.0).map(|(change, _)| change);
        toggles.chain(reactions).chain([&self.held])
    }

    fn expire_reactions(&mut self, dt: f32) {
        let mut ended = false;
        for left in self.reactions.iter_mut().filter(|left| **left > 0.0) {
            *left -= dt;
            ended |= *left <= 0.0;
        }
        if ended {
            self.redraw();
        }
    }

    /// Rebuilds the draw list from the active looks; later looks win.
    fn redraw(&mut self) {
        let model = &self.avatar.model;
        let mut visible: Vec<bool> = self.avatar.optional.iter().map(|optional| !optional).collect();
        let mut materials: Vec<usize> = (0..model.materials.len()).collect();
        for change in self.active() {
            change.show.iter().for_each(|&part| visible[part] = true);
            change.hide.iter().for_each(|&part| visible[part] = false);
            change.materials.iter().for_each(|&(from, to)| materials[from] = to);
        }
        let mut draws = Vec::new();
        for (part, _) in model.parts.iter().zip(visible).filter(|(_, visible)| *visible) {
            for (range, views) in part.regions.iter().zip(view::OF_REGION) {
                if !range.is_empty() {
                    draws.push(Draw {
                        first_index: range.start,
                        index_count: range.end - range.start,
                        material: materials[part.material] as u32,
                        views,
                    });
                }
            }
        }
        if draws != self.draws {
            for vertex in self.metal.drain(..).map(|vertex| vertex as usize) {
                self.vertices[vertex].uv = model.vertices[vertex].uv.into();
            }
            let metal = draws.iter().filter(|draw| model.materials[draw.material as usize].shading == Shading::Metal);
            let corners = metal.flat_map(|draw| &model.indices[draw.first_index as usize..][..draw.index_count as usize]);
            self.metal = corners.copied().collect::<BTreeSet<_>>().into_iter().collect();
            self.draws = draws;
            self.struck = None;
            self.look = self.look.wrapping_add(1);
        }
    }

    fn ease_shapes(&mut self, dt: f32) {
        let mut targets = vec![0.0f32; self.weights.len()];
        self.active().flat_map(|change| &change.shapes).for_each(|&(shape, weight)| targets[shape] = weight);
        // Clothes have shapes, too. Only another face is in the way.
        let shapes = &self.avatar.model.shapes;
        let is_face = |i: usize| self.holds_eyes[i] || FACES.contains(&shapes[i].name.as_str());
        self.has_face = (0..targets.len()).any(|i| targets[i] != 0.0 && is_face(i));
        if !self.has_face {
            let place = |name: &str| shapes.iter().position(|shape| shape.name == name);
            let sets = self.mood().shapes().iter();
            let found =
                sets.map(|set| set.iter().map(|(name, weight)| Some((place(name)?, *weight))).collect::<Option<Vec<_>>>());
            found.flatten().next().into_iter().flatten().for_each(|(shape, weight)| targets[shape] = weight);
        }
        if let Some(blink) = self.blink {
            let shut = self.time - self.next_blink;
            if shut > BLINK {
                self.next_blink = self.time + 1.5 + (self.random() % 4000) as f32 / 1000.0;
            } else if shut > 0.0 && targets.iter().zip(&self.holds_eyes).all(|(weight, holds)| *weight == 0.0 || !holds) {
                targets[blink] = 1.0;
            }
        }
        if let Some(mouth) = self.mouth {
            targets[mouth] = targets[mouth].max(self.strike.as_ref().map_or(self.speech, |strike| strike.mouth).clamp(0.0, 1.0));
        }
        let ease = 1.0 - (-dt / EASE).exp();
        let mut changed = false;
        for (weight, target) in self.weights.iter_mut().zip(targets) {
            let next = if (target - *weight).abs() < 0.002 { target } else { *weight + (target - *weight) * ease };
            changed |= next != *weight;
            *weight = next;
        }
        if changed {
            self.reshape();
        }
    }

    fn reshape(&mut self) {
        let model = &self.avatar.model;
        for (shaped, vertex) in self.shaped.iter_mut().zip(&model.vertices) {
            *shaped = (vertex.position, vertex.normal);
        }
        for (shape, &weight) in model.shapes.iter().zip(&self.weights).filter(|(_, weight)| **weight != 0.0) {
            for delta in &shape.deltas {
                let (position, normal) = &mut self.shaped[delta.vertex as usize];
                *position += delta.position * weight;
                *normal += delta.normal * weight;
            }
        }
    }

    fn skin(&mut self, to_game: Mat4) {
        let model = &self.avatar.model;
        let palette: Vec<Mat4> =
            model.bones.iter().zip(&self.globals).map(|(bone, global)| to_game * *global * bone.rest.inverse()).collect();
        for ((out, vertex), (position, normal)) in self.vertices.iter_mut().zip(&model.vertices).zip(&self.shaped) {
            let mut bone = palette[vertex.joints[0] as usize];
            if vertex.weights[0] < 1.0 {
                bone *= vertex.weights[0];
                for k in 1..4 {
                    bone += palette[vertex.joints[k] as usize] * vertex.weights[k];
                }
            }
            out.position = bone.transform_point3(*position).into();
            out.normal = bone.transform_vector3(*normal).normalize_or_zero().into();
        }
    }

    fn mirror(&mut self, root: Mat4) {
        if self.metal.is_empty() {
            return;
        }
        let basis = &self.rig.basis;
        let ahead = Mat4::from_translation(Vec3::new(0.0, 1.0, 4.0)) * Mat4::from_rotation_y(PI);
        let camera = self.camera.map_or(ahead, |camera| basis.import(root).inverse() * camera);
        let seen = camera.inverse() * basis.exporter().inverse();
        for &vertex in &self.metal {
            let vertex = &mut self.vertices[vertex as usize];
            let normal = seen.transform_vector3(vertex.normal.into()).normalize_or_zero();
            vertex.uv = mirrored(seen.transform_point3(vertex.position.into()), normal);
        }
    }

    fn random(&mut self) -> u32 {
        self.random ^= self.random << 13;
        self.random ^= self.random >> 17;
        self.random ^= self.random << 5;
        self.random
    }
}

/// Turns ears about their joints, back and to the sides as far as `by` says.
fn lay_ears(model: &Model, globals: &mut [Mat4], ears: &[(usize, bool)], by: Vec2) {
    let Some(head) = model.human[HumanBone::Head] else { return };
    let turn = |of: Mat4| of.to_scale_rotation_translation().1;
    let facing = turn(globals[head]) * turn(model.bones[head].rest).inverse();
    for &(ear, on_left) in ears {
        let out = Quat::from_rotation_z(if on_left { -by.y } else { by.y });
        let joint = globals[ear].w_axis.truncate();
        let about_head = facing * (Quat::from_rotation_x(-by.x) * out) * facing.inverse();
        let about_joint = Mat4::from_translation(joint) * Mat4::from_quat(about_head) * Mat4::from_translation(-joint);
        let mut carried = vec![false; globals.len()];
        for (i, bone) in model.bones.iter().enumerate().skip(ear) {
            carried[i] = i == ear || bone.parent.is_some_and(|parent| carried[parent]);
            if carried[i] {
                globals[i] = about_joint * globals[i];
            }
        }
    }
}

/// Bends a tail so that it goes along the first of the `ways` where it begins and along the second one where it ends.
fn lay_tail(model: &Model, globals: &mut [Mat4], tail: &[(usize, f32, Vec3)], ways: [Vec3; 2]) {
    for &(bone, place, rest) in tail {
        let Some(parent) = model.bones[bone].parent else { continue };
        let still = globals[parent] * model.bones[bone].local.matrix();
        let (size, ..) = still.to_scale_rotation_translation();
        let (_, turn, _) = model.bones[bone].rest.to_scale_rotation_translation();
        let way = ways[0].lerp(ways[1], place).normalize_or(ways[0]);
        globals[bone] =
            Mat4::from_scale_rotation_translation(size, Quat::from_rotation_arc(rest, way) * turn, still.w_axis.truncate());
    }
    // What hangs on a tail without being a part of it, such as a bow, stays with it.
    let moved: BTreeSet<usize> = tail.iter().map(|(bone, ..)| *bone).collect();
    let mut carried = vec![false; globals.len()];
    for (i, bone) in model.bones.iter().enumerate() {
        carried[i] = !moved.contains(&i) && bone.parent.is_some_and(|parent| carried[parent] || moved.contains(&parent));
        if let (true, Some(parent)) = (carried[i], bone.parent) {
            globals[i] = globals[parent] * bone.local.matrix();
        }
    }
}

fn enlarge_head(model: &Model, globals: &mut [Mat4], size: f32) {
    let Some(head) = model.human[HumanBone::Head] else { return };
    let joint = globals[head].w_axis.truncate();
    let about_joint = Mat4::from_translation(joint) * Mat4::from_scale(Vec3::splat(size)) * Mat4::from_translation(-joint);
    let mut carried = vec![false; globals.len()];
    for (i, bone) in model.bones.iter().enumerate() {
        carried[i] = i == head || bone.parent.is_some_and(|parent| carried[parent]);
        if carried[i] {
            globals[i] = about_joint * globals[i];
        }
    }
}
