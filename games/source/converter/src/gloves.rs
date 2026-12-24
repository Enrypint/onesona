//! Finds the hands on a weapon and how they hold it.
//!
//! Good hands have bones, and their names are enough. Most weapons of Half-Life 2 have at least one hand that is a stiff glove without bones. But it is the same glove everywhere, and one
//! model of the game has it with all bones. Triangles with the same texture coordinates belong together, so comparing where
//! they are shows where each bone of the hand would be.

use std::collections::{HashMap, VecDeque};

use glam::{Mat3, Mat4, Quat, Vec3, Vec4};
use sona::HumanBone::{LeftHand, LeftLowerArm, LeftShoulder, RightHand, RightLowerArm, RightShoulder};

use crate::body::Vertex;
use crate::mesh::Meshes;
use crate::skeleton::{Biped, is_finger};

/// Pairs of points that tell where a bone is. Fewer could lie on one line.
const ENOUGH: usize = 4;
/// Vertices that follow one bone alone, or nearly so.
const ALONE: f32 = 0.9;

/// Hands on a weapon.
pub struct Grip {
    /// The bones that these hands would have, in the rest pose of the weapon.
    pub hands: Biped,
    /// The bones of `hands` that can be seen.
    pub seen: Vec<usize>,
    /// The bone of the weapon's own skeleton that carries each of them.
    pub carriers: Vec<usize>,
    /// The groups of the weapon's mesh that are gloves.
    pub gloves: Vec<usize>,
}

impl Grip {
    /// For weapons whose hands have all their bones.
    pub fn by_bones(weapon: &Biped, meshes: &Meshes) -> Self {
        let is_of_hand = |i: usize| {
            let mut above = std::iter::successors(Some(i), |&i| weapon.bones[i].parent);
            above.any(|i| {
                matches!(
                    weapon.human[i],
                    Some(LeftShoulder | RightShoulder | LeftLowerArm | RightLowerArm | LeftHand | RightHand)
                )
            })
        };
        // A mesh that hangs on nothing but arms is a pair of gloves. Weapons hang on hands, too, but on bones of their own.
        let is_glove = |group: &usize| {
            let corners = meshes.groups[*group].triangles.iter().flatten();
            let weights = corners.flat_map(|corner| &meshes.vertices[*corner as usize].weights);
            let (own, all) = weights.fold((0.0, 0.0), |(own, all), (bone, weight)| {
                (own + if is_of_hand(*bone) && weapon.human[*bone].is_some() { *weight } else { 0.0 }, all + weight)
            });
            own > ALONE * all
        };
        let seen: Vec<usize> = (0..weapon.bones.len()).filter(|&i| weapon.human[i].is_some() && is_of_hand(i)).collect();
        let gloves: Vec<usize> = (0..meshes.groups.len()).filter(is_glove).collect();
        let seen = if gloves.is_empty() { Vec::new() } else { seen };
        Self { hands: weapon.clone(), seen, carriers: (0..weapon.bones.len()).collect(), gloves }
    }

