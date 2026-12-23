//! Spring bones: ears, tails and cloth that lag behind, following the VRM 1.0 algorithm.

use glam::{Mat4, Quat, Vec3};

use crate::model::{Collider, Model};

/// The simulation runs at a fixed rate so that it looks the same at every frame rate.
const STEP: f32 = 1.0 / 60.0;
const MAX_STEPS: u32 = 4;
/// A character that moves further than this in one frame was teleported.
const TELEPORT: f32 = 3.0;

#[derive(Default)]
pub struct Springs {
    /// Current and previous world position of every joint's tail.
    tails: Vec<[Vec3; 2]>,
    root: Vec3,
    pending: f32,
}

impl Springs {
    /// Swings the joints away from where the pose left them. `globals` are relative to the model and `root` places the
    /// model in the world.
    pub fn update(&mut self, model: &Model, globals: &mut [Mat4], root: Mat4, dt: f32) {
        let joints: usize = model.springs.iter().map(|spring| spring.joints.len()).sum();
        if joints == 0 {
            return;
        }
        let place = root.w_axis.truncate();
        if self.tails.len() != joints || place.distance(self.root) > TELEPORT {
            self.tails = model
                .springs
                .iter()
                .flat_map(|spring| &spring.joints)
                .map(|joint| [(root * globals[joint.bone]).transform_point3(joint.tail); 2])
                .collect();
        }
        self.root = place;
        let parent = |bone: usize| model.bones[bone].parent;
        let locals: Vec<Mat4> = model
            .springs
            .iter()
            .flat_map(|spring| &spring.joints)
            .map(|joint| parent(joint.bone).map_or(Mat4::IDENTITY, |parent| globals[parent].inverse()) * globals[joint.bone])
            .collect();

        self.pending = (self.pending + dt).min(STEP * MAX_STEPS as f32);
        while self.pending >= STEP {
            self.pending -= STEP;
            self.simulate(model, &locals, globals, root, true);
        }
        self.simulate(model, &locals, globals, root, false);
        carry_children(model, globals);
    }

    /// Turns every joint toward its tail, after moving the tails when `advance` is set.
    fn simulate(&mut self, model: &Model, locals: &[Mat4], globals: &mut [Mat4], root: Mat4, advance: bool) {
        let to_model = root.inverse();
        let size = root.x_axis.truncate().length();
        let mut tails = self.tails.iter_mut().zip(locals);
        for spring in &model.springs {
            let colliders: Vec<Collider> = spring
                .colliders
                .iter()
                .map(|collider| {
                    let bone = root * globals[collider.bone];
                    let [from, to] = [collider.from, collider.to].map(|point| bone.transform_point3(point));
                    Collider { from, to, radius: collider.radius * size, ..*collider }
                })
                .collect();
            for (joint, (tail, local)) in spring.joints.iter().zip(&mut tails) {
                let parent = model.bones[joint.bone].parent.map_or(Mat4::IDENTITY, |parent| globals[parent]);
                let still = root * parent * *local;
                let head = still.w_axis.truncate();
                let rest = still.transform_vector3(joint.tail);
                let length = rest.length();
                if length.is_nan() || length < 1e-5 {
                    continue;
                }
                let on_bone = |point: Vec3| head + (point - head).normalize_or(rest / length) * length;
                if advance {
                    let [current, previous] = *tail;
                    let push = rest / length * joint.stiffness + joint.gravity;
                    let mut next = on_bone(current + (current - previous) * (1.0 - joint.drag) + push * STEP);
                    for collider in &colliders {
                        let radius = joint.radius * size + collider.radius;
                        let nearest = nearest_on_segment(next, collider.from, collider.to);
                        if next.distance_squared(nearest) < radius * radius {
                            next = on_bone(nearest + (next - nearest).normalize_or(rest / length) * radius);
                        }
                    }
                    *tail = [next, current];
                }
                let turn = Quat::from_rotation_arc(rest / length, (on_bone(tail[0]) - head) / length);
                let about_head = Mat4::from_translation(head) * Mat4::from_quat(turn) * Mat4::from_translation(-head);
                globals[joint.bone] = to_model * about_head * still;
            }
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

fn nearest_on_segment(point: Vec3, from: Vec3, to: Vec3) -> Vec3 {
    let along = to - from;
    let length = along.length_squared();
    if length == 0.0 { from } else { from + along * ((point - from).dot(along) / length).clamp(0.0, 1.0) }
}
