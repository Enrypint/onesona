//! Poses for pictures: somebody sits by a fire or hugs their knees. A description says where hands and feet are, and every avatar
//! gets there with its own proportions and without a limb inside another one.

use std::collections::HashSet;
use std::f32::consts::PI;

use glam::{EulerRot, Mat3, Quat, Vec3};
use serde::Deserialize;

use crate::human::{HUMAN_BONES, HumanBone};
use crate::instance::Mood;
use crate::model::{Model, TAIL};
use crate::pose::Turns;
use HumanBone::*;

/// Directions and places have X to the character's right, Y up and Z ahead. Angles are in degrees: a nod, a look to the right, and a
/// lean to the left. Every trunk angle starts from upright, not from the part below.
#[derive(Clone, Debug, Deserialize)]
pub struct Strike {
    /// How high the hips are, in lengths of a leg. Without it, somebody stands.
    pub seat: Option<f32>,
    pub trunk: Trunk,
    pub arms: Sides<Arm>,
    pub legs: Sides<Leg>,
    /// Where the tail goes at its beginning and at its end.
    pub tail: Option<[[f32; 3]; 2]>,
    #[serde(default)]
    pub mood: Mood,
    /// How far the mouth is open, from 0 to 1.
    #[serde(default)]
    pub mouth: f32,
    /// Where the eyes look, seen from the head.
    #[serde(default)]
    pub eyes: [f32; 2],
}

#[derive(Clone, Debug, Deserialize)]
pub struct Sides<T> {
    pub right: T,
    pub left: T,
}

#[derive(Clone, Debug, Deserialize)]
pub struct Trunk {
    pub hips: [f32; 3],
    pub chest: [f32; 3],
    pub head: [f32; 3],
}

#[derive(Clone, Debug, Deserialize)]
pub struct Arm {
    /// What the hand is near.
    pub at: Near,
    /// The way from there to the wrist, in lengths of an arm.
    pub by: [f32; 3],
    /// Where the elbow points.
    pub elbow: [f32; 3],
    #[serde(default)]
    pub wrist: [f32; 3],
    /// How far every joint of the fingers bends.
    #[serde(default = "relaxed")]
    pub curl: f32,
}

fn relaxed() -> f32 {
    22.0
}

#[derive(Clone, Debug, Deserialize)]
pub struct Leg {
    /// The way from below the hip to the sole on the ground, in lengths of a leg.
    pub foot: [f32; 3],
    pub knee: [f32; 3],
    #[serde(default)]
    pub turn: [f32; 3],
}

#[derive(Clone, Copy, Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Near {
    /// Below the hips.
    Ground,
    Hips,
    Chest,
    Chin,
    /// The shoulder of the same arm.
    Shoulder,
    RightKnee,
    LeftKnee,
    RightHand,
}

/// A pose as one avatar holds it.
#[derive(Clone)]
pub struct Struck {
    /// How far every bone turned from the avatar's own rest pose.
    pub turns: Turns,
    /// Where the hips are, above the ground at 0.
    pub hips: Vec3,
    /// What is left of limbs inside each other, in metres. For tests.
    pub overlap: f32,
}

/// A limb or a part of the trunk: a line with a thickness.
#[derive(Clone, Copy)]
struct Capsule {
    from: Vec3,
    to: Vec3,
    radius: f32,
}

/// Something with the same measures on both sides of the body: left and right.
type Pair<T> = [T; 2];

const LEFT: usize = 0;
const RIGHT: usize = 1;
const ARMS: Pair<[HumanBone; 3]> = [[LeftUpperArm, LeftLowerArm, LeftHand], [RightUpperArm, RightLowerArm, RightHand]];
const LEGS: Pair<[HumanBone; 3]> = [[LeftUpperLeg, LeftLowerLeg, LeftFoot], [RightUpperLeg, RightLowerLeg, RightFoot]];
const FINGERS: Pair<[[HumanBone; 3]; 4]> = [
    [
        [LeftIndexProximal, LeftIndexIntermediate, LeftIndexDistal],
        [LeftMiddleProximal, LeftMiddleIntermediate, LeftMiddleDistal],
        [LeftRingProximal, LeftRingIntermediate, LeftRingDistal],
        [LeftLittleProximal, LeftLittleIntermediate, LeftLittleDistal],
    ],
    [
        [RightIndexProximal, RightIndexIntermediate, RightIndexDistal],
        [RightMiddleProximal, RightMiddleIntermediate, RightMiddleDistal],
        [RightRingProximal, RightRingIntermediate, RightRingDistal],
        [RightLittleProximal, RightLittleIntermediate, RightLittleDistal],
    ],
];

