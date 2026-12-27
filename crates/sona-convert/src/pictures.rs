//! Textures: reads what artists save, and writes what the engine reads.

use std::io::Cursor;

use glam::Vec2;
use image::codecs::jpeg::JpegEncoder;
use image::imageops::FilterType;
use image::{DynamicImage, ImageFormat, ImageReader, RgbaImage};

use crate::scene::Alpha;

/// Games show no more than this unless the player asks for it.
pub const SIDE: u32 = 2048;

pub fn read(path: &str, bytes: &[u8]) -> Option<RgbaImage> {
    let image = if bytes.starts_with(b"8BPS") {
        photoshop(bytes)?
    } else {
        // Targa files do not say what they are.
        let format = image::guess_format(bytes).ok().or_else(|| ImageFormat::from_path(path).ok())?;
        ImageReader::with_format(Cursor::new(bytes), format).decode().ok()?
    };
    Some(shrink(image, SIDE).into_rgba8())
}

/// One picture that is as bright as all of them together. What is transparent in one of them is dark.
pub fn multiply(images: &[&RgbaImage], side: u32) -> RgbaImage {
    let largest = images.iter().map(|image| image.dimensions()).max().unwrap_or((1, 1));
    let (width, height) = (largest.0.clamp(1, side), largest.1.clamp(1, side));
    let mut all = RgbaImage::from_pixel(width, height, image::Rgba([255; 4]));
    for &image in images {
        let image = image::imageops::resize(image, width, height, FilterType::Triangle);
        for (pixel, other) in all.pixels_mut().zip(image.pixels()) {
            for channel in 0..3 {
                let share = other.0[channel] as u32 * other.0[3] as u32 / 255;
                pixel.0[channel] = (pixel.0[channel] as u32 * share / 255) as u8;
            }
        }
    }
    all
}

pub fn shrink(image: DynamicImage, side: u32) -> DynamicImage {
    if image.width().max(image.height()) > side { image.resize(side, side, FilterType::Triangle) } else { image }
}

/// Photoshop keeps a flat copy of the whole picture at the end of a file.
fn photoshop(bytes: &[u8]) -> Option<DynamicImage> {
    let number =
        |at: usize, size: usize| Some(bytes.get(at..at + size)?.iter().fold(0usize, |number, byte| number << 8 | *byte as usize));
    let is_big = number(4, 2)? == 2;
    let [channels, height, width] = [number(12, 2)?, number(14, 4)?, number(18, 4)?];
    let (depth, mode) = (number(22, 2)?, number(24, 2)?);
    if !matches!(depth, 8 | 16) || !matches!((mode, channels), (3, 3..) | (1, 1..)) || width * height > 1 << 28 {
        return None;
    }
    // Colours, notes and layers come first, each with its length.
    let mut at = 26;
    at += 4 + number(at, 4)?;
    at += 4 + number(at, 4)?;
    let size = if is_big { 8 } else { 4 };
    at += size + number(at, size)?;
    let is_packed = number(at, 2)? == 1;
    if number(at, 2)? > 1 {
        return None;
    }
    at += 2;
    let row = width * depth / 8;
    let mut planes = Vec::with_capacity(row * height * channels.min(4));
    if is_packed {
        let count = if is_big { 4 } else { 2 };
        let mut data = at + channels * height * count;
        for line in 0..channels.min(4) * height {
            let end = data + number(at + line * count, count)?;
            let wanted = planes.len() + row;
            while data < end && planes.len() < wanted {
                match bytes.get(data).copied()? as i8 {
                    -128 => data += 1,
                    run @ ..0 => {
                        planes.extend(std::iter::repeat_n(*bytes.get(data + 1)?, (1 - run as isize) as usize));
                        data += 2;
                    }
                    run => {
                        planes.extend(bytes.get(data + 1..data + 2 + run as usize)?);
                        data += 2 + run as usize;
                    }
                }
            }
            planes.resize(wanted, 0);
            data = end;
        }
    } else {
        planes.extend(bytes.get(at..at + row * height * channels.min(4))?);
    }
    let step = depth / 8;
    let sample = |channel: usize, pixel: usize| planes[channel * row * height + pixel * step];
    let pixels = (0..width * height).flat_map(|pixel| {
        let color = if mode == 3 { [0, 1, 2] } else { [0; 3] };
        let alpha = if mode == 3 && channels >= 4 { sample(3, pixel) } else { 255 };
        [sample(color[0], pixel), sample(color[1], pixel), sample(color[2], pixel), alpha]
    });
    RgbaImage::from_raw(width as u32, height as u32, pixels.collect()).map(DynamicImage::ImageRgba8)
}

