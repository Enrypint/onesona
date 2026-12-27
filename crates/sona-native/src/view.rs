//! What a mod reads to draw a character. These structs are part of the C ABI.

use std::ptr::null;

use sona::Instance;
use sona::instance::{Draw, Vertex};
use sona::metal;
use sona::model::{self, Alpha, Shading};

/// One posed character.
#[repr(C)]
pub struct Frame {
    /// Changes when the mod has to fetch and upload [`Model`] again. Characters with the same number share one model.
    pub model: u64,
    pub vertices: *const Vertex,
    pub draws: *const Draw,
    pub vertex_count: u32,
    pub draw_count: u32,
    /// Changes when `draws` does.
    pub look: u32,
}

/// The parts of an avatar that stay the same from frame to frame.
#[repr(C)]
pub struct Model {
    pub indices: *const u32,
    pub materials: *const Material,
    pub images: *const Image,
    pub index_count: u32,
    pub material_count: u32,
    pub image_count: u32,
}

/// Colours are sRGB. Textures are image indices, or -1.
#[repr(C)]
pub struct Material {
    pub color: [f32; 4],
    pub emissive: [f32; 3],
    pub alpha_cutoff: f32,
    pub texture: i32,
    pub emissive_texture: i32,
    pub normal_texture: i32,
    /// 0 opaque, 1 cut out below `alpha_cutoff`, 2 blended.
    pub alpha: u32,
    pub double_sided: u32,
    /// 0 lit, 1 toon, 2 unlit.
    pub shading: u32,
}

/// RGBA, 8 bits per channel, top row first.
#[repr(C)]
pub struct Image {
    pub pixels: *const u8,
    pub width: u32,
    pub height: u32,
}

/// Owns the lists that a [`Model`] points to.
pub struct ModelView {
    pub model: Model,
    _materials: Vec<Material>,
    _images: Vec<Image>,
    _pixels: Vec<model::Image>,
}

impl ModelView {
    /// The view points into `model`, which has to outlive it.
    pub fn new(model: &model::Model) -> Self {
        let (materials, pixels) = metal::drawn(model);
        let materials: Vec<Material> = materials.iter().map(Material::from).collect();
        let images: Vec<Image> = pixels.iter().map(Image::from).collect();
        Self {
            model: Model {
                indices: model.indices.as_ptr(),
                materials: materials.as_ptr(),
                images: images.as_ptr(),
                index_count: model.indices.len() as u32,
                material_count: materials.len() as u32,
                image_count: images.len() as u32,
            },
            _materials: materials,
            _images: images,
            _pixels: pixels,
        }
    }
}

impl From<&model::Material> for Material {
    fn from(material: &model::Material) -> Self {
        let index = |texture: Option<usize>| texture.map_or(-1, |image| image as i32);
        Self {
            color: material.color,
            emissive: material.emissive,
            alpha_cutoff: if let Alpha::Mask { cutoff } = material.alpha { cutoff } else { 0.0 },
            texture: index(material.texture),
            emissive_texture: index(material.emissive_texture),
            normal_texture: index(material.normal_texture),
            alpha: match material.alpha {
                Alpha::Opaque => 0,
                Alpha::Mask { .. } => 1,
                Alpha::Blend => 2,
            },
            double_sided: material.double_sided.into(),
            shading: match material.shading {
                Shading::Lit | Shading::Metal => 0,
                Shading::Toon => 1,
                Shading::Unlit => 2,
            },
        }
    }
}

impl From<&model::Image> for Image {
    fn from(image: &model::Image) -> Self {
        Self { pixels: image.pixels.as_ptr(), width: image.width, height: image.height }
    }
}

impl Frame {
    pub fn new(model: u64) -> Self {
        Self { model, vertices: null(), draws: null(), vertex_count: 0, draw_count: 0, look: 0 }
    }

    pub fn refresh(&mut self, instance: &Instance) {
        self.vertices = instance.vertices().as_ptr();
        self.vertex_count = instance.vertices().len() as u32;
        self.draws = instance.draws().as_ptr();
        self.draw_count = instance.draws().len() as u32;
        self.look = instance.look();
    }
}