/// Fur and wide sleeves may touch. This much of a thickness counts.
const FIRM: f32 = 0.85;
/// The changes to a pose that make room: for every arm the way of the hand and a turn of the elbow about the arm, the same for every
/// leg, and how far chest and head lean back.
const CHANGES: usize = 18;

/// Enough to know where a surface is. The search looks at every pair of them a thousand times.
const MOST_SPOTS: usize = 900;
const MOST_LOOSE: usize = 200;

/// The measures of an avatar that a pose depends on.
struct Frame<'a> {
    strike: &'a Strike,
    /// Where the human bones rest. Those that the avatar lacks are None.
    rest: [Option<Vec3>; HUMAN_BONES],
    /// Hips, spine, chest, upper chest, neck and head, as far as there are any.
    trunk: Vec<HumanBone>,
    arm: f32,
    leg: f32,
    sole: f32,
    /// Half the thickness of upper arm, lower arm and hand, then of thigh, shin and foot, then of the head.
    limbs: [f32; 7],
    hand: f32,
    foot: f32,
    /// Half the width and half the depth of hips and chest, and how far their middle is ahead of the bones.
    waist: [f32; 3],
    breast: [f32; 3],
    /// From the joint of the head to its middle.
    skull: Vec3,
    /// The surface of the avatar, and those of its spots that have to stay outside of the rest: lower arms, hands, shins and feet.
    surface: Vec<Spot>,
    loose: Vec<usize>,
    /// How far these are from each other.
    gap: f32,
}

/// A point on the skin or the clothes, seen from the joint that it hangs on.
struct Spot {
    limb: Limb,
    bone: HumanBone,
    place: Vec3,
    out: Vec3,
}

/// What a [`Spot`] belongs to. Limbs may bend against themselves, but nothing else may be inside of another one.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Limb {
    Trunk,
    Arm(usize),
    Leg(usize),
}

struct Shape {
    turns: [Quat; HUMAN_BONES],
    places: [Vec3; HUMAN_BONES],
    ground: f32,
}

impl Strike {
    /// Fits the pose to an avatar. `shown` says which vertices can be seen. Returns None for one without arms or legs.
    pub fn fit(&self, model: &Model, shown: &[bool]) -> Option<Struck> {
        let frame = Frame::new(self, model, shown)?;
        let changes = frame.make_room();
        let shape = frame.shape(&changes);
        let mut turns: Turns = [None; HUMAN_BONES];
        for &bone in HumanBone::ALL {
            let posed =
                frame.rest[bone as usize].is_some() && !matches!(bone, LeftShoulder | RightShoulder | Jaw | LeftToes | RightToes);
            let thumb = (LeftThumbMetacarpal as usize..=LeftThumbDistal as usize).contains(&(bone as usize))
                || (RightThumbMetacarpal as usize..=RightThumbDistal as usize).contains(&(bone as usize));
            turns[bone as usize] = (posed && !thumb).then_some(shape.turns[bone as usize]);
        }
        let hips = shape.places[Hips as usize] - Vec3::Y * shape.ground;
        Some(Struck { turns, hips, overlap: frame.overlaps(&shape).into_iter().fold(0.0, f32::max) })
    }

    /// The way of the tail in the engine's space.
    pub fn tail(&self) -> Option<[Vec3; 2]> {
        self.tail.map(|ways| ways.map(ahead))
    }
}

/// From a description, whose X goes to the right, to the engine, whose X goes to the left.
fn ahead(way: [f32; 3]) -> Vec3 {
    Vec3::new(-way[0], way[1], way[2])
}

fn turned(angles: [f32; 3]) -> Quat {
    let [nod, look, lean] = angles.map(f32::to_radians);
    Quat::from_euler(EulerRot::YXZ, -look, nod, -lean)
}

