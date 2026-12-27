//! Finds the bones that an author's physics move, and turns its numbers into joints.

use std::collections::HashSet;
use std::f32::consts::PI;

use glam::{EulerRot, Quat, Vec3};

use crate::HumanBone;
use crate::manifest::{Along, ColliderSettings, ColliderShape, Fork, Limit as LimitSettings, LimitShape, SpringSettings};
use crate::model::{Collider, Joint, Limit, Model, Reach, Spring, Surface};

/// Metres that the last bone of a chain is long if nothing tells.
const END: f32 = 0.07;
/// A joint that is pulled this much hangs straight down in any case.
const GRAVITY: f32 = 4.0;

/// A bone of a chain with its swinging end, and its place in the chain from 0 to 1.
pub struct Segment {
    pub bone: usize,
    pub tail: Vec3,
    pub place: f32,
}

/// The bones that swing with `root`. Those that are marked in `begins` belong to other chains, but this one still parts where they
/// begin, and its length counts to their ends.
pub fn segments(model: &Model, root: usize, settings: &SpringSettings, begins: &[bool]) -> Vec<Segment> {
    let count = model.bones.len();
    let mut inside = vec![false; count];
    let mut depth: Vec<Option<usize>> = vec![None; count];
    let carries = carriers(model);
    let skip: HashSet<&str> = settings.skip.iter().map(String::as_str).collect();
    // How many bones hang on each one, where the first of them is, and the sum of all their places.
    let mut children = vec![(0u32, Vec3::ZERO, Vec3::ZERO); count];
    (depth[root], inside[root]) = (Some(0), true);
    for (i, bone) in model.bones.iter().enumerate().skip(root + 1) {
        let Some((parent, above)) = bone.parent.and_then(|parent| Some((parent, depth[parent]?))) else { continue };
        if !carries[i] && !skip.contains(&bone.name.as_str()) {
            depth[i] = Some(above + 1);
            inside[i] = inside[parent] && !begins[i];
            let (count, first, sum) = &mut children[parent];
            if *count == 0 {
                *first = bone.local.position;
            }
            (*count, *sum) = (*count + 1, *sum + bone.local.position);
        }
    }
    let tail = |bone: usize| match (children[bone], settings.fork) {
        _ if carries[bone] => Vec3::ZERO,
        ((0, ..), _) => settings.end.map_or_else(|| straight_on(model, bone), Vec3::from),
        ((1, only, _), _) => only,
        ((_, first, _), Fork::First) => first,
        (_, Fork::Still) => Vec3::ZERO,
        ((count, _, sum), Fork::Middle) => sum / count as f32,
    };
    let all = (root..count).filter_map(|bone| Some(Segment { bone, tail: tail(bone), place: depth[bone]? as f32 }));
    let mut found: Vec<Segment> = all.collect();
    let last = found.iter().filter(|segment| segment.tail != Vec3::ZERO).map(|segment| segment.place).fold(1.0, f32::max);
    found.retain(|segment| inside[segment.bone]);
    found.iter_mut().for_each(|segment| segment.place /= last);
    found
}

/// The end of a bone without children, in its own direction.
fn straight_on(model: &Model, bone: usize) -> Vec3 {
    let local = &model.bones[bone].local;
    local.rotation.inverse() * local.position.normalize_or(Vec3::Y) * END
}

/// Human bones and those they hang on. Jaws are not among them: many models have one that is really a strand of hair.
fn carriers(model: &Model) -> Vec<bool> {
    let mut carries = vec![false; model.bones.len()];
    for &human in HumanBone::ALL.iter().filter(|human| **human != HumanBone::Jaw) {
        let mut next = model.human[human];
        while let Some(bone) = next.filter(|bone| !std::mem::replace(&mut carries[*bone], true)) {
            next = model.bones[bone].parent;
        }
    }
    carries
}

pub fn spring(model: &Model, root: usize, settings: &SpringSettings, begins: &[bool], colliders: Vec<Collider>) -> Spring {
    let joint = |Segment { bone, tail, place }| {
        let share = |along: &Along| along.at(place).clamp(0.0, 1.0);
        Joint {
            bone,
            tail,
            pull: share(&settings.stiffness),
            drag: share(&settings.drag),
            hold: share(&settings.hold),
            gravity: Vec3::NEG_Y * settings.gravity.at(place).clamp(-GRAVITY, GRAVITY),
            falloff: share(&settings.falloff),
            radius: settings.radius.at(place).max(0.0),
            limit: settings.limit.as_ref().filter(|_| tail != Vec3::ZERO).map(|limit| limit.at(place, tail)),
        }
    };
    let joints = segments(model, root, settings, begins).into_iter().map(joint).collect();
    Spring { joints, colliders, calm: settings.calm.clamp(0.0, 1.0), follow: settings.follow.clamp(0.0, 1.0) }
}

