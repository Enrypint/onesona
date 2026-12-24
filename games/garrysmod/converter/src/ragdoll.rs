//! The solid bodies of a ragdoll: one rounded box around every large bone, fitted to the avatar's mesh.

use std::f32::consts::TAU;

use glam::Vec3;
use sona::Avatar;

use sona_source::body::Body;
use sona_source::skeleton::local;

/// How the game counts hits on a body part.
#[derive(Clone, Copy)]
pub enum HitGroup {
    Head = 1,
    Chest = 2,
    Stomach = 3,
    LeftArm = 4,
    RightArm = 5,
    LeftLeg = 6,
    RightLeg = 7,
}

pub struct Joint {
    pub bone: &'static str,
    pub hit_group: HitGroup,
    /// In kilograms.
    pub mass: f32,
    pub damping: f32,
    /// Smallest and largest angle around X, Y and Z, in degrees.
    pub limits: [f32; 6],
}

/// Damping and limits come from SheepyLord's Simple Character Model Importer (MIT), whose author tuned them in the game.
/// Masses are those of the game's own `male_07`.
#[rustfmt::skip]
pub static JOINTS: [Joint; 18] = {
    use HitGroup::*;
    const fn joint(bone: &'static str, hit_group: HitGroup, mass: f32, damping: f32, limits: [f32; 6]) -> Joint {
        Joint { bone, hit_group, mass, damping, limits }
    }
    [
        joint("Pelvis", Stomach, 12.8, 3.0, [0.0; 6]),
        joint("Spine1", Chest, 10.0, 5.0, [-10.0, 10.0, -16.0, 16.0, -19.0, 19.0]),
        joint("Spine4", Chest, 10.0, 5.0, [-10.0, 10.0, -10.0, 10.0, -20.0, 20.0]),
        joint("Head1", Head, 5.2, 3.0, [-50.0, 50.0, -20.0, 20.0, -26.0, 30.0]),
        joint("L_Clavicle", LeftArm, 2.0, 6.0, [-10.0, 10.0, -5.0, 5.0, 0.0, 15.0]),
        joint("L_UpperArm", LeftArm, 3.5, 4.0, [-15.0, 20.0, -40.0, 32.0, -80.0, 25.0]),
        joint("L_Forearm", LeftArm, 1.8, 4.0, [-40.0, 15.0, 0.0, 0.0, -120.0, 10.0]),
        joint("L_Hand", LeftArm, 1.1, 1.0, [-25.0, 25.0, -35.0, 35.0, -50.0, 50.0]),
        joint("R_Clavicle", RightArm, 2.0, 6.0, [-10.0, 10.0, -5.0, 5.0, 0.0, 15.0]),
        joint("R_UpperArm", RightArm, 3.5, 4.0, [-15.0, 20.0, -40.0, 32.0, -80.0, 25.0]),
        joint("R_Forearm", RightArm, 1.8, 4.0, [-40.0, 15.0, 0.0, 0.0, -120.0, 10.0]),
        joint("R_Hand", RightArm, 1.1, 1.0, [-25.0, 25.0, -35.0, 35.0, -50.0, 50.0]),
        joint("L_Thigh", LeftLeg, 10.2, 7.0, [-30.0, 30.0, -30.0, 60.0, -100.0, 30.0]),
        joint("L_Calf", LeftLeg, 5.0, 5.0, [-15.0, 15.0, -5.0, 5.0, -10.0, 125.0]),
        joint("L_Foot", LeftLeg, 2.4, 9.0, [-15.0, 15.0, -15.0, 15.0, -18.0, 25.0]),
        joint("R_Thigh", RightLeg, 10.2, 7.0, [-30.0, 30.0, -60.0, 30.0, -100.0, 30.0]),
        joint("R_Calf", RightLeg, 5.0, 5.0, [-15.0, 15.0, -5.0, 5.0, -10.0, 125.0]),
        joint("R_Foot", RightLeg, 2.4, 9.0, [-15.0, 15.0, -15.0, 15.0, -18.0, 25.0]),
    ]
};

/// Bodies that push each other away, as on the game's own characters. All others pass through each other.
const COLLIDING: [[&str; 2]; 15] = [
    ["L_Forearm", "Pelvis"],
    ["R_Forearm", "Pelvis"],
    ["L_Forearm", "Spine1"],
    ["R_Forearm", "Spine1"],
    ["L_Forearm", "Spine4"],
    ["R_Forearm", "Spine4"],
    ["L_Forearm", "L_Thigh"],
    ["L_Forearm", "R_Thigh"],
    ["R_Forearm", "L_Thigh"],
    ["R_Forearm", "R_Thigh"],
    ["L_Thigh", "R_Thigh"],
    ["L_Calf", "R_Calf"],
    ["L_Foot", "R_Calf"],
    ["R_Foot", "L_Calf"],
    ["L_Foot", "R_Foot"],
];

/// Sides of a rounded box, seen along the bone.
const SIDES: usize = 8;
/// Neighbouring bodies must not touch, or the ragdoll trembles.
const SHRINK: f32 = 0.86;

/// The space around one bone that the mesh fills, seen from the bone.
pub struct Solid {
    pub joint: &'static Joint,
    pub bone: usize,
    pub min: Vec3,
    pub max: Vec3,
}