/// The turn that brings one pair of directions to another. Only the first of each pair is exact.
fn line_up(from: [Vec3; 2], to: [Vec3; 2]) -> Quat {
    let basis = |[main, other]: [Vec3; 2]| {
        let main = main.normalize_or(Vec3::Y);
        let side = (other - main * main.dot(other)).try_normalize().unwrap_or_else(|| main.any_orthonormal_vector());
        Mat3::from_cols(main, side, main.cross(side))
    };
    Quat::from_mat3(&(basis(to) * basis(from).transpose())).normalize()
}

/// The middle joint of a limb that goes from `root` to `end` and bends towards `hint`, and the end, which comes closer when it is too far.
fn bend(root: Vec3, end: Vec3, [upper, lower]: [f32; 2], hint: Vec3) -> (Vec3, Vec3) {
    let way = end - root;
    let far = way.length().clamp((upper - lower).abs() + 0.001, (upper + lower) * 0.999);
    let way = way.normalize_or(Vec3::NEG_Y);
    let along = (upper * upper - lower * lower + far * far) / (2.0 * far);
    let side = (hint - way * way.dot(hint)).try_normalize().unwrap_or_else(|| way.any_orthonormal_vector());
    (root + way * along + side * (upper * upper - along * along).max(0.0).sqrt(), root + way * far)
}

/// The shortest way between two lines.
fn distance(one: &Capsule, other: &Capsule) -> f32 {
    let (a, b, between) = (one.to - one.from, other.to - other.from, one.from - other.from);
    let (aa, bb, ab, ac, bc) = (a.dot(a).max(1e-9), b.dot(b).max(1e-9), a.dot(b), a.dot(between), b.dot(between));
    let steep = aa * bb - ab * ab;
    let mut s = if steep > 1e-9 { ((ab * bc - ac * bb) / steep).clamp(0.0, 1.0) } else { 0.0 };
    let t = ((ab * s + bc) / bb).clamp(0.0, 1.0);
    s = ((ab * t - ac) / aa).clamp(0.0, 1.0);
    (one.from + a * s).distance(other.from + b * t)
}

/// The value below which this share of all values is.
fn quantile(mut values: Vec<f32>, share: f32) -> Option<f32> {
    values.sort_by(f32::total_cmp);
    values.get(((values.len() as f32 - 1.0).max(0.0) * share) as usize).copied()
}