    /// `rig` and `glove` are the pair of gloves with bones.
    pub fn find(rig: &Biped, glove: &Meshes, weapon: &Meshes) -> Self {
        let known = Surface::new(glove, 0..glove.groups.len());
        let gloves: Vec<usize> =
            (0..weapon.groups.len()).filter(|&group| known.is_same(&Surface::new(weapon, group..group + 1))).collect();
        let held = Surface::new(weapon, gloves.iter().copied());

        // Where the vertices of each bone went, and what carries them there.
        let mut moved: Vec<Vec<(Vec3, Vec3)>> = vec![Vec::new(); rig.bones.len()];
        let mut carried: Vec<HashMap<usize, f32>> = vec![HashMap::new(); rig.bones.len()];
        for (from, to) in known.pairs(&held) {
            let (from, to): (&Vertex, &Vertex) = (&glove.vertices[from as usize], &weapon.vertices[to as usize]);
            for &(bone, weight) in from.weights.iter().filter(|(_, weight)| *weight >= ALONE) {
                moved[bone].push((from.position, to.position));
                to.weights.iter().for_each(|(carrier, share)| *carried[bone].entry(*carrier).or_default() += share * weight);
            }
        }

        let mut hands = rig.clone();
        let mut carriers = vec![0; rig.bones.len()];
        let mut seen = Vec::new();
        for (i, bone) in rig.bones.iter().enumerate() {
            let carrier = carried[i].iter().max_by(|a, b| a.1.total_cmp(b.1)).map(|(carrier, _)| *carrier);
            if let Some(carrier) = carrier.filter(|_| moved[i].len() >= ENOUGH) {
                hands.bones[i].world = rigid(&moved[i]) * bone.world;
                carriers[i] = carrier;
                seen.push(i);
            } else if let Some(parent) = bone.parent {
                // Rests on the bone above as it does in the gloves with bones.
                hands.bones[i].world = hands.bones[parent].world * rig.bones[parent].world.inverse() * bone.world;
                carriers[i] = carriers[parent];
                if seen.contains(&parent) && rig.human[i].is_some_and(is_finger) {
                    seen.push(i);
                }
            }
        }
        Self { hands, seen, carriers, gloves }
    }
}

/// Triangles with their neighbours.
struct Surface {
    triangles: Vec<[u32; 3]>,
    /// The corners of each triangle as places in the texture, and which way round it lies there. Left and right hands share
    /// places but turn the other way.
    marks: Vec<([[i32; 2]; 3], bool)>,
    /// The triangles at each edge. Corners at the same place are the same corner.
    edges: HashMap<[u32; 2], Vec<usize>>,
    /// The number of the place of every vertex.
    places: HashMap<u32, u32>,
}

impl Surface {
    fn new(meshes: &Meshes, groups: impl IntoIterator<Item = usize>) -> Self {
        let triangles: Vec<[u32; 3]> =
            groups.into_iter().flat_map(|group| meshes.groups[group].triangles.iter().copied()).collect();
        let vertex = |i: u32| &meshes.vertices[i as usize];
        let mark = |triangle: &[u32; 3]| {
            let corners = triangle.map(|corner| (vertex(corner).uv.fract_gl() * 1000.0).round().as_ivec2().to_array());
            let [a, b, c] = triangle.map(|corner| vertex(corner).uv);
            (corners, (b - a).perp_dot(c - a) > 0.0)
        };
        let marks = triangles.iter().map(mark).collect();
        let (mut numbers, mut places, mut edges) = (HashMap::new(), HashMap::new(), HashMap::<[u32; 2], Vec<usize>>::new());
        for &corner in triangles.iter().flatten() {
            let place = (vertex(corner).position * 500.0).round().as_ivec3();
            let next = numbers.len() as u32;
            places.insert(corner, *numbers.entry(place).or_insert(next));
        }
        for (i, triangle) in triangles.iter().enumerate() {
            for edge in 0..3 {
                edges.entry(sorted([places[&triangle[edge]], places[&triangle[(edge + 1) % 3]]])).or_default().push(i);
            }
        }
        Self { triangles, marks, edges, places }
    }

    /// Triangles by a mark that does not depend on where they begin.
    fn by_mark(&self) -> HashMap<([[i32; 2]; 3], bool), Vec<usize>> {
        let mut found = HashMap::<_, Vec<usize>>::new();
        for (i, (corners, side)) in self.marks.iter().enumerate() {
            found.entry((rolled(*corners), *side)).or_default().push(i);
        }
        found
    }

    /// Whether most of `other` is made of the same triangles.
    fn is_same(&self, other: &Self) -> bool {
        let known = self.by_mark();
        let same = other.marks.iter().filter(|(corners, side)| known.contains_key(&(rolled(*corners), *side))).count();
        2 * same > other.triangles.len()
    }

