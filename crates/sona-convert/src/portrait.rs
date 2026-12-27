//! Draws small pictures of avatars, so that people can choose with their eyes and not by names of files.

use std::io::Cursor;
use std::sync::Arc;

use glam::{Mat3, Mat4, Vec2, Vec3};
use image::{Rgba, RgbaImage};
use sona::instance::{Draw, Instance, Vertex, view};
use sona::metal;
use sona::model::{Alpha, Image, Material, Shading};
use sona::{Avatar, HumanBone, Package};

use crate::Result;

/// Pixels along the side of the textures.
const TEXTURE: u32 = 512;
/// Every pixel is the average of this many along each side.
const FINE: u32 = 2;
/// How far somebody turns away from the camera, in radians.
const TURN: f32 = 0.35;
/// The share of the picture that is filled.
const FILLED: f32 = 0.94;

#[derive(Clone, Copy, PartialEq)]
enum View {
    Whole,
    Face,
}

/// The face of an avatar for lists, as PNG. None if there is hardly anything to see.
pub fn face(package: &Package) -> Option<Vec<u8>> {
    let picture = portrait(package, View::Face, 256, 256).ok()?;
    let filled = picture.pixels().filter(|pixel| pixel.0[3] > 128).count();
    (filled > picture.pixels().len() / 20).then(|| png(&picture))
}

/// The whole avatar, as PNG.
pub fn figure(package: &Package, width: u32, height: u32) -> Result<Vec<u8>> {
    portrait(package, View::Whole, width, height).map(|picture| png(&picture))
}

fn png(picture: &RgbaImage) -> Vec<u8> {
    let mut bytes = Cursor::new(Vec::new());
    picture.write_to(&mut bytes, image::ImageFormat::Png).expect("memory takes everything");
    bytes.into_inner()
}

/// A picture of the avatar in a package as it stands around, with nothing behind it.
fn portrait(package: &Package, what: View, width: u32, height: u32) -> Result<RgbaImage> {
    let avatar = Arc::new(Avatar::load(package, "", TEXTURE)?);
    let model = &avatar.model;
    let rest = std::array::from_fn(|i| model.human.0[i].map(|bone| model.bones[bone].rest));
    let rig = sona::Rig::new(sona::Basis::ENGINE, &rest);
    let mut instance = Instance::new(avatar.clone(), Arc::new(rig));
    instance.update(None, Mat4::IDENTITY, 0.016);

    let mut canvas = Canvas::new(width * FINE, height * FINE);
    let turn = Mat3::from_rotation_y(-TURN);
    let vertices: Vec<Vertex> = instance.vertices().iter().map(|vertex| turned(vertex, turn)).collect();
    let draws: Vec<&Draw> = instance.draws().iter().filter(|draw| draw.views & view::FULL != 0).collect();
    let corners = |draw: &Draw| &model.indices[draw.first_index as usize..][..draw.index_count as usize];
    let shown = || draws.iter().flat_map(|draw| corners(draw)).map(|&corner| corner as usize);
    // Hair and ears have bones of their own. What only the head moves is the face.
    let head = model.human[HumanBone::Head].filter(|_| what == View::Face);
    let is_face = |&corner: &usize| {
        let vertex = &model.vertices[corner];
        (0..4).any(|i| Some(vertex.joints[i] as usize) == head && vertex.weights[i] > 0.6)
    };
    let mut frame = bounds(shown().filter(is_face).map(|corner| vertices[corner].position));
    let mut room = 1.25;
    if frame.is_none() {
        (frame, room) = (bounds(shown().map(|corner| vertices[corner].position)), 1.0);
    }
    let Some((low, high)) = frame else { return Ok(canvas.finish()) };
    let size = (high - low).max(Vec2::splat(1e-3)) * room;
    // A wide tail may leave the picture for the rest to be larger.
    let across = if what == View::Whole { 0.8 } else { 1.0 };
    canvas.scale = (canvas.width as f32 / (size.x * across)).min(canvas.height as f32 / size.y) * FILLED;
    canvas.center = (low + high) / 2.0;

    let (materials, images) = metal::drawn(model);
    let is_clear = |draw: &&&Draw| materials[draw.material as usize].alpha == Alpha::Blend;
    for draw in draws.iter().filter(|draw| !is_clear(draw)).chain(draws.iter().filter(is_clear)) {
        let material = &materials[draw.material as usize];
        for triangle in corners(draw).as_chunks::<3>().0 {
            canvas.triangle(triangle.map(|corner| &vertices[corner as usize]), material, &images);
        }
    }
    Ok(canvas.finish())
}

fn turned(vertex: &Vertex, turn: Mat3) -> Vertex {
    let [position, normal] = [vertex.position, vertex.normal].map(|v| (turn * Vec3::from(v)).into());
    Vertex { position, normal, uv: vertex.uv }
}

fn bounds(points: impl Iterator<Item = [f32; 3]>) -> Option<(Vec2, Vec2)> {
    let points = points.map(|[x, y, _]| Vec2::new(x, y)).filter(|point| point.is_finite());
    points.fold(None, |all: Option<(Vec2, Vec2)>, point| {
        let (low, high) = all.unwrap_or((point, point));
        Some((low.min(point), high.max(point)))
    })
}

struct Canvas {
    width: u32,
    height: u32,
    /// Colours are multiplied with their opacity.
    pixels: Vec<[f32; 4]>,
    /// How near the front of every pixel is.
    fronts: Vec<f32>,
    /// Pixels per metre, and what is in the middle.
    scale: f32,
    center: Vec2,
}