impl<'a> Frame<'a> {
    fn new(strike: &'a Strike, model: &Model, shown: &[bool]) -> Option<Self> {
        let mut rest = [None; HUMAN_BONES];
        for &bone in HumanBone::ALL {
            rest[bone as usize] = model.human[bone].map(|i| model.bones[i].rest.w_axis.truncate());
        }
        let at = |bone: HumanBone| rest[bone as usize];
        ARMS.iter().chain(&LEGS).flatten().chain(&[Hips, Head]).try_for_each(|&bone| at(bone).map(|_| ()))?;
        let length = |[a, b, c]: [HumanBone; 3]| Some(at(a)?.distance(at(b)?) + at(b)?.distance(at(c)?));
        let trunk = [Hips, Spine, Chest, UpperChest, Neck, Head].into_iter().filter(|bone| at(*bone).is_some()).collect();

        // How thick everything is, from the vertices that hang on each bone.
        let owners = model.owners();
        let mut own: Vec<Vec<Vec3>> = vec![Vec::new(); HUMAN_BONES];
        for (vertex, _) in model.vertices.iter().zip(shown).filter(|(_, shown)| **shown) {
            let heaviest = (0..4).max_by(|&a, &b| vertex.weights[a].total_cmp(&vertex.weights[b])).expect("four weights");
            let owner = owners[vertex.joints[heaviest] as usize];
            if owner != TAIL && vertex.weights[heaviest] > 0.5 {
                own[owner as usize].push(vertex.position);
            }
        }
        let arm = length(ARMS[RIGHT])?;
        let leg = length(LEGS[RIGHT])?;
        let around = |from: HumanBone, to: Vec3, usual: f32| -> Option<f32> {
            let (start, way) = (at(from)?, (to - at(from)?).normalize_or(Vec3::Y));
            let far = own[from as usize].iter().map(|point| (*point - start).reject_from_normalized(way).length()).collect();
            Some(quantile(far, 0.6).unwrap_or(usual))
        };
        let [upper_arm, lower_arm, hand] = ARMS[RIGHT];
        let [upper_leg, lower_leg, foot] = LEGS[RIGHT];
        let onward = |from: HumanBone, to: HumanBone| Some(at(to)? + (at(to)? - at(from)?));
        let limbs = [
            around(upper_arm, at(lower_arm)?, arm * 0.1)?,
            around(lower_arm, at(hand)?, arm * 0.08)?,
            around(hand, onward(lower_arm, hand)?, arm * 0.07)?,
            around(upper_leg, at(lower_leg)?, leg * 0.12)?,
            around(lower_leg, at(foot)?, leg * 0.08)?,
            leg * 0.06,
            0.0,
        ];
        let reach = |bones: std::ops::RangeInclusive<usize>, from: Vec3, usual: f32| {
            quantile(own[bones].iter().flatten().map(|point| point.distance(from)).collect(), 0.9).unwrap_or(usual)
        };
        let fingers = [&own[RightHand as usize], &own[RightMiddleProximal as usize], &own[RightMiddleIntermediate as usize]];
        let far =
            fingers.into_iter().flatten().map(|point| point.distance(rest[RightHand as usize].unwrap_or_default())).collect();
        let slab = |bones: &[HumanBone]| {
            let points = || bones.iter().flat_map(|bone| &own[*bone as usize]);
            let middle = at(Hips).map_or(0.0, |hips| hips.z);
            let front = quantile(points().map(|point| point.z - middle).collect(), 0.9).unwrap_or(leg * 0.14);
            let back = quantile(points().map(|point| middle - point.z).collect(), 0.9).unwrap_or(leg * 0.14);
            let wide = quantile(points().map(|point| point.x.abs()).collect(), 0.85).unwrap_or(leg * 0.2);
            [wide, ((front + back) / 2.0).max(0.01), (front - back) / 2.0]
        };
        let (waist, breast) = (slab(&[Hips, Spine]), slab(&[Chest, UpperChest, Spine]));
        let joint = at(Head)?;
        let face = &own[Head as usize];
        let count = face.len().max(1) as f32;
        let skull = if face.is_empty() { Vec3::Y * arm * 0.2 } else { face.iter().sum::<Vec3>() / count - joint };
        // Wide clothes and large heads need larger gaps between the spots, or the search would take seconds.
        let mut gap = leg * 0.08;
        let (surface, loose) = loop {
            let (surface, loose) = spots(model, shown, &owners, &rest, gap);
            if surface.len() <= MOST_SPOTS {
                break (surface, loose);
            }
            gap *= 1.15;
        };
        let every = loose.len().div_ceil(MOST_LOOSE).max(1);
        let loose = loose.into_iter().step_by(every).collect();
        let mut limbs = limbs;
        limbs[6] = quantile(face.iter().map(|point| point.distance(joint + skull)).collect(), 0.55).unwrap_or(arm * 0.22);
        Some(Self {
            strike,
            rest,
            trunk,
            arm,
            leg,
            sole: at(foot)?.y.max(0.0),
            limbs,
            hand: quantile(far, 0.9).unwrap_or(arm * 0.25),
            foot: reach(RightFoot as usize..=RightToes as usize, at(foot)?, leg * 0.3),
            waist,
            breast,
            skull,
            surface,
            loose,
            gap,
        })
    }

    fn at(&self, bone: HumanBone) -> Vec3 {
        self.rest[bone as usize].unwrap_or_default()
    }

