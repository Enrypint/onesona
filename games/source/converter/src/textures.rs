//! Turns an avatar's materials into the games' materials (VMT) and textures (VTF).

use std::collections::BTreeMap;
use std::fmt::Write as _;

use image::RgbaImage;
use image::imageops::FilterType;
use sona::model::{Alpha, Image, Material, Model, Shading};
use texpresso::{Algorithm, Format, Params};

const SMALLEST: u32 = 64;
const DXT1: u32 = 13;
const DXT5: u32 = 15;
const CLAMPED: u32 = 0x4 | 0x8;
const NORMAL_MAP: u32 = 0x80;
const HAS_ALPHA: u32 = 0x2000;

/// The files of all materials by path. Textures are halved until they fit into `budget` bytes.
/// `folder` lies in `materials`. `slots` lists the names that materials go by in the compiled models.
pub fn write(
    model: &Model,
    folder: &str,
    slots: &[(String, usize)],
    decals: bool,
    max_size: u32,
    budget: usize,
) -> BTreeMap<String, Vec<u8>> {
    let mut textures = BTreeMap::from([("ramp".to_owned(), Texture { image: ramp(), flags: CLAMPED })]);
    let materials = slots.iter().map(|(name, material)| {
        let text = describe(model, &model.materials[*material], folder, decals, &mut textures);
        (format!("materials/{folder}/{name}.vmt"), text.into_bytes())
    });
    let mut files: BTreeMap<String, Vec<u8>> = materials.collect();
    files.insert(format!("materials/{folder}/hidden.vmt"), b"\"UnlitGeneric\"\n{\n\t\"$no_draw\" \"1\"\n}\n".to_vec());

    let mut limit = max_size;
    while limit > SMALLEST && textures.values().map(|texture| texture.size(limit)).sum::<usize>() > budget {
        limit /= 2;
    }
    files.extend(textures.iter().map(|(name, texture)| (format!("materials/{folder}/{name}.vtf"), texture.encode(limit))));
    files
}

fn describe(model: &Model, material: &Material, folder: &str, decals: bool, textures: &mut BTreeMap<String, Texture>) -> String {
    let mut texture = |kind: &str, source: Option<usize>, color: [f32; 4], alpha: bool, flags: u32| {
        let image = tinted(source.map(|image| &model.images[image]), color, alpha);
        let name = format!("{kind}_{}", &blake3::hash(image.as_raw()).to_hex()[..12]);
        let path = format!("{folder}/{name}");
        textures.entry(name).or_insert(Texture { image, flags });
        path
    };
    let is_lit = material.shading != Shading::Unlit;
    let mut text = format!("\"{}\"\n{{\n", if is_lit { "VertexLitGeneric" } else { "UnlitGeneric" });
    let mut set = |name: &str, value: &str| _ = writeln!(text, "\t\"${name}\" \"{value}\"");
    if material.shading == Shading::Metal {
        // Little light of its own, and what the map has around it.
        let [r, g, b, a] = material.color;
        set("basetexture", &texture("base", None, [r * 0.4, g * 0.4, b * 0.4, a], material.alpha != Alpha::Opaque, 0));
        set("envmap", "env_cubemap");
        set("envmaptint", &format!("[{r} {g} {b}]"));
    } else {
        set("basetexture", &texture("base", material.texture, material.color, material.alpha != Alpha::Opaque, 0));
    }
    set("model", "1");
    if is_lit {
        set("halflambert", "1");
        if material.normal_texture.is_some() {
            set("bumpmap", &texture("normal", material.normal_texture, [1.0; 4], false, NORMAL_MAP));
        }
        let [r, g, b] = material.emissive;
        if r + g + b > 0.0 {
            set("detail", &texture("glow", material.emissive_texture, [r, g, b, 1.0], false, 0));
            set("detailscale", "1");
            // Adds the glow after the light.
            set("detailblendmode", "5");
            set("detailblendfactor", "1");
        }
    }
    if material.shading == Shading::Toon {
        set("lightwarptexture", &format!("{folder}/ramp"));
    }
    match material.alpha {
        Alpha::Opaque => {}
        Alpha::Mask { cutoff } => {
            set("alphatest", "1");
            set("alphatestreference", &cutoff.to_string());
            set("allowalphatocoverage", "1");
        }
        Alpha::Blend => set("translucent", "1"),
    }
    if material.double_sided {
        set("nocull", "1");
    }
    if !decals {
        set("nodecal", "1");
    }
    text + "}\n"
}

/// Shade and light with a soft edge between them. The game doubles the values, so half grey is full light.
fn ramp() -> RgbaImage {
    RgbaImage::from_fn(256, 16, |x, _| {
        let lit = ((x as f32 / 255.0 - 0.42) / 0.1).clamp(0.0, 1.0);
        let value = (75.0 + lit * lit * (3.0 - 2.0 * lit) * 53.0) as u8;
        [value, value, value, 255].into()
    })
}