    /// The vertices of both that are the same. Fingers share their place in the texture, so this starts from triangles that
    /// are the only ones of their kind, and goes on from neighbour to neighbour.
    fn pairs(&self, other: &Self) -> Vec<(u32, u32)> {
        let known = self.by_mark();
        let mut twins: Vec<Option<usize>> = vec![None; other.triangles.len()];
        let mut waiting = VecDeque::new();
        for (i, (corners, side)) in other.marks.iter().enumerate() {
            if let Some([only]) = known.get(&(rolled(*corners), *side)).map(Vec::as_slice) {
                twins[i] = Some(*only);
                waiting.push_back(i);
            }
        }
        let mut pairs = Vec::new();
        while let Some(i) = waiting.pop_front() {
            let twin = twins[i].expect("only those with a twin wait");
            // Both begin at the same corner.
            let shift = (0..3).find(|&shift| (0..3).all(|k| self.marks[twin].0[(k + shift) % 3] == other.marks[i].0[k]));
            let Some(shift) = shift else { continue };
            let (own, theirs) = (self.triangles[twin], other.triangles[i]);
            pairs.extend((0..3).map(|k| (own[(k + shift) % 3], theirs[k])));
            for k in 0..3 {
                let edge = |surface: &Self, triangle: [u32; 3], k: usize| {
                    sorted([surface.places[&triangle[k % 3]], surface.places[&triangle[(k + 1) % 3]]])
                };
                let (here, there) = (edge(self, own, k + shift), edge(other, theirs, k));
                for &next in &other.edges[&there] {
                    let mark = (rolled(other.marks[next].0), other.marks[next].1);
                    let same = |own: &usize| *own != twin && (rolled(self.marks[*own].0), self.marks[*own].1) == mark;
                    if twins[next].is_none()
                        && let Some(&found) = self.edges[&here].iter().find(|own| same(own))
                    {
                        twins[next] = Some(found);
                        waiting.push_back(next);
                    }
                }
            }
        }
        pairs
    }
}

fn sorted([a, b]: [u32; 2]) -> [u32; 2] {
    [a.min(b), a.max(b)]
}

/// The same corners in the same direction, beginning with the smallest.
fn rolled([a, b, c]: [[i32; 2]; 3]) -> [[i32; 2]; 3] {
    [[a, b, c], [b, c, a], [c, a, b]].into_iter().min().expect("three of them")
}

/// The turn and shift that bring the first points closest to the second ones, after Horn.
fn rigid(pairs: &[(Vec3, Vec3)]) -> Mat4 {
    let count = pairs.len() as f32;
    let (from, to) = pairs.iter().fold((Vec3::ZERO, Vec3::ZERO), |(from, to), pair| (from + pair.0, to + pair.1));
    let (from, to) = (from / count, to / count);
    let sum = pairs.iter().fold(Mat3::ZERO, |sum, pair| {
        let (a, b) = (pair.0 - from, pair.1 - to);
        sum + Mat3::from_cols(a * b.x, a * b.y, a * b.z)
    });
    let s = |row: usize, column: usize| sum.col(column)[row];
    // The turn is the strongest direction of this matrix, with the real part last.
    let matrix = Mat4::from_cols(
        Vec4::new(s(0, 0) - s(1, 1) - s(2, 2), s(0, 1) + s(1, 0), s(2, 0) + s(0, 2), s(1, 2) - s(2, 1)),
        Vec4::new(s(0, 1) + s(1, 0), s(1, 1) - s(0, 0) - s(2, 2), s(1, 2) + s(2, 1), s(2, 0) - s(0, 2)),
        Vec4::new(s(2, 0) + s(0, 2), s(1, 2) + s(2, 1), s(2, 2) - s(0, 0) - s(1, 1), s(0, 1) - s(1, 0)),
        Vec4::new(s(1, 2) - s(2, 1), s(2, 0) - s(0, 2), s(0, 1) - s(1, 0), s(0, 0) + s(1, 1) + s(2, 2)),
    );
    // Shifted so that the strongest direction is the largest one, and repeated until nothing else is left.
    let bound = (0..4).map(|i| matrix.col(i).abs().element_sum()).fold(1e-6, f32::max);
    let mut step = (matrix * (1.0 / bound) + Mat4::IDENTITY) * 0.5;
    for _ in 0..24 {
        step *= step;
        let largest = (0..4).map(|i| step.col(i).abs().max_element()).fold(1e-30, f32::max);
        step *= 1.0 / largest;
    }
    let strongest =
        (0..4).map(|i| step.col(i)).max_by(|a, b| a.length_squared().total_cmp(&b.length_squared())).expect("four of them");
    let turn = Quat::from_vec4(strongest.normalize());
    Mat4::from_rotation_translation(turn, to - turn * from)
}