impl Canvas {
    fn new(width: u32, height: u32) -> Self {
        let count = (width * height) as usize;
        let (pixels, fronts) = (vec![[0.0; 4]; count], vec![f32::MIN; count]);
        Self { width, height, pixels, fronts, scale: 1.0, center: Vec2::ZERO }
    }

    fn triangle(&mut self, corners: [&Vertex; 3], material: &Material, images: &[Image]) {
        let half = Vec2::new(self.width as f32, self.height as f32) / 2.0;
        let at = |vertex: &Vertex| {
            let [x, y, _] = vertex.position;
            let place = (Vec2::new(x, y) - self.center) * self.scale;
            half + Vec2::new(place.x, -place.y)
        };
        let [a, b, c] = corners.map(at);
        let area = (b - a).perp_dot(c - a);
        // Down is positive here, so what faces the camera goes the other way around.
        if !area.is_finite() || area == 0.0 || (area > 0.0 && !material.double_sided) {
            return;
        }
        let (low, high) = (a.min(b).min(c).max(Vec2::ZERO), a.max(b).max(c).min(half * 2.0 - 1.0));
        for y in low.y as u32..=high.y.max(0.0) as u32 {
            for x in low.x as u32..=high.x.max(0.0) as u32 {
                let point = Vec2::new(x as f32 + 0.5, y as f32 + 0.5);
                let shares = [(c - b).perp_dot(point - b), (a - c).perp_dot(point - c), (b - a).perp_dot(point - a)];
                let shares = shares.map(|share| share / area);
                if shares.iter().any(|share| *share < 0.0) {
                    continue;
                }
                let mix = |read: fn(&Vertex) -> [f32; 3]| -> Vec3 {
                    corners.iter().zip(shares).map(|(corner, share)| Vec3::from(read(corner)) * share).sum()
                };
                let (place, front) = ((y * self.width + x) as usize, mix(|corner| corner.position).z);
                if front <= self.fronts[place] {
                    continue;
                }
                let uv = mix(|corner| [corner.uv[0], corner.uv[1], 0.0]).truncate();
                let normal = mix(|corner| corner.normal).normalize_or(Vec3::Z);
                let Some(color) = shade(material, images, uv, if area > 0.0 { -normal } else { normal }) else { continue };
                let below = self.pixels[place];
                self.pixels[place] = std::array::from_fn(|i| color[i] + below[i] * (1.0 - color[3]));
                if material.alpha != Alpha::Blend {
                    self.fronts[place] = front;
                }
            }
        }
    }

    fn finish(self) -> RgbaImage {
        RgbaImage::from_fn(self.width / FINE, self.height / FINE, |x, y| {
            let mut sum = [0.0; 4];
            for i in 0..FINE * FINE {
                let place = (y * FINE + i / FINE) * self.width + x * FINE + i % FINE;
                (0..4).for_each(|k| sum[k] += self.pixels[place as usize][k] / (FINE * FINE) as f32);
            }
            let [red, green, blue, alpha] = sum;
            Rgba(
                [red / alpha.max(1e-3), green / alpha.max(1e-3), blue / alpha.max(1e-3), alpha]
                    .map(|c| (c * 255.0).round() as u8),
            )
        })
    }
}

/// The colour of a point, multiplied with its opacity. None where nothing is drawn.
fn shade(material: &Material, images: &[Image], uv: Vec2, normal: Vec3) -> Option<[f32; 4]> {
    let texture = |texture: Option<usize>| texture.map_or([1.0; 4], |texture| sample(&images[texture], uv));
    let own = texture(material.texture);
    let alpha = match material.alpha {
        Alpha::Opaque => 1.0,
        Alpha::Mask { cutoff } if own[3] * material.color[3] < cutoff => return None,
        Alpha::Mask { .. } => 1.0,
        Alpha::Blend => own[3] * material.color[3],
    };
    if alpha < 0.01 {
        return None;
    }
    let light = match material.shading {
        Shading::Unlit => 1.0,
        _ => 0.74 + 0.26 * (normal.dot(Vec3::new(0.35, 0.6, 0.72)) * 0.75 + 0.45).clamp(0.0, 1.0),
    };
    let glow = if material.emissive == [0.0; 3] { [0.0; 4] } else { texture(material.emissive_texture) };
    let color = |i: usize| (own[i] * material.color[i] * light + glow[i] * material.emissive[i]).min(1.0) * alpha;
    Some([color(0), color(1), color(2), alpha])
}

/// A point of a texture between its four nearest pixels.
fn sample(image: &Image, uv: Vec2) -> [f32; 4] {
    let size = Vec2::new(image.width as f32, image.height as f32);
    let place = (uv - uv.floor()) * size - 0.5;
    if !place.is_finite() {
        return [1.0; 4];
    }
    let (corner, share) = (place.floor(), place - place.floor());
    let pixel = |x: f32, y: f32| {
        let [x, y] = [(x, size.x), (y, size.y)].map(|(at, size)| at.rem_euclid(size) as usize);
        let start = (y * image.width as usize + x) * 4;
        std::array::from_fn::<f32, 4, _>(|i| image.pixels[start + i] as f32 / 255.0)
    };
    let [a, b, c, d] = [(0.0, 0.0), (1.0, 0.0), (0.0, 1.0), (1.0, 1.0)].map(|(x, y)| pixel(corner.x + x, corner.y + y));
    std::array::from_fn(|i| {
        let [top, bottom] = [(a, b), (c, d)].map(|(left, right)| left[i] + (right[i] - left[i]) * share.x);
        top + (bottom - top) * share.y
    })
}
