//! Spring bones: ears, tails and cloth that lag behind.
//!
//! They move as VRChat's PhysBones do, step by step. Spring bones of VRM become the same joints, see [`Joint::from_vrm`].

use glam::{Mat4, Quat, Vec3};

use crate::model::{Collider, Joint, Limit, Model, Reach, Spring, Surface};

/// The simulation runs at a fixed rate so that it looks the same at every frame rate.
const STEP: f32 = 1.0 / 60.0;
const MAX_STEPS: u32 = 4;
/// A character that moves further than this in one frame was teleported.
const TELEPORT: f32 = 3.0;
/// Places along a bone that can touch a collider.
const PLACES: u32 = 8;
/// The most that things pull a joint in one step, compared to its length.
const PULL: f32 = 4.0;

#[derive(Default)]
pub struct Springs {
    joints: Vec<State>,
    /// Every bone in the world as the pose of the last frame had it.
    bones: Vec<Mat4>,
    place: Vec3,
    /// Where the character and what each spring hangs on were in the last step.
    stepped: Vec3,
    holders: Vec<Mat4>,
    pending: f32,
}

#[derive(Clone, Copy)]
struct State {
    /// The swinging end in the world with the way to it from the beginning, and how far it moves in a step.
    tail: Vec3,
    along: Vec3,
    speed: Vec3,
    /// How the joint is turned away from its place after the last two steps. Frames in between show something in between.
    turns: [Quat; 2],
}

/// What a joint hangs on, with everything between them.
struct Link {
    /// The joint above it, or a bone that does not swing.
    above: Result<usize, Option<usize>>,
    local: Mat4,
}

impl Springs {
    /// Swings the joints away from where the pose left them. `globals` are relative to the model and `root` places the
    /// model in the world. `swing` from 0 to 1 says how much of it shows. When no time has passed, this is another view of the
    /// same moment: it shows how the joints swing, and they do not notice.
    pub fn update(&mut self, model: &Model, globals: &mut [Mat4], root: Mat4, swing: f32, dt: f32) {
        let joints = || model.springs.iter().flat_map(|spring| &spring.joints);
        if joints().next().is_none() {
            return;
        }
        let links = links(model, globals);
        let known = self.joints.len() == joints().count()
            && self.bones.len() == globals.len()
            && self.holders.len() == model.springs.len();
        if !known || dt > 0.0 {
            self.advance(model, &links, globals, root, known, dt);
        }

        let shown = (self.pending / STEP).min(1.0);
        let mut turned: Vec<Mat4> = Vec::with_capacity(links.len());
        for ((joint, link), State { turns: [old, new], .. }) in joints().zip(&links).zip(&self.joints) {
            let turn = Quat::IDENTITY.slerp(old.slerp(*new, shown), swing);
            turned.push(link.hang(&turned, globals) * Mat4::from_quat(turn));
            globals[joint.bone] = *turned.last().expect("just added");
        }
        carry_children(model, globals);
    }

    /// Lets time pass. A character that is not `known` starts at rest.
    fn advance(&mut self, model: &Model, links: &[Link], globals: &[Mat4], root: Mat4, known: bool, dt: f32) {
        let bones: Vec<Mat4> = globals.iter().map(|global| root * *global).collect();
        let place = root.w_axis.truncate();
        if !known || place.distance(self.place) > TELEPORT {
            let still = |joint: &Joint| State {
                tail: bones[joint.bone].transform_point3(joint.tail),
                along: bones[joint.bone].transform_vector3(joint.tail),
                speed: Vec3::ZERO,
                turns: [Quat::IDENTITY; 2],
            };
            self.joints = model.springs.iter().flat_map(|spring| &spring.joints).map(still).collect();
            self.holders = model.springs.iter().map(|spring| bones[holder(model, spring)]).collect();
            self.bones.clone_from(&bones);
            (self.place, self.stepped, self.pending) = (place, place, 0.0);
        }

        // Steps fall between two frames, so each sees the character where it was at that time.
        let steps = ((self.pending + dt) / STEP) as u32;
        for step in 1..=steps.min(MAX_STEPS) {
            let at = if steps > MAX_STEPS { step as f32 / MAX_STEPS as f32 } else { (step as f32 * STEP - self.pending) / dt };
            let at = at.clamp(0.0, 1.0);
            let between: Vec<Mat4> = self.bones.iter().zip(&bones).map(|(old, new)| *old + (*new - *old) * at).collect();
            self.step(model, links, &between, self.place.lerp(place, at), root.x_axis.truncate().length());
        }
        self.pending = if steps > MAX_STEPS { 0.0 } else { (self.pending + dt - steps as f32 * STEP).max(0.0) };
        self.bones = bones;
        self.place = place;
    }