/// Where the picture is transparent, seen through the triangles that wear it. `said` is what the file says.
pub fn alpha(image: &RgbaImage, uvs: impl Iterator<Item = [Vec2; 3]>, said: Option<Alpha>) -> Alpha {
    if said == Some(Alpha::Opaque) {
        return Alpha::Opaque;
    }
    let (width, height) = image.dimensions();
    let look = |uv: Vec2| {
        let uv = uv - uv.floor();
        image.get_pixel(((uv.x * width as f32) as u32).min(width - 1), ((uv.y * height as f32) as u32).min(height - 1)).0[3]
    };
    let (mut clear, mut half, mut all) = (0.0, 0.0, 0.0);
    for [a, b, c] in uvs {
        // Large triangles count for more, because more of them is seen.
        let area = ((b - a).perp_dot(c - a)).abs().max(1e-9) as f64;
        for part in [[0.33, 0.33, 0.34], [0.8, 0.1, 0.1], [0.1, 0.8, 0.1], [0.1, 0.1, 0.8]] {
            all += area;
            match look(a * part[0] + b * part[1] + c * part[2]) {
                ..=12 => clear += area,
                13..=242 => half += area,
                _ => {}
            }
        }
    }
    let (clear, half) = (clear / f64::max(all, 1e-12), half / f64::max(all, 1e-12));
    match said {
        // A picture without transparent places looks the same either way, and solid things are drawn right from all sides.
        Some(Alpha::Blend) if half > 0.03 => Alpha::Blend,
        Some(Alpha::Blend) if clear > 0.0 || half > 0.0 => Alpha::Mask(0.5),
        Some(mask @ Alpha::Mask(_)) => mask,
        Some(_) => Alpha::Opaque,
        // Pictures often keep something else in this channel, such as how much a surface shines.
        None if clear > 0.002 && clear > half * 0.5 => Alpha::Mask(0.5),
        None => Alpha::Opaque,
    }
}

/// The file for the model: small, but with transparency only as PNG.
pub fn write(image: &RgbaImage, keeps_alpha: bool) -> (&'static str, Vec<u8>) {
    let mut bytes = Cursor::new(Vec::new());
    if keeps_alpha {
        image.write_to(&mut bytes, ImageFormat::Png).expect("memory takes everything");
        return ("image/png", bytes.into_inner());
    }
    let solid = DynamicImage::ImageRgba8(image.clone()).into_rgb8();
    JpegEncoder::new_with_quality(&mut bytes, 90).encode_image(&solid).expect("memory takes everything");
    ("image/jpeg", bytes.into_inner())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn masks_limit_the_glow() {
        let plain = |side: u32, color: [u8; 4]| RgbaImage::from_pixel(side, side, image::Rgba(color));
        let (glow, mut mask) = (plain(4, [200, 100, 50, 255]), plain(2, [255, 255, 255, 255]));
        mask.put_pixel(0, 0, image::Rgba([0, 0, 0, 255]));
        let both = multiply(&[&glow, &mask], 4);
        assert_eq!(
            (both.dimensions(), both.get_pixel(0, 0).0, both.get_pixel(3, 3).0),
            ((4, 4), [0, 0, 0, 255], [200, 100, 50, 255])
        );
        assert_eq!(multiply(&[&glow, &plain(1, [255, 255, 255, 0])], 2), plain(2, [0, 0, 0, 255]));
    }

    #[test]
    fn reads_photoshop_files() {
        let mut file = b"8BPS\0\x01\0\0\0\0\0\0\0\x03\0\0\0\x01\0\0\0\x03\0\x08\0\x03".to_vec();
        file.extend([0; 12]);
        // Three packed lines: a run of three, three single bytes, and both.
        file.extend([0, 1, 0, 2, 0, 4, 0, 4, 0xfe, 9, 2, 1, 2, 3, 0xff, 5, 0, 6]);
        let image = read("a.psd", &file).unwrap();
        assert_eq!(image.dimensions(), (3, 1));
        assert_eq!(image.into_raw(), [9, 1, 5, 255, 9, 2, 5, 255, 9, 3, 6, 255]);
        assert!(read("a.psd", &file[..file.len() - 1]).is_none());
    }

    #[test]
    fn tells_transparency_from_other_uses() {
        let image = |alpha: fn(u32) -> u8| RgbaImage::from_fn(16, 16, |x, _| image::Rgba([0, 0, 0, alpha(x)]));
        let all = || (0..16).map(|i| [0.0, 1.0, 0.5].map(|y| Vec2::new((i as f32 + 0.5) / 16.0, y)));
        let look = |alpha, said| super::alpha(&image(alpha), all(), said);
        assert_eq!(look(|x| if x < 4 { 0 } else { 255 }, None), Alpha::Mask(0.5));
        assert_eq!(look(|_| 128, None), Alpha::Opaque);
        assert_eq!(look(|_| 128, Some(Alpha::Blend)), Alpha::Blend);
        assert_eq!(look(|_| 255, Some(Alpha::Blend)), Alpha::Opaque);
        assert_eq!(look(|_| 0, Some(Alpha::Opaque)), Alpha::Opaque);
    }
}
