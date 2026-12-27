//! Cuts the fitted avatar into the meshes the game wants: a body, a head, and arms or a leg for the first person view.

use std::collections::BTreeMap;

use anyhow::{Result, ensure};
use glam::{Mat3, Mat4, Vec3};
use sona::model::{Delta, Model, Region};
use sona::{Avatar, HumanBone};

use crate::fit::Fit;
use crate::skeletal::*;

/// Blend shapes do not exist in this game. Each shape becomes a few bones that slide by one vector.
pub struct ShapeBone {
    pub shape: usize,
    pub bone: usize,
    /// How far the bone moves for the whole shape, relative to its parent.
    pub slide: Vec3,
}

pub struct SpringBone {
    pub bone: usize,
    /// Share of the chain's sway that this joint adds.
    pub share: f32,
}

pub struct Piece {
    pub mesh: Mesh,
    pub shapes: Vec<ShapeBone>,
    pub springs: Vec<SpringBone>,
}

/// Directions a shape is split into. More follow round movements better.
const SLIDES: usize = 6;
/// A vertex can follow this many shapes at once; each gets an equal share of its weight.
const SHAPES_PER_VERTEX: usize = MAX_INFLUENCES - 1;
/// Script turns every swinging bone in every frame, so only the first ones swing.
const MAX_SPRING_BONES: usize = 24;

/// Which part of the avatar a mesh shows.
pub enum Cut {
    Body,
    Head,
    Arms,
    /// The left one, which kicks.
    Leg,
}

pub struct Cutter<'a> {
    pub avatar: &'a Avatar,
    pub fit: &'a Fit,
    /// Shapes that something in the avatar or in the game's scripts uses.
    pub shapes: &'a [usize],
}