    fn step(&mut self, model: &Model, links: &[Link], bones: &[Mat4], place: Vec3, size: f32) {
        let walked = place - self.stepped;
        self.stepped = place;
        let mut turned: Vec<Mat4> = Vec::with_capacity(links.len());
        let mut states = self.joints.iter_mut();
        for (spring, held) in model.springs.iter().zip(&mut self.holders) {
            let holder = bones[holder(model, spring)];
            let moved = Some(holder * held.inverse()).filter(|moved| moved.is_finite()).unwrap_or(Mat4::IDENTITY);
            *held = holder;
            let colliders: Vec<Collider> =
                spring.colliders.iter().map(|collider| collider.placed(bones[collider.bone], size)).collect();
            for (joint, state) in spring.joints.iter().zip(&mut states) {
                let still = links[turned.len()].hang(&turned, bones);
                let head = still.w_axis.truncate();
                let rest = still.transform_vector3(joint.tail);
                let length = rest.length();
                if !(length > 1e-5 && length.is_finite()) {
                    turned.push(still);
                    continue;
                }
                let on_bone = |point: Vec3| head + (point - head).normalize_or(rest / length) * length;
                let mut old = state.tail + walked * spring.calm;
                old += (moved.transform_point3(old) - old) * spring.follow;

                if !old.is_finite() {
                    old = head + rest;
                    state.speed = Vec3::ZERO;
                }

                let to_bone = still.inverse();
                let mut gravity = joint.gravity * length;
                if joint.falloff > 0.0 && gravity != Vec3::ZERO {
                    let [now, usual] =
                        [Mat4::from_quat(state.turns[1].inverse()) * to_bone, model.bones[joint.bone].rest.inverse()]
                            .map(|to_bone| to_bone.transform_vector3(gravity).normalize_or_zero());
                    gravity *= 1.0 - joint.falloff * now.dot(usual).max(0.0);
                }
                let held = head + state.along.normalize_or(rest / length) * length;
                state.speed =
                    state.speed * (1.0 - joint.drag) + (head + rest - old) * joint.pull + (held - old) * joint.hold + gravity;
                let mut tail = on_bone(old + state.speed);
                for collider in &colliders {
                    tail = on_bone(collider.push(head, tail, joint.radius * size));
                }
                let straight = joint.tail.normalize();
                let mut aim = to_bone.transform_vector3(tail - head).normalize_or(straight);
                if let Some(limit) = &joint.limit {
                    aim = limit.hold(aim);
                    tail = on_bone(head + still.transform_vector3(aim));
                }
                (state.tail, state.along) = (tail, tail - head);
                state.turns = [state.turns[1], Quat::from_rotation_arc(straight, aim)];
                turned.push(still * Mat4::from_quat(state.turns[1]));
            }
        }
    }
}

/// The bone that a spring hangs on.
fn holder(model: &Model, spring: &Spring) -> usize {
    spring.joints.first().map_or(0, |joint| model.bones[joint.bone].parent.unwrap_or(joint.bone))
}

fn links(model: &Model, globals: &[Mat4]) -> Vec<Link> {
    let mut joint_of = vec![None; model.bones.len()];
    let mut links = Vec::new();
    for (i, joint) in model.springs.iter().flat_map(|spring| &spring.joints).enumerate() {
        let parent = model.bones[joint.bone].parent;
        let mut above = parent;
        while let Some(bone) = above.filter(|bone| joint_of[*bone].is_none()) {
            above = model.bones[bone].parent;
        }
        let from = above.or(parent).map_or(Mat4::IDENTITY, |bone| globals[bone]);
        let above = above.and_then(|bone: usize| joint_of[bone]).ok_or(parent);
        let local = from.inverse() * globals[joint.bone];
        links.push(Link { above, local: if local.is_finite() { local } else { Mat4::IDENTITY } });
        joint_of[joint.bone] = Some(i);
    }
    links
}

impl Link {
    fn hang(&self, joints: &[Mat4], bones: &[Mat4]) -> Mat4 {
        match self.above {
            Ok(joint) => joints[joint] * self.local,
            Err(Some(bone)) => bones[bone] * self.local,
            Err(None) => self.local,
        }
    }
}

/// Moves the bones that hang from joints without being joints themselves.
fn carry_children(model: &Model, globals: &mut [Mat4]) {
    let mut joint = vec![false; model.bones.len()];
    model.springs.iter().flat_map(|spring| &spring.joints).for_each(|j| joint[j.bone] = true);
    let mut moved = joint.clone();
    for (i, bone) in model.bones.iter().enumerate() {
        if let Some(parent) = bone.parent.filter(|&parent| moved[parent] && !joint[i]) {
            globals[i] = globals[parent] * bone.local.matrix();
            moved[i] = true;
        }
    }
}