/// The game has no reliable tint for models, so the colour of a material goes into its texture.
fn tinted(source: Option<&Image>, color: [f32; 4], alpha: bool) -> RgbaImage {
    let plain = || RgbaImage::from_pixel(4, 4, [255; 4].into());
    let mut image = source.map_or_else(plain, |source| {
        RgbaImage::from_raw(source.width, source.height, source.pixels.to_vec()).expect("images have four bytes per pixel")
    });
    for pixel in image.pixels_mut() {
        for (channel, factor) in pixel.0.iter_mut().zip(color).filter(|(_, factor)| *factor != 1.0) {
            *channel = (f32::from(*channel) * factor).clamp(0.0, 255.0) as u8;
        }
        if !alpha {
            pixel.0[3] = 255;
        }
    }
    image
}

pub struct Texture {
    pub image: RgbaImage,
    pub flags: u32,
}

impl Texture {
    /// Both sides become powers of two of at most `limit` pixels.
    fn sides(&self, limit: u32) -> (u32, u32) {
        let fit = |side: u32| (1 << side.max(4).ilog2()).min(limit);
        (fit(self.image.width()), fit(self.image.height()))
    }

    fn size(&self, limit: u32) -> usize {
        let (width, height) = self.sides(limit);
        (width * height) as usize * if self.has_alpha() { 4 } else { 2 } / 3
    }

    fn has_alpha(&self) -> bool {
        self.image.pixels().any(|pixel| pixel.0[3] != 255)
    }

    /// Version 7.2 of the format: a header, a tiny preview and all sizes from one pixel to the full image.
    pub fn encode(&self, limit: u32) -> Vec<u8> {
        let (width, height) = self.sides(limit);
        let (format, code, flags) = match self.has_alpha() {
            true => (Format::Bc3, DXT5, self.flags | HAS_ALPHA),
            false => (Format::Bc1, DXT1, self.flags),
        };
        let mut image = match self.image.dimensions() == (width, height) {
            true => self.image.clone(),
            false => image::imageops::resize(&self.image, width, height, FilterType::Triangle),
        };
        let compress = |image: &RgbaImage, format: Format| {
            let (width, height) = (image.width() as usize, image.height() as usize);
            let mut blocks = vec![0; format.compressed_size(width, height)];
            let fast = Params { algorithm: Algorithm::RangeFit, ..Params::default() };
            format.compress(image.as_raw(), width, height, fast, &mut blocks);
            blocks
        };
        let light = [0, 1, 2].map(|channel| {
            let sum: f64 = image.pixels().map(|pixel| (f64::from(pixel.0[channel]) / 255.0).powf(2.2)).sum();
            (sum / f64::from(width * height)) as f32
        });

        let mut preview = None;
        let mut sizes = Vec::new();
        loop {
            sizes.push(compress(&image, format));
            if preview.is_none() && image.width() <= 16 && image.height() <= 16 {
                preview = Some((image.width() as u8, image.height() as u8, compress(&image, Format::Bc1)));
            }
            if image.dimensions() == (1, 1) {
                break;
            }
            image = halved(&image);
        }
        let (preview_width, preview_height, preview) = preview.expect("the smallest size is one pixel");

        let mut file = b"VTF\0".to_vec();
        [7u32, 2, 80].iter().for_each(|value| file.extend(value.to_le_bytes()));
        [width as u16, height as u16].iter().for_each(|side| file.extend(side.to_le_bytes()));
        file.extend(flags.to_le_bytes());
        // One frame, counted from zero, and padding.
        file.extend([1, 0, 0, 0, 0, 0, 0, 0]);
        light.iter().for_each(|channel| file.extend(channel.to_le_bytes()));
        file.extend([0; 4]);
        file.extend(1f32.to_le_bytes());
        file.extend(code.to_le_bytes());
        file.push(sizes.len() as u8);
        file.extend(DXT1.to_le_bytes());
        // The preview's sides, one layer of depth, and padding up to the header's 80 bytes.
        file.extend([preview_width, preview_height, 1, 0]);
        file.resize(80, 0);
        file.extend(preview);
        sizes.iter().rev().for_each(|blocks| file.extend(blocks));
        file
    }
}

/// Averages every four pixels as light, not as numbers, so that small sizes do not get darker.
fn halved(image: &RgbaImage) -> RgbaImage {
    RgbaImage::from_fn((image.width() / 2).max(1), (image.height() / 2).max(1), |x, y| {
        let corners = [(0, 0), (1, 0), (0, 1), (1, 1)]
            .map(|(dx, dy)| image.get_pixel((x * 2 + dx).min(image.width() - 1), (y * 2 + dy).min(image.height() - 1)).0);
        let mean = |channel: usize| corners.iter().map(|corner| f32::from(corner[channel]).powi(2)).sum::<f32>() / 4.0;
        let alpha = corners.iter().map(|corner| u32::from(corner[3])).sum::<u32>() / 4;
        [mean(0).sqrt() as u8, mean(1).sqrt() as u8, mean(2).sqrt() as u8, alpha as u8].into()
    })
}