#[cfg(test)]
mod tests {
    use glam::Vec2;
    use sona::HumanBone;

    use super::*;
    use crate::skeleton::Bone;

    #[test]
    fn a_turn_is_found_again() {
        let turn = Quat::from_euler(glam::EulerRot::XYZ, 2.0, -0.7, 1.1);
        let wanted = Mat4::from_rotation_translation(turn, Vec3::new(3.0, -8.0, 0.5));
        let points = [Vec3::X, Vec3::Y * 2.0, Vec3::Z, Vec3::new(1.0, 4.0, -2.0), Vec3::ZERO];
        let found = rigid(&points.map(|point| (point, wanted.transform_point3(point))));
        assert!(
            points.iter().all(|point| found.transform_point3(*point).distance(wanted.transform_point3(*point)) < 1e-3),
            "{found}"
        );
    }

    /// A strip whose two halves share their texture coordinates, as fingers do, bent in the middle.
    #[test]
    fn neighbours_tell_fingers_apart() {
        let strip = |bend: f32| {
            let point = |i: usize| {
                let along = (i / 2) as f32;
                let place = Vec3::new(
                    along.min(3.0) + (along - 3.0).max(0.0) * bend.cos(),
                    (i % 2) as f32,
                    (along - 3.0).max(0.0) * bend.sin(),
                );
                // The first piece is the only one of its kind. After it, everything comes twice.
                let across = if i < 2 { 0.9 } else { 0.1 + 0.2 * ((i / 2 - 1) % 3) as f32 };
                Vertex {
                    position: place,
                    normal: Vec3::Z,
                    uv: Vec2::new(across, (i % 2) as f32 * 0.5 + i as f32 * 0.0),
                    weights: vec![(usize::from(along > 3.0), 1.0)],
                }
            };
            let triangles = (0..12).map(|i| if i % 2 == 0 { [i, i + 1, i + 2] } else { [i + 1, i, i + 2] }).collect();
            Meshes {
                vertices: (0..14).map(point).collect(),
                groups: vec![crate::mesh::Group { material: "glove".into(), triangles }],
                folders: vec![],
            }
        };
        let (flat, bent) = (strip(0.0), strip(1.0));
        let pairs = Surface::new(&flat, [0]).pairs(&Surface::new(&bent, [0]));
        assert!(pairs.len() >= 30 && pairs.iter().all(|(a, b)| a == b), "{pairs:?}");
        let bones = ["Bip01_L_Hand", "Bip01_L_Finger2"].map(|name| Bone {
            name: name.into(),
            parent: (name.len() > 13).then_some(0),
            world: Mat4::IDENTITY,
        });
        let rig = Biped { bones: bones.into(), human: vec![Some(HumanBone::LeftHand), Some(HumanBone::LeftMiddleProximal)] };
        let grip = Grip::find(&rig, &flat, &bent);
        assert_eq!((grip.seen.as_slice(), grip.gloves.as_slice()), (&[0, 1][..], &[0][..]));
        let tip = grip.hands.bones[1].world.transform_point3(Vec3::new(6.0, 0.0, 0.0));
        assert!(tip.distance(bent.vertices[12].position) < 0.01, "{tip}");
    }
}