impl Joint {
    /// A joint with the numbers of a VRM spring bone, which adds a push of a fixed length to every step.
    pub fn from_vrm(bone: usize, tail: Vec3, length: f32, stiffness: f32, drag: f32, gravity: Vec3) -> Self {
        let share = |number: f32| (number * STEP / length.max(1e-3)).clamp(0.0, 1e3);
        let push = share(stiffness);
        let gravity = gravity.normalize_or_zero() * share(gravity.length()).min(PULL) / (1.0 + push);
        Self {
            bone,
            tail,
            pull: push / (1.0 + push),
            drag: 1.0 - (1.0 - drag.clamp(0.0, 1.0)) / (1.0 + push),
            gravity,
            hold: 0.0,
            falloff: 0.0,
            radius: 0.0,
            limit: None,
        }
    }

    /// Stiffness, drag and gravity as VRM counts them, but as shares of the length. Physics of games are closer to these.
    pub fn pushes(&self) -> (f32, f32, Vec3) {
        let rest = (1.0 - self.pull).max(0.05);
        (self.pull / rest, (1.0 - (1.0 - self.drag) / rest).max(0.0), self.gravity / rest)
    }
}

impl Limit {
    /// The direction next to `aim` that is allowed. Both are relative to the bone.
    fn hold(&self, aim: Vec3) -> Vec3 {
        let aim = self.axes.inverse() * aim;
        let held = match self.reach {
            Reach::Cone(angle) if aim.y.clamp(-1.0, 1.0).acos() > angle => {
                Vec3::Y * angle.cos() + Vec3::new(aim.x, 0.0, aim.z).normalize_or(Vec3::X) * angle.sin()
            }
            Reach::Cone(_) => aim,
            Reach::Hinge(angle) => sphere(aim.z.atan2(aim.y).clamp(-angle, angle), 0.0),
            Reach::Window([along, across]) => {
                sphere(aim.z.atan2(aim.y).clamp(-along, along), aim.x.clamp(-1.0, 1.0).asin().clamp(-across, across))
            }
        };
        self.axes * held
    }
}

/// The direction that is turned from Y toward Z, and from there toward X.
fn sphere(along: f32, across: f32) -> Vec3 {
    Vec3::new(across.sin(), across.cos() * along.cos(), across.cos() * along.sin())
}

impl Collider {
    fn placed(&self, bone: Mat4, size: f32) -> Self {
        let [from, to] = [self.from, self.to].map(|point| bone.transform_point3(point));
        Self { from, to, radius: self.radius * size, ..*self }
    }

    /// Moves the end of a bone so that the bone does not reach into this.
    fn push(&self, head: Vec3, tail: Vec3, radius: f32) -> Vec3 {
        let out = |point: Vec3, core: Vec3, distance: f32| {
            let away = point - core;
            if away.length() < distance {
                away.normalize_or((tail - head).normalize_or(Vec3::Y)) * (distance - away.length())
            } else {
                Vec3::ZERO
            }
        };
        match self.surface {
            Surface::Outside { whole_bones } => {
                let push = |point: Vec3| out(point, nearest_on_segment(point, self.from, self.to), self.radius + radius);
                // Without a thickness, bones are only their ends.
                if !whole_bones || radius == 0.0 {
                    return tail + push(tail);
                }
                // The nearer to the beginning of the bone, the less turning it helps. The place that needs the most decides.
                let places = (1..=PLACES).map(|place| place as f32 / PLACES as f32);
                let pushes = places.map(|place| push(head.lerp(tail, place)) * place);
                tail + pushes.max_by(|a, b| a.length_squared().total_cmp(&b.length_squared())).unwrap_or(Vec3::ZERO)
            }
            Surface::Inside => {
                let core = nearest_on_segment(tail, self.from, self.to);
                core + (tail - core).clamp_length_max((self.radius - radius).max(0.0))
            }
            Surface::Plane => {
                let up = (self.to - self.from).normalize_or_zero();
                tail + up * (radius - (tail - self.from).dot(up)).max(0.0)
            }
        }
    }
}

fn nearest_on_segment(point: Vec3, from: Vec3, to: Vec3) -> Vec3 {
    let along = to - from;
    let length = along.length_squared();
    if length == 0.0 { from } else { from + along * ((point - from).dot(along) / length).clamp(0.0, 1.0) }
}