impl Cutter<'_> {
    /// `bones` are the skeleton in the space of the finished mesh, and `bone_of` finds an avatar bone in it.
    /// `to_mesh` takes the game's actor to that space.
    pub fn cut(
        &self,
        cut: Cut,
        bones: Vec<Bone>,
        bone_of: impl Fn(usize) -> usize,
        place: Place,
        to_mesh: Mat4,
    ) -> Result<Piece> {
        let model = &self.avatar.model;
        let mut piece = Piece {
            mesh: Mesh { bones, place, vertices: Vec::new(), sections: Vec::new() },
            shapes: Vec::new(),
            springs: Vec::new(),
        };
        let mut number = BTreeMap::new();
        for (part, triangles) in self.triangles(&cut).into_iter().enumerate().filter(|(_, triangles)| !triangles.is_empty()) {
            let triangles = triangles.iter().map(|triangle| {
                triangle.map(|vertex| {
                    let next = number.len();
                    *number.entry(vertex).or_insert(next) as u16
                })
            });
            piece.mesh.sections.push((part, triangles.collect()));
        }
        let faces: usize = piece.mesh.sections.iter().map(|(_, triangles)| triangles.len()).sum();
        ensure!(
            number.len() <= MAX_VERTICES && faces <= MAX_VERTICES,
            "the model has too many vertices or triangles for POSTAL 2"
        );
        let mut vertices: Vec<u32> = vec![0; number.len()];
        number.iter().for_each(|(vertex, i)| vertices[*i] = *vertex);

        let matrices: Vec<Mat4> = self.fit.matrices.iter().map(|matrix| to_mesh * *matrix).collect();
        let bone_of = self.add_springs(&mut piece, &vertices, &matrices, bone_of, to_mesh);
        for &vertex in &vertices {
            let vertex = &model.vertices[vertex as usize];
            let mut influences: Vec<(usize, f32)> = Vec::new();
            let mut blend = Mat4::ZERO;
            for (joint, weight) in
                vertex.joints.map(usize::from).into_iter().zip(vertex.weights).filter(|(_, weight)| *weight > 0.0)
            {
                blend += matrices[joint] * weight;
                match influences.iter_mut().find(|(bone, _)| *bone == bone_of[joint]) {
                    Some((_, sum)) => *sum += weight,
                    None => influences.push((bone_of[joint], weight)),
                }
            }
            let position = blend.transform_point3(vertex.position);
            let normal = Mat3::from_mat4(blend).inverse().transpose() * vertex.normal;
            piece.mesh.vertices.push(Vertex { position, normal: normal.normalize_or(Vec3::Z), uv: vertex.uv, influences });
        }
        self.add_shapes(&mut piece, &vertices, &matrices);
        ensure!(
            piece.mesh.bones.len() <= MAX_BONES,
            "the model needs {} bones, but the game allows {MAX_BONES}",
            piece.mesh.bones.len()
        );
        for vertex in &mut piece.mesh.vertices {
            vertex.influences.sort_by(|a, b| b.1.total_cmp(&a.1));
            vertex.influences.truncate(MAX_INFLUENCES);
            let sum: f32 = vertex.influences.iter().map(|(_, weight)| weight).sum();
            vertex.influences.iter_mut().for_each(|(_, weight)| *weight /= sum);
        }
        Ok(piece)
    }

    /// The triangles of every part that belong to the cut.
    fn triangles(&self, cut: &Cut) -> Vec<Vec<[u32; 3]>> {
        let model = &self.avatar.model;
        let below = |top: HumanBone| {
            let mut inside: Vec<bool> = Vec::new();
            for (i, bone) in model.bones.iter().enumerate() {
                inside.push(model.human[top] == Some(i) || bone.parent.is_some_and(|parent| inside[parent]));
            }
            inside
        };
        let (head, leg) = (below(HumanBone::Head), below(HumanBone::LeftUpperLeg));
        let arms = [below(HumanBone::LeftUpperArm), below(HumanBone::RightUpperArm)];
        let inside = |bones: &[bool], vertex: u32| bones[heaviest(model, vertex)];
        let regions: &[Region] = match cut {
            Cut::Body => &[Region::Body, Region::Head, Region::LeftArm, Region::RightArm, Region::Collar, Region::Muzzle],
            Cut::Head => &[Region::Head, Region::Muzzle],
            Cut::Arms => &[Region::Body, Region::LeftArm, Region::RightArm, Region::Collar],
            Cut::Leg => &[Region::Body],
        };
        let wanted = |region: Region, triangle: &[u32; 3]| match (cut, region) {
            // The body keeps the rim of the neck, so that no gap opens when the head turns.
            (Cut::Body, Region::Head | Region::Muzzle) => triangle.iter().any(|&vertex| !inside(&head, vertex)),
            // The arms keep the rim of the shoulders, which some weapons bring into view.
            (Cut::Arms, Region::Body | Region::Collar) => {
                triangle.iter().any(|&vertex| arms.iter().any(|arm| inside(arm, vertex)))
            }
            (Cut::Leg, _) => triangle.iter().all(|&vertex| inside(&leg, vertex)),
            _ => true,
        };
        let of_part = |part: &sona::model::Part| {
            let of_region = |&region: &Region| {
                let range = &part.regions[region as usize];
                let triangles = model.indices[range.start as usize..range.end as usize].as_chunks::<3>().0;
                triangles.iter().filter(move |triangle| wanted(region, triangle)).copied().collect::<Vec<_>>()
            };
            regions.iter().flat_map(of_region).collect()
        };
        model.parts.iter().map(of_part).collect()
    }

    /// Gives swinging joints a bone of their own, with the axes of the actor. Returns the bone of every avatar bone.
    fn add_springs(
        &self,
        piece: &mut Piece,
        vertices: &[u32],
        matrices: &[Mat4],
        bone_of: impl Fn(usize) -> usize,
        to_mesh: Mat4,
    ) -> Vec<usize> {
        let model = &self.avatar.model;
        let mut used = vec![false; model.bones.len()];
        for vertex in vertices.iter().map(|&vertex| &model.vertices[vertex as usize]) {
            (0..4).filter(|&k| vertex.weights[k] > 0.0).for_each(|k| used[vertex.joints[k] as usize] = true);
        }
        let joints =
            model.springs.iter().flat_map(|spring| spring.joints.iter().map(|joint| (joint, 1.0 / spring.joints.len() as f32)));
        let joints = joints.filter(|(joint, _)| joint.tail != Vec3::ZERO).map(|(joint, share)| (joint.bone, share));
        let swinging: BTreeMap<usize, f32> = joints.filter(|(bone, _)| used[*bone]).take(MAX_SPRING_BONES).collect();
        let axes = to_mesh.to_scale_rotation_translation().1;
        let mut out: Vec<usize> = Vec::new();
        for (i, bone) in model.bones.iter().enumerate() {
            let inherited = bone.parent.filter(|&parent| self.fit.bones[parent] == self.fit.bones[i]).map(|parent| out[parent]);
            let parent = inherited.unwrap_or_else(|| bone_of(i));
            out.push(match swinging.get(&i) {
                None => parent,
                Some(&share) => {
                    let place = matrices[i].transform_point3(bone.rest.w_axis.truncate());
                    piece.springs.push(SpringBone { bone: piece.mesh.bones.len(), share });
                    piece.mesh.bones.push(Bone {
                        name: format!("spring{i}"),
                        parent,
                        rest: Mat4::from_rotation_translation(axes, place),
                    });
                    piece.mesh.bones.len() - 1
                }
            });
        }
        out
    }

    fn add_shapes(&self, piece: &mut Piece, vertices: &[u32], matrices: &[Mat4]) {
        let model = &self.avatar.model;
        let number: BTreeMap<u32, usize> = vertices.iter().enumerate().map(|(i, vertex)| (*vertex, i)).collect();
        let mut pulls: Vec<Vec<(usize, f32, f32)>> = vec![Vec::new(); vertices.len()];
        for &shape in self.shapes {
            let moved = |delta: &Delta| {
                let vertex = &model.vertices[delta.vertex as usize];
                let turn = (0..4).fold(Mat4::ZERO, |sum, k| sum + matrices[vertex.joints[k] as usize] * vertex.weights[k]);
                Some((*number.get(&delta.vertex)?, turn.transform_vector3(delta.position)))
            };
            let moves: Vec<(usize, Vec3)> = model.shapes[shape].deltas.iter().filter_map(moved).collect();
            let slides = slides(&moves.iter().map(|(_, slide)| *slide).collect::<Vec<_>>());
            for (k, (seed, slide)) in slides.iter().enumerate() {
                let anchor = &piece.mesh.vertices[moves[*seed].0];
                let parent = anchor.influences.iter().max_by(|a, b| a.1.total_cmp(&b.1)).expect("every vertex has a bone").0;
                let rest = Mat4::from_translation(anchor.position);
                let bone = piece.mesh.bones.len();
                piece.mesh.bones.push(Bone { name: format!("shape{shape}_{k}"), parent, rest });
                let turn = piece.mesh.bones[parent].rest.to_scale_rotation_translation().1;
                piece.shapes.push(ShapeBone { shape, bone, slide: turn.inverse() * *slide * SHAPES_PER_VERTEX as f32 });
            }
            for (vertex, movement) in moves {
                if let Some((k, share, _)) = follow(&slides, movement).filter(|(_, share, _)| *share > 0.0) {
                    let bone = piece.mesh.bones.len() - slides.len() + k;
                    pulls[vertex].push((bone, share / SHAPES_PER_VERTEX as f32, movement.length()));
                }
            }
        }
        for (vertex, pulls) in piece.mesh.vertices.iter_mut().zip(&mut pulls) {
            pulls.sort_by(|a, b| b.2.total_cmp(&a.2));
            pulls.truncate(SHAPES_PER_VERTEX);
            let taken: f32 = pulls.iter().map(|(_, share, _)| share).sum();
            // Shapes come first: a vertex that follows some keeps only its heaviest bones.
            vertex.influences.sort_by(|a, b| b.1.total_cmp(&a.1));
            vertex.influences.truncate(MAX_INFLUENCES - pulls.len());
            let kept: f32 = vertex.influences.iter().map(|(_, weight)| weight).sum();
            vertex.influences.iter_mut().for_each(|(_, weight)| *weight *= (1.0 - taken) / kept);
            vertex.influences.extend(pulls.iter().map(|(bone, share, _)| (*bone, *share)));
        }
    }
}