    /// Where everything is, with the hips in the origin.
    fn shape(&self, changes: &[f32; CHANGES]) -> Shape {
        let strike = self.strike;
        let mut turns = [Quat::IDENTITY; HUMAN_BONES];
        let mut places = [Vec3::ZERO; HUMAN_BONES];
        let hips = turned(strike.trunk.hips);
        let chest = Quat::from_rotation_x(-changes[16]) * turned(strike.trunk.chest);
        let head = Quat::from_rotation_x(-changes[17]) * turned(strike.trunk.head);
        for (bone, turn) in [
            (Hips, hips),
            (Spine, hips.slerp(chest, 0.5)),
            (Chest, chest),
            (UpperChest, chest),
            (Neck, chest.slerp(head, 0.5)),
            (Head, head),
        ] {
            turns[bone as usize] = turn;
        }
        for pair in self.trunk.windows(2) {
            let [below, bone] = [pair[0], pair[1]];
            places[bone as usize] = places[below as usize] + turns[below as usize] * (self.at(bone) - self.at(below));
        }
        let look = turned([strike.eyes[0], strike.eyes[1], 0.0]);
        for eye in [LeftEye, RightEye] {
            turns[eye as usize] = head * look;
            places[eye as usize] = places[Head as usize] + head * (self.at(eye) - self.at(Head));
        }
        let top = self.trunk.iter().copied().rfind(|bone| matches!(bone, UpperChest | Chest | Spine | Hips)).unwrap_or(Hips);
        let hang = |bone: HumanBone, on: HumanBone, turns: &[Quat; HUMAN_BONES], places: &[Vec3; HUMAN_BONES]| {
            places[on as usize] + turns[on as usize] * (self.at(bone) - self.at(on))
        };

        let standing = self.leg * 0.985 + self.sole + self.at(Hips).y - self.at(RightUpperLeg).y;
        let ground = -strike.seat.map_or(standing, |seat| seat * self.leg);
        for (side, leg) in [(LEFT, &strike.legs.left), (RIGHT, &strike.legs.right)] {
            let [upper, lower, foot] = LEGS[side];
            let change = &changes[8 + side * 4..][..4];
            let hip = hang(upper, Hips, &turns, &places);
            let way = ahead(leg.foot) + Vec3::new(change[0], change[1].max(0.0), change[2]);
            let end = Vec3::new(hip.x, ground + self.sole, hip.z) + way * self.leg;
            let lengths = [self.at(upper).distance(self.at(lower)), self.at(lower).distance(self.at(foot))];
            let axis = (end - hip).normalize_or(Vec3::NEG_Y);
            let hint = Quat::from_axis_angle(axis, change[3]) * ahead(leg.knee);
            let (knee, end) = bend(hip, end, lengths, hint);
            (places[upper as usize], places[lower as usize], places[foot as usize]) = (hip, knee, end);
            // The front of a leg is where its knee points. A straight one looks ahead.
            let front =
                |way: Vec3| if way.normalize_or(Vec3::Y).dot(hint.normalize_or(Vec3::Z)).abs() < 0.98 { hint } else { Vec3::Z };
            let rests = |from: HumanBone, to: HumanBone| [self.at(to) - self.at(from), Vec3::Z];
            turns[upper as usize] = line_up(rests(upper, lower), [knee - hip, front(knee - hip)]);
            turns[lower as usize] = line_up(rests(lower, foot), [end - knee, front(end - knee)]);
            turns[foot as usize] = turned(leg.turn);
        }

        for side in [RIGHT, LEFT] {
            let arm = if side == LEFT { &strike.arms.left } else { &strike.arms.right };
            let [upper, lower, hand] = ARMS[side];
            let change = &changes[side * 4..][..4];
            let shoulder = hang(upper, top, &turns, &places);
            let near = match arm.at {
                Near::Ground => Vec3::Y * ground,
                Near::Hips => Vec3::ZERO,
                Near::Chest => places[if self.rest[Chest as usize].is_some() { Chest } else { top } as usize],
                Near::Chin => places[Head as usize] + head * (Vec3::new(0.0, 0.02, 0.32) * self.arm),
                Near::Shoulder => shoulder,
                Near::RightKnee => places[RightLowerLeg as usize],
                Near::LeftKnee => places[LeftLowerLeg as usize],
                Near::RightHand => places[RightHand as usize],
            };
            let end = near + (ahead(arm.by) + Vec3::new(change[0], change[1], change[2])) * self.arm;
            let lengths = [self.at(upper).distance(self.at(lower)), self.at(lower).distance(self.at(hand))];
            let axis = (end - shoulder).normalize_or(Vec3::NEG_Y);
            let (elbow, end) = bend(shoulder, end, lengths, Quat::from_axis_angle(axis, change[3]) * ahead(arm.elbow));
            (places[upper as usize], places[lower as usize], places[hand as usize]) = (shoulder, elbow, end);

            // Elbows bend forward from a rest pose with arms to the sides, and the forearm goes on in the same plane.
            let (first, second) = ((elbow - shoulder).normalize_or(Vec3::X), (end - elbow).normalize_or(Vec3::X));
            let mut fold = second - first * first.dot(second);
            if fold.length() < 0.05 {
                fold = Vec3::Z - first * first.z;
            }
            let onward = fold * first.dot(second) - first * fold.length_squared();
            let rests = |from: HumanBone, to: HumanBone| [self.at(to) - self.at(from), Vec3::Z];
            turns[upper as usize] = line_up(rests(upper, lower), [first, fold]);
            turns[lower as usize] = line_up(rests(lower, hand), [second, if onward.length() < 0.001 { fold } else { onward }]);
            let outward = if side == LEFT { 1.0 } else { -1.0 };
            let [nod, look, lean] = arm.wrist;
            turns[hand as usize] = turns[lower as usize] * turned([nod, look, lean]);
            for finger in FINGERS[side] {
                for (i, joint) in finger.into_iter().enumerate() {
                    let curl = Quat::from_rotation_z(-outward * (arm.curl * (i + 1) as f32).to_radians());
                    turns[joint as usize] = turns[hand as usize] * curl;
                }
            }
        }
        Shape { turns, places, ground }
    }

