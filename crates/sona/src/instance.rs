//! One character in a scene: its pose, its look and the triangles to draw.

use std::sync::Arc;

use glam::{Mat4, Vec3};

use crate::Avatar;
use crate::gait::{Gait, Stance};
use crate::human::{HUMAN_BONES, HumanBone};
use crate::look::Change;
use crate::manifest::{Tier, Trigger};
use crate::pose::{Pose, Retarget, Rig, Turns};
use crate::spring::Springs;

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

    /// The views each [`Region`](crate::model::Region) appears in.
    pub(super) const OF_REGION: [u32; 4] =
        [FULL | HEADLESS, FULL, FULL | HEADLESS | ARMS | LEFT_ARM, FULL | HEADLESS | ARMS | RIGHT_ARM];
}

/// Time constant of blend shape transitions, in seconds.
const EASE: f32 = 0.06;
const BLINK: f32 = 0.16;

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
    gait: Gait,
    time: f32,
    toggles: Vec<bool>,
    /// Seconds each reaction still lasts.
    reactions: Vec<f32>,
    /// A look worn over all others.
    held: Change,
    weights: Vec<f32>,
    blink: Option<usize>,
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
    /// Counts the changes of `draws`.
    look: u32,
}

impl Instance {
    pub fn new(avatar: Arc<Avatar>, rig: Arc<Rig>) -> Self {
        let model = &avatar.model;
        let mut instance = Self {
            retarget: Retarget::new(&rig, model),
            scale: 1.0,
            stance: Stance::default(),
            speech: 0.0,
            gait: Gait::default(),
            time: 0.0,
            toggles: avatar.manifest.toggles.values().map(|toggle| toggle.on).collect(),
            reactions: vec![0.0; avatar.reactions.len()],
            held: Change::default(),
            weights: vec![0.0; model.shapes.len()],
            blink: model.shapes.iter().position(|shape| shape.name == "blink"),
            mouth: model.shapes.iter().position(|shape| shape.name == "aa"),
            next_blink: 2.0,
            random: 0x9E37_79B9,
            globals: Vec::new(),
            turns: [None; HUMAN_BONES],
            springs: Springs::default(),
            shaped: model.vertices.iter().map(|v| (v.position, v.normal)).collect(),
            vertices: model.vertices.iter().map(|v| Vertex { uv: v.uv.into(), ..Vertex::default() }).collect(),
            draws: Vec::new(),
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
        self.gait = old.gait;
        self.time = old.time;
        self.next_blink = old.next_blink;
        self.springs = old.springs;
        self.look = old.look.wrapping_add(1);
        self.redraw();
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
        let model = &self.avatar.model;
        let size = Mat4::from_scale(Vec3::splat(self.scale));
        self.turns = self.retarget.apply(&self.rig, model, pose, &self.gait, &mut self.globals);
        self.springs.update(model, &mut self.globals, self.rig.basis.import(root) * size, dt);
        self.skin(self.rig.basis.exporter() * size);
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
            self.draws = draws;
            self.look = self.look.wrapping_add(1);
        }
    }

    fn ease_shapes(&mut self, dt: f32) {
        let mut targets = vec![0.0f32; self.weights.len()];
        self.active().flat_map(|change| &change.shapes).for_each(|&(shape, weight)| targets[shape] = weight);
        if let Some(blink) = self.blink {
            let shut = self.time - self.next_blink;
            if shut > BLINK {
                self.next_blink = self.time + 1.5 + (self.random() % 4000) as f32 / 1000.0;
            } else if shut > 0.0 && targets.iter().all(|weight| *weight == 0.0) {
                targets[blink] = 1.0;
            }
        }
        if let Some(mouth) = self.mouth {
            targets[mouth] = targets[mouth].max(self.speech.clamp(0.0, 1.0));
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

    fn random(&mut self) -> u32 {
        self.random ^= self.random << 13;
        self.random ^= self.random >> 17;
        self.random ^= self.random << 5;
        self.random
    }
}