/// The bone that moves a vertex most.
pub fn heaviest(model: &Model, vertex: u32) -> usize {
    let vertex = &model.vertices[vertex as usize];
    let k = (0..4).max_by(|&a, &b| vertex.weights[a].total_cmp(&vertex.weights[b])).expect("four weights");
    vertex.joints[k] as usize
}

/// Picks the few vectors that describe `moves` best, each with the number of the move it was taken from. The next one is
/// always the move that the others describe worst.
fn slides(moves: &[Vec3]) -> Vec<(usize, Vec3)> {
    let mut slides = Vec::new();
    let mut tolerance = 0.0;
    while slides.len() < SLIDES {
        let error = |movement: &Vec3| follow(&slides, *movement).map_or(movement.length(), |(_, _, error)| error);
        let worst = moves.iter().map(error).enumerate().max_by(|a, b| a.1.total_cmp(&b.1));
        let Some((seed, _)) = worst.filter(|(_, error)| *error > tolerance) else { break };
        slides.push((seed, moves[seed]));
        tolerance = slides[0].1.length() * 0.01;
    }
    slides
}

/// The slide that comes closest to a movement, how much of it that takes, and what stays wrong.
fn follow(slides: &[(usize, Vec3)], movement: Vec3) -> Option<(usize, f32, f32)> {
    let share = |slide: Vec3| (movement.dot(slide) / slide.length_squared()).clamp(0.0, 1.0);
    let fits = slides.iter().enumerate().map(|(k, (_, slide))| (k, share(*slide), movement.distance(*slide * share(*slide))));
    fits.min_by(|a, b| a.2.total_cmp(&b.2))
}