    /// How deep each limb is inside of another one, in metres.
    fn overlaps(&self, shape: &Shape) -> Vec<f32> {
        let place = |bone: HumanBone| shape.places[bone as usize];
        let turn = |bone: HumanBone| shape.turns[bone as usize];
        let [upper_arm, lower_arm, hand, thigh, shin, foot, skull] = self.limbs.map(|radius| radius * FIRM);
        let slab = |bone: HumanBone, up: f32, [wide, deep, front]: [f32; 3]| {
            let radius = deep.min(wide) * FIRM;
            let middle = place(bone) + turn(bone) * Vec3::new(0.0, up, front);
            let side = turn(bone) * Vec3::X * (wide * FIRM - radius).max(0.0);
            Capsule { from: middle - side, to: middle + side, radius }
        };
        let chest = if self.rest[Chest as usize].is_some() { Chest } else { Spine };
        let neck = place(if self.rest[Neck as usize].is_some() { Neck } else { Head });
        let high = (neck - place(chest)).length();
        let trunk = [slab(Hips, 0.0, self.waist), slab(chest, 0.0, self.breast), slab(chest, high * 0.5, self.breast)];
        let head = place(Head) + turn(Head) * self.skull;
        let head = Capsule { from: head, to: head, radius: skull };
        let limb = |from: Vec3, to: Vec3, radius: f32| Capsule { from, to, radius };
        let arms: Pair<[Capsule; 3]> = [LEFT, RIGHT].map(|side| {
            let [shoulder, elbow, wrist] = ARMS[side].map(place);
            let out = turn(ARMS[side][2]) * (self.at(ARMS[side][2]) - self.at(ARMS[side][1])).normalize_or(Vec3::X);
            [
                // The beginning of an arm is inside of the trunk in any pose.
                limb(shoulder.lerp(elbow, 0.55), elbow, upper_arm),
                limb(elbow, wrist, lower_arm),
                limb(wrist, wrist + out * (self.hand - hand).max(0.0) * 0.8, hand),
            ]
        });
        let legs: Pair<[Capsule; 3]> = [LEFT, RIGHT].map(|side| {
            let [hip, knee, ankle] = LEGS[side].map(place);
            let toes = ankle + turn(LEGS[side][2]) * Vec3::Z * (self.foot - foot).max(0.0) - Vec3::Y * (self.sole * 0.3);
            [limb(hip.lerp(knee, 0.35), knee, thigh), limb(knee, ankle, shin), limb(ankle, toes, foot)]
        });

        let mut found = Vec::with_capacity(64);
        let mut touch = |one: &Capsule, other: &Capsule| found.push((one.radius + other.radius - distance(one, other)).max(0.0));
        for side in [LEFT, RIGHT] {
            for (i, part) in arms[side].iter().enumerate() {
                trunk.iter().for_each(|other| touch(part, other));
                legs.iter().flatten().for_each(|other| touch(part, other));
                if i > 0 {
                    touch(part, &head);
                }
            }
            // Knees can come as high as the chest.
            legs[side][0..2]
                .iter()
                .for_each(|part| trunk[1..].iter().for_each(|other| touch(&limb(part.to, part.to, part.radius), other)));
            touch(&legs[side][0], &head);
        }
        for one in &arms[LEFT][1..] {
            arms[RIGHT][1..].iter().for_each(|other| touch(one, other));
        }
        for one in &legs[LEFT] {
            legs[RIGHT].iter().for_each(|other| touch(one, other));
        }
        for part in arms.iter().flat_map(|arm| &arm[1..]).chain(legs.iter().flat_map(|leg| &leg[1..2])) {
            found.push((shape.ground + part.radius - part.from.y.min(part.to.y)).max(0.0));
        }
        found
    }