impl LimitSettings {
    fn at(&self, place: f32, tail: Vec3) -> Limit {
        let angle = |along: &Along| along.at(place).to_radians().clamp(0.0, PI);
        let reach = match self.shape {
            LimitShape::Cone => Reach::Cone(angle(&self.angle)),
            LimitShape::Hinge => Reach::Hinge(angle(&self.angle)),
            LimitShape::Window => Reach::Window([angle(&self.angle), angle(&self.side).min(PI / 2.0)]),
        };
        let aim = tail.normalize_or(Vec3::Y);
        // Which way a half turn goes makes a difference for the other axes.
        let to_tail = if aim.y < -0.9999 { Quat::from_rotation_x(PI) } else { Quat::from_rotation_arc(Vec3::Y, aim) };
        Limit { reach, axes: to_tail * turned(self.rotation.each_ref().map(|angle| angle.at(place))) }
    }
}

pub fn collider(model: &Model, settings: &ColliderSettings) -> Option<Collider> {
    let bone = model.bone(&settings.bone)?;
    let middle = Vec3::from(settings.position);
    let up = turned(settings.rotation) * Vec3::Y;
    let (from, to, surface) = match settings.shape {
        ColliderShape::Plane => (middle, middle + up, Surface::Plane),
        shape => {
            let half = if shape == ColliderShape::Capsule { (settings.height / 2.0 - settings.radius).max(0.0) } else { 0.0 };
            let surface = if settings.inside { Surface::Inside } else { Surface::Outside { whole_bones: true } };
            (middle - up * half, middle + up * half, surface)
        }
    };
    Some(Collider { bone, from, to, radius: settings.radius.max(0.0), surface })
}

fn turned(degrees: [f32; 3]) -> Quat {
    let [x, y, z] = degrees.map(f32::to_radians);
    Quat::from_euler(EulerRot::XYZ, x, y, z)
}

/// Settings that make a chain move as `spring` of the model does. Its colliders stay with the model.
pub fn settings(model: &Model, spring: &Spring) -> SpringSettings {
    let along = |number: &dyn Fn(&Joint) -> f32| {
        let numbers: Vec<f32> = spring.joints.iter().map(|joint| (number(joint) * 1000.0).round() / 1000.0).collect();
        if numbers.iter().all(|number| *number == numbers[0]) { numbers[0].into() } else { Along::Changing(numbers) }
    };
    let Some(root) = spring.joints.first().map(|joint| joint.bone) else { return SpringSettings::default() };
    // What hangs on the chain without being a part of it stays out.
    let joint = |bone: usize| spring.joints.iter().find(|joint| joint.bone == bone);
    let mut ends = Vec::new();
    let mut skip = Vec::new();
    for (i, bone) in model.bones.iter().enumerate().skip(root + 1).filter(|(i, _)| joint(*i).is_none()) {
        let Some(parent) = bone.parent else { continue };
        if joint(parent).is_some_and(|above| above.tail.distance(bone.local.position) < 1e-4) {
            ends.push(i);
        } else if joint(parent).is_some() || ends.contains(&parent) {
            skip.push(bone.name.clone());
        }
    }
    SpringSettings {
        bone: model.bones[root].name.clone(),
        skip,
        stiffness: along(&|joint| joint.pull),
        drag: along(&|joint| joint.drag),
        hold: along(&|joint| joint.hold),
        gravity: along(&|joint| -joint.gravity.y),
        radius: along(&|joint| joint.radius),
        calm: spring.calm,
        follow: spring.follow,
        end: (!ends.is_empty()).then_some([0.0; 3]),
        ..SpringSettings::default()
    }
}

/// Whether all numbers make sense. One that does not would spread over the whole chain.
pub fn is_sound(spring: &Spring) -> bool {
    let joints = spring.joints.iter().all(|joint| {
        joint.tail.is_finite()
            && joint.gravity.is_finite()
            && joint.radius.is_finite()
            && joint.limit.is_none_or(|limit| limit.axes.is_finite())
    });
    let mut colliders = spring.colliders.iter();
    joints && colliders.all(|collider| collider.from.is_finite() && collider.to.is_finite() && collider.radius.is_finite())
}
