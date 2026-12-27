//! Metal shows what is around it instead of a picture. Games know nothing about that: they draw one more picture, and the engine
//! moves its corners along as the avatar and the camera turn.

use std::sync::OnceLock;

use glam::{Vec2, Vec3};

use crate::model::{Image, Material, Model, Shading};

const SIDE: u32 = 256;

/// The materials and pictures of a model as games draw them.
pub fn drawn(model: &Model) -> (Vec<Material>, Vec<Image>) {
    let (mut materials, mut images) = (model.materials.clone(), model.images.clone());
    if materials.iter().any(|material| material.shading == Shading::Metal) {
        images.push(surroundings().clone());
    }
    for material in materials.iter_mut().filter(|material| material.shading == Shading::Metal) {
        material.texture = Some(images.len() - 1);
        (material.emissive_texture, material.normal_texture) = (None, None);
        material.shading = Shading::Lit;
    }
    (materials, images)
}

/// Where a point of a metal surface finds what it mirrors. Both are seen from the camera: Z ahead, Y up and X to the left.
pub fn mirrored(place: Vec3, normal: Vec3) -> [f32; 2] {
    let ray = place.normalize_or(Vec3::Z);
    let normal = if ray.dot(normal) > 0.0 { -normal } else { normal };
    let between = (ray - 2.0 * ray.dot(normal) * normal - Vec3::Z).normalize_or(normal);
    [0.5 - 0.48 * between.x, 0.5 - 0.48 * between.y]
}

/// A ball of chrome in an open place, seen from far away.
fn surroundings() -> &'static Image {
    static PICTURE: OnceLock<Image> = OnceLock::new();
    PICTURE.get_or_init(|| {
        let pixels = (0..SIDE * SIDE).flat_map(|i| {
            let at = Vec2::new((i % SIDE) as f32 + 0.5, (i / SIDE) as f32 + 0.5) / (SIDE as f32 / 2.0) - 1.0;
            let at = Vec2::new(at.x, -at.y).clamp_length_max(1.0);
            let ahead = (1.0 - at.length_squared()).max(0.0).sqrt();
            let direction = Vec3::new(2.0 * ahead * at.x, 2.0 * ahead * at.y, 2.0 * ahead * ahead - 1.0);
            let [red, green, blue] = around(direction).to_array().map(|channel| (channel.clamp(0.0, 1.0) * 255.0) as u8);
            [red, green, blue, 255]
        });
        Image::new(SIDE, SIDE, pixels.collect())
    })
}

/// The colour in a direction: a pale horizon, a blue sky with a bright cloud, and ground that is darkest far away.
fn around(direction: Vec3) -> Vec3 {
    let up = direction.y;
    let sky = Vec3::new(0.90, 0.94, 0.97).lerp(Vec3::new(0.36, 0.47, 0.62), up.max(0.0).powf(0.6));
    let ground = Vec3::new(0.13, 0.13, 0.15).lerp(Vec3::new(0.55, 0.53, 0.52), (-up).max(0.0).powf(0.8));
    let horizon = (up * 14.0 + 0.5).clamp(0.0, 1.0);
    let cloud = ((direction.dot(Vec3::new(-0.45, 0.68, 0.58).normalize()) - 0.86) * 12.0).clamp(0.0, 1.0);
    ground.lerp(sky, horizon).lerp(Vec3::ONE, cloud)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn metal_mirrors_the_sky_above_and_the_ground_below() {
        let light = |normal: Vec3| {
            let [u, v] = mirrored(Vec3::Z * 3.0, normal.normalize());
            let picture = surroundings();
            let place = (v * SIDE as f32) as usize * SIDE as usize + (u * SIDE as f32) as usize;
            picture.pixels[place * 4] as i32
        };
        assert_eq!(mirrored(Vec3::Z * 3.0, Vec3::NEG_Z), [0.5, 0.5], "a wall ahead mirrors who looks at it");
        assert!(light(Vec3::new(0.0, 0.2, -1.0)) > light(Vec3::new(0.0, -0.1, -1.0)) + 60);
        let [left, _] = mirrored(Vec3::Z * 3.0, Vec3::new(0.5, 0.0, -1.0).normalize());
        assert!(left < 0.3, "X is on the left");
    }
}