    /// How deep the loose spots are below the surface of other limbs, in metres. This knows fur and clothes, but notices nothing that is
    /// deep inside.
    fn below_surface(&self, shape: &Shape) -> Vec<f32> {
        let placed = |spot: &Spot| {
            let (turn, joint) = (shape.turns[spot.bone as usize], shape.places[spot.bone as usize]);
            (joint + turn * spot.place, turn * spot.out)
        };
        let surface: Vec<(Vec3, Vec3)> = self.surface.iter().map(placed).collect();
        let depth = |&loose: &usize| {
            let (point, limb) = (surface[loose].0, self.surface[loose].limb);
            let mut near = (f32::MAX, 0);
            for (i, ((place, _), spot)) in surface.iter().zip(&self.surface).enumerate() {
                let far = if spot.limb == limb { f32::MAX } else { place.distance_squared(point) };
                near = if far < near.0 { (far, i) } else { near };
            }
            let (place, out) = surface[near.1];
            // Between two spots the surface can stand out, so a limb keeps a little away from it.
            let room = if near.0 < (self.gap * 2.0).powi(2) { self.gap * 0.3 } else { 0.0 };
            if near.0 < f32::MAX { ((place - point).dot(out) + room).max(0.0) } else { 0.0 }
        };
        self.loose.iter().map(depth).collect()
    }

    /// Looks for the smallest changes after which nothing is inside of something else.
    fn make_room(&self) -> [f32; CHANGES] {
        // Lengths count in limbs and angles in radians. An elbow that turns shows less than a hand that is somewhere else, and the
        // legs are what makes a seat or a squat, so they stay.
        const COSTS: [f32; CHANGES] =
            [1.0, 1.0, 1.0, 0.12, 1.0, 1.0, 1.0, 0.12, 12.0, 20.0, 12.0, 1.5, 12.0, 20.0, 12.0, 1.5, 1.5, 1.0];
        let unit = self.arm.max(0.001);
        let change =
            |changes: &[f32; CHANGES]| -> f32 { changes.iter().zip(COSTS).map(|(change, cost)| change * change * cost).sum() };
        let deep = |overlaps: Vec<f32>| -> f32 { overlaps.iter().map(|deep| (deep / unit).powi(2)).sum() };
        // Lines with a thickness know the way out from deep inside. The surface then tells exactly when it is reached.
        let rough = |changes: &[f32; CHANGES]| deep(self.overlaps(&self.shape(changes))) * 60.0 + change(changes);
        let share = 1.0 / self.loose.len().max(1) as f32;
        let exact = |changes: &[f32; CHANGES]| {
            let shape = self.shape(changes);
            deep(self.below_surface(&shape)) * share * 900.0 + deep(self.overlaps(&shape)) * 12.0 + change(changes) * 0.6
        };
        // A hand between the chest and a knee is stuck there, so it also tries to come from the front, from above and from the sides.
        let starts = [[0.0, 0.0, 0.0], [0.0, 0.0, 0.35], [0.0, 0.3, 0.1], [0.3, 0.0, 0.2]];
        let ways = starts.map(|[aside, up, ahead]| {
            let mut start = [0.0; CHANGES];
            for (side, outward) in [(LEFT, 1.0), (RIGHT, -1.0)] {
                start[side * 4..][..3].copy_from_slice(&[aside * outward, up, ahead]);
            }
            let start = search(&rough, start, &[0.16, 0.08, 0.04, 0.02], 12);
            search(&exact, start, &[0.1, 0.03], 3)
        });
        let best = ways.into_iter().min_by(|one, other| exact(one).total_cmp(&exact(other))).expect("there are some");
        search(&exact, best, &[0.05, 0.025, 0.012], 5)
    }
}