impl Solid {
    /// The solids in the order of [`JOINTS`].
    pub fn all(avatar: &Avatar, body: &Body) -> Vec<Self> {
        let bone_of = |joint: &Joint| {
            let name = format!("ValveBiped.Bip01_{}", joint.bone);
            body.bones.iter().position(|bone| bone.name == name).expect("the skeleton has every joint")
        };
        let bones: Vec<usize> = JOINTS.iter().map(bone_of).collect();
        let mut points: Vec<Vec<Vec3>> = vec![Vec::new(); JOINTS.len()];
        let mut worn = vec![false; body.vertices.len()];
        for (part, _) in avatar.model.parts.iter().zip(&avatar.optional).filter(|(_, optional)| !**optional) {
            avatar.model.indices[part.range()].iter().for_each(|&vertex| worn[vertex as usize] = true);
        }
        for (vertex, _) in body.vertices.iter().zip(worn).filter(|(_, worn)| *worn) {
            // Hair and tails swing around the bodies instead of being part of them.
            if vertex.weights[0].0 < body.game_bones {
                let mut above = std::iter::successors(Some(vertex.weights[0].0), |&bone| body.bones[bone].parent);
                let solid = above.find_map(|bone| bones.iter().position(|&known| known == bone)).expect("the pelvis is a joint");
                points[solid].push(body.bones[bones[solid]].world.inverse().transform_point3(vertex.position));
            }
        }
        let solids = JOINTS.iter().zip(bones).zip(points).map(|((joint, bone), points)| {
            let (min, max) = extent(points).unwrap_or_else(|| {
                let next = (0..body.game_bones).find(|&i| body.bones[i].parent == Some(bone));
                let length = next.map_or(4.0, |next| local(&body.bones, next).0.length());
                (Vec3::new(0.0, -1.5, -1.5), Vec3::new(length.max(2.0), 1.5, 1.5))
            });
            Self { joint, bone, min, max }
        });
        solids.collect()
    }

    pub fn volume(&self) -> f32 {
        self.hull().iter().map(|[a, b, c]| a.dot(b.cross(*c)) / 6.0).sum()
    }

    /// The triangles of the solid in the space of its bone, facing outwards.
    pub fn hull(&self) -> Vec<[Vec3; 3]> {
        let (center, half) = ((self.min + self.max) / 2.0, (self.max - self.min) / 2.0 * SHRINK);
        let ring = |x: f32| -> [Vec3; SIDES] {
            std::array::from_fn(|i| {
                let (sin, cos) = ((i as f32 + 0.5) / SIDES as f32 * TAU).sin_cos();
                // The flat sides, not the corners, lie at the measured distance.
                let reach = 1.0 / (TAU / 2.0 / SIDES as f32).cos();
                center + half * Vec3::new(x, cos * reach, sin * reach)
            })
        };
        let (back, front) = (ring(-1.0), ring(1.0));
        let mut triangles = Vec::new();
        for i in 0..SIDES {
            let next = (i + 1) % SIDES;
            triangles.push([back[i], back[next], front[next]]);
            triangles.push([back[i], front[next], front[i]]);
        }
        for i in 1..SIDES - 1 {
            triangles.push([front[0], front[i], front[i + 1]]);
            triangles.push([back[0], back[i + 1], back[i]]);
        }
        for triangle in &mut triangles {
            let [a, b, c] = *triangle;
            if (b - a).cross(c - a).dot(a - center) < 0.0 {
                triangle.swap(1, 2);
            }
        }
        triangles
    }
}

/// The names of all bones whose bodies collide. Bodies that touch while the avatar stands would never come to rest.
pub fn colliding<'a>(body: &'a Body, solids: &[Solid]) -> Vec<[&'a str; 2]> {
    let find = |name: &str| solids.iter().find(|solid| solid.joint.bone == name).expect("a joint");
    let bounds = |solid: &Solid| {
        let world = body.bones[solid.bone].world;
        let corners = || solid.hull().into_iter().flatten().map(|corner| world.transform_point3(corner));
        (corners().fold(Vec3::MAX, Vec3::min), corners().fold(Vec3::MIN, Vec3::max))
    };
    let pairs = COLLIDING.iter().map(|pair| pair.map(find)).filter(|pair| {
        let [(a_min, a_max), (b_min, b_max)] = pair.map(bounds);
        a_max.cmplt(b_min).any() || b_max.cmplt(a_min).any()
    });
    pairs.map(|pair| pair.map(|solid| body.bones[solid.bone].name.as_str())).collect()
}

/// The box that holds nearly all points. Single strands and buttons would blow up a box around all of them.
fn extent(points: Vec<Vec3>) -> Option<(Vec3, Vec3)> {
    const OUTSIDE: f32 = 0.04;
    if points.len() < 8 {
        return None;
    }
    let bounds = [0, 1, 2].map(|axis| {
        let mut along: Vec<f32> = points.iter().map(|point| point[axis]).collect();
        along.sort_by(f32::total_cmp);
        let skipped = (along.len() as f32 * OUTSIDE) as usize;
        let (low, high) = (along[skipped], along[along.len() - 1 - skipped]);
        let too_thin = (1.0 - (high - low) / 2.0).max(0.0);
        (low - too_thin, high + too_thin)
    });
    Some((Vec3::from_array(bounds.map(|(low, _)| low)), Vec3::from_array(bounds.map(|(_, high)| high))))
}
