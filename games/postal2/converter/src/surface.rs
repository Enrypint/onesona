//! Textures and materials: compressed images with every mip level, and shaders that use them.

use image::imageops::{FilterType, resize};
use image::{Rgba, RgbaImage};
use sona::model::{Alpha, Material, Model, Shading};
use texpresso::{Algorithm, Format, Params};

use crate::package::{Object, Ref, Value, Writer};

/// Numbers of the game's texture formats.
const DXT1: u8 = 3;
const DXT5: u8 = 8;
/// How a shader mixes with what is behind it.
const BLEND_MASKED: u8 = 1;
const BLEND_INVISIBLE: u8 = 4;
/// Compressed blocks are four pixels wide.
const SMALLEST: u32 = 4;

/// Writes every material of the model and one that shows nothing.
pub fn write(package: &mut Writer, model: &Model) -> (Vec<Ref>, Ref) {
    let materials = model.materials.iter().enumerate().map(|(i, material)| write_material(package, model, i, material)).collect();
    let nothing = package.add("Engine.Shader", "Nothing", |package, object| {
        object.properties(package, &[("OutputBlending", Value::Byte(BLEND_INVISIBLE))]);
    });
    (materials, nothing)
}

fn write_material(package: &mut Writer, model: &Model, number: usize, material: &Material) -> Ref {
    // The game has no mirrors for skins, so metal is only plain.
    let texture = material.texture.filter(|_| material.shading != Shading::Metal);
    let base = tinted(model, texture, material.color);
    let see_through = material.alpha != Alpha::Opaque;
    let diffuse = write_texture(package, &format!("Color{number}"), base, see_through);
    let mut values = vec![("Diffuse", Value::Object(diffuse)), ("TwoSided", Value::Bool(material.double_sided))];
    if see_through {
        values.push(("Opacity", Value::Object(diffuse)));
    }
    if matches!(material.alpha, Alpha::Mask { .. }) {
        values.push(("OutputBlending", Value::Byte(BLEND_MASKED)));
    }
    let [r, g, b] = material.emissive;
    if material.shading == Shading::Unlit {
        values.push(("SelfIllumination", Value::Object(diffuse)));
    } else if r.max(g).max(b) > 0.0 {
        let mut glow = tinted(model, material.emissive_texture, [r, g, b, 1.0]);
        glow.pixels_mut().for_each(|Rgba([r, g, b, a])| *a = *(&*r).max(g).max(b));
        let glow = write_texture(package, &format!("Glow{number}"), glow, true);
        values.push(("SelfIllumination", Value::Object(glow)));
        values.push(("SelfIlluminationMask", Value::Object(glow)));
    }
    package.add("Engine.Shader", &format!("Material{number}"), |package, object| object.properties(package, &values))
}

/// The texture times a color, or just the color.
fn tinted(model: &Model, texture: Option<usize>, color: [f32; 4]) -> RgbaImage {
    let mut image = match texture.map(|texture| &model.images[texture]) {
        Some(image) => {
            RgbaImage::from_raw(image.width, image.height, image.pixels.to_vec()).expect("images hold all their pixels")
        }
        None => RgbaImage::from_pixel(SMALLEST, SMALLEST, Rgba([255; 4])),
    };
    for pixel in image.pixels_mut() {
        pixel.0.iter_mut().zip(color).for_each(|(channel, factor)| *channel = (*channel as f32 * factor).min(255.0) as u8);
    }
    image
}

fn write_texture(package: &mut Writer, name: &str, image: RgbaImage, see_through: bool) -> Ref {
    let [width, height] = [image.width(), image.height()].map(|size| size.next_power_of_two().max(SMALLEST));
    let mut level =
        if image.dimensions() == (width, height) { image } else { resize(&image, width, height, FilterType::Triangle) };
    let (number, format) = if see_through { (DXT5, Format::Bc3) } else { (DXT1, Format::Bc1) };
    let mut levels = Vec::new();
    loop {
        let (width, height) = level.dimensions();
        let mut data = vec![0; format.compressed_size(width as usize, height as usize)];
        let params = Params { algorithm: Algorithm::RangeFit, ..Params::default() };
        format.compress(level.as_raw(), width as usize, height as usize, params, &mut data);
        levels.push((width, height, data));
        if width.max(height) == 1 {
            break;
        }
        level = resize(&level, (width / 2).max(1), (height / 2).max(1), FilterType::Triangle);
    }
    package.add("Engine.Texture", name, |package, object: &mut Object| {
        let [width, height] = [width, height].map(|size| Value::Int(size as i32));
        let [wrap_width, wrap_height] = [levels[0].0, levels[0].1].map(|size| Value::Int(size as i32));
        let bits = |size: u32| Value::Byte(size.ilog2() as u8);
        let values = [
            ("bAlphaTexture", Value::Bool(see_through)),
            ("Format", Value::Byte(number)),
            ("UBits", bits(levels[0].0)),
            ("VBits", bits(levels[0].1)),
            ("USize", width),
            ("VSize", height),
            ("UClamp", wrap_width),
            ("VClamp", wrap_height),
        ];
        object.properties(package, &values);
        object.items(levels.iter(), |object, (width, height, data)| {
            object.lazy(data);
            object.ints(&[*width as i32, *height as i32]);
            object.bytes(&[width.ilog2() as u8, height.ilog2() as u8]);
        });
    })
}