/// Changes one thing after the other for as long as the cost falls.
fn search(cost: &dyn Fn(&[f32; CHANGES]) -> f32, start: [f32; CHANGES], steps: &[f32], rounds: usize) -> [f32; CHANGES] {
    let mut best = start;
    let mut least = cost(&best);
    for step in steps {
        for _ in 0..rounds {
            let before = least;
            for i in 0..CHANGES {
                // An angle has to change more than a place for the same effect.
                let size = if matches!(i, 3 | 7 | 11 | 15) { step * PI } else { *step };
                for way in [size, -size] {
                    let mut next = best;
                    next[i] += way;
                    let now = cost(&next);
                    if now < least {
                        (best, least) = (next, now);
                        break;
                    }
                }
            }
            if before - least < 1e-5 {
                break;
            }
        }
    }
    best
}

/// Points all over the avatar, not closer to each other than needed.
fn spots(
    model: &Model,
    shown: &[bool],
    owners: &[u32],
    rest: &[Option<Vec3>; HUMAN_BONES],
    cell: f32,
) -> (Vec<Spot>, Vec<usize>) {
    let mut taken = HashSet::new();
    let (mut surface, mut loose) = (Vec::new(), Vec::new());
    for (vertex, _) in model.vertices.iter().zip(shown).filter(|(_, shown)| **shown) {
        let heaviest = (0..4).max_by(|&a, &b| vertex.weights[a].total_cmp(&vertex.weights[b])).expect("four weights");
        let owner = owners[vertex.joints[heaviest] as usize];
        let Some(&bone) = HumanBone::ALL.get(owner as usize).filter(|_| owner != TAIL) else { continue };
        let (limb, bone, is_loose) = match bone {
            Hips | Spine | Chest | UpperChest | Neck | Head => (Limb::Trunk, bone, false),
            LeftEye | RightEye | Jaw => (Limb::Trunk, Head, false),
            LeftShoulder | RightShoulder => (
                Limb::Trunk,
                [UpperChest, Chest, Spine].into_iter().find(|bone| rest[*bone as usize].is_some()).unwrap_or(Hips),
                false,
            ),
            LeftUpperArm => (Limb::Arm(LEFT), bone, false),
            RightUpperArm => (Limb::Arm(RIGHT), bone, false),
            LeftLowerArm => (Limb::Arm(LEFT), bone, true),
            RightLowerArm => (Limb::Arm(RIGHT), bone, true),
            LeftUpperLeg => (Limb::Leg(LEFT), bone, false),
            RightUpperLeg => (Limb::Leg(RIGHT), bone, false),
            LeftLowerLeg => (Limb::Leg(LEFT), bone, true),
            RightLowerLeg => (Limb::Leg(RIGHT), bone, true),
            LeftFoot | LeftToes => (Limb::Leg(LEFT), LeftFoot, true),
            RightFoot | RightToes => (Limb::Leg(RIGHT), RightFoot, true),
            _ if owner < LeftHand as u32 + 1 || (LeftThumbMetacarpal as u32..=LeftLittleDistal as u32).contains(&owner) => {
                (Limb::Arm(LEFT), LeftHand, true)
            }
            _ => (Limb::Arm(RIGHT), RightHand, true),
        };
        let at = (vertex.position / cell).floor().as_ivec3();
        // Both sides of cloth can be in one place.
        if !taken.insert((bone as u8, at, vertex.normal.dot(Vec3::ONE) > 0.0)) {
            continue;
        }
        if is_loose {
            loose.push(surface.len());
        }
        let place = vertex.position - rest[bone as usize].unwrap_or_default();
        surface.push(Spot { limb, bone, place, out: vertex.normal.normalize_or_zero() });
    }
    (surface, loose)
}
