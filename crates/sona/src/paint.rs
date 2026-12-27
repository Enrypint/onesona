//! What an author changes about the materials of a model: colours, light, transparency and pictures.

use std::collections::HashMap;

use crate::Result;
use crate::check::Problem;
use crate::limits;
use crate::manifest::{Color, Manifest, MaterialSettings, Transparency};
use crate::model::{Alpha, Image, Material, Model};

/// A picture that a material wants instead of the one in the model.
pub enum Wanted<'a> {
    /// The path of a file in the package.
    File(&'a str),
    Toned(&'a Image, Tone),
}

/// A change of all colours of a picture.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Tone {
    /// In turns of the colour wheel, from 0 to 1.
    pub hue: f32,
    pub saturation: f32,
    pub brightness: f32,
}

impl Tone {
    fn of(settings: &MaterialSettings) -> Option<Self> {
        let MaterialSettings { hue, saturation, brightness, .. } = *settings;
        let is_plain = hue == 0.0 && saturation == 1.0 && brightness == 1.0;
        let number = |number: f32, usual: f32| if number.is_finite() { number } else { usual };
        let hue = (number(hue, 0.0) / 360.0).rem_euclid(1.0);
        (!is_plain).then(|| Self {
            hue,
            saturation: number(saturation, 1.0).max(0.0),
            brightness: number(brightness, 1.0).max(0.0),
        })
    }

    /// The numbers as something that can be compared and hashed.
    pub fn key(self) -> [u32; 3] {
        [self.hue, self.saturation, self.brightness].map(f32::to_bits)
    }

    pub fn paint(self, image: &Image) -> Image {
        let mut pixels = image.pixels.to_vec();
        // Neighbours often have the same colour.
        let (mut before, mut after) = ([0; 3], self.shade([0; 3]));
        for pixel in pixels.as_chunks_mut::<4>().0 {
            let [red, green, blue, _] = *pixel;
            if before != [red, green, blue] {
                before = [red, green, blue];
                after = self.shade(before);
            }
            pixel[..3].copy_from_slice(&after);
        }
        Image::new(image.width, image.height, pixels)
    }

    /// Turns the hue as programs for pictures do, so that grey stays grey and white stays white. This runs for every pixel while
    /// somebody pulls at a slider, so it does without divisions and remainders.
    fn shade(self, color: [u8; 3]) -> [u8; 3] {
        let [red, green, blue] = color.map(i32::from);
        let (most, least) = (red.max(green).max(blue), red.min(green).min(blue));
        let range = most - least;
        let (offset, distance) = match most {
            _ if most == red => (0.0, green - blue),
            _ if most == green => (2.0, blue - red),
            _ => (4.0, red - green),
        };
        let around = |place: f32| if place >= 6.0 { place - 6.0 } else { place };
        let place = offset + distance as f32 * SHARES[range as usize];
        let place = around(if place < 0.0 { place + 6.0 } else { place } + self.hue * 6.0);
        let share = (range as f32 * SHARES[most as usize] * self.saturation).min(1.0);
        let value = most as f32 * self.brightness;
        [5.0, 3.0, 1.0].map(|offset| {
            let at = around(offset + place);
            (value * (1.0 - share * at.min(4.0 - at).clamp(0.0, 1.0)) + 0.5) as u8
        })
    }
}

/// One divided by every number that a channel can have.
static SHARES: [f32; 256] = {
    let mut shares = [0.0; 256];
    let mut i = 1;
    while i < 256 {
        shares[i] = 1.0 / i as f32;
        i += 1;
    }
    shares
};

/// Applies the settings of the manifest. `picture_at` makes the pictures, so that editors keep those that did not change.
pub fn paint(
    model: &mut Model,
    manifest: &Manifest,
    picture_at: impl Fn(Wanted) -> Result<Image>,
    problems: &mut Vec<Problem>,
) -> Result<()> {
    for (name, settings) in &manifest.materials {
        let Some(source) = settings.copy.as_ref() else { continue };
        if model.materials.iter().any(|material| material.name == *name) {
            continue;
        }
        let Some(material) = model.materials.iter().find(|material| material.name == *source) else {
            let message = format!("no material is named `{source}`. Choose another one.");
            problems.push(Problem::fatal(["materials", name, "copy"], message));
            continue;
        };
        model.materials.push(Material { name: name.clone(), ..material.clone() });
        limits::MATERIALS.check(model.materials.len())?;
    }
    let mut pixels = limits::PIXELS.quota();
    model.images.iter().try_for_each(|image| pixels.take(limits::pixels(image)))?;
    // Materials that want the same thing share it.
    let mut files: HashMap<&str, usize> = HashMap::new();
    let mut tones: HashMap<(usize, [u32; 3]), usize> = HashMap::new();
    let mut keep = |images: &mut Vec<Image>, image: Image| -> Result<usize> {
        pixels.take(limits::pixels(&image))?;
        images.push(image);
        Ok(images.len() - 1)
    };
    for (name, settings) in &manifest.materials {
        let own: Vec<usize> = (0..model.materials.len()).filter(|&i| model.materials[i].name == *name).collect();
        if own.is_empty() && settings.copy.is_none() {
            let message = format!("no material is named `{name}`. Remove it.");
            problems.push(Problem::fatal(["materials", name], message));
        }
        for i in own {
            let mut texture = model.materials[i].texture;
            if let Some(path) = &settings.texture {
                if !files.contains_key(path.as_str()) {
                    match picture_at(Wanted::File(path)) {
                        Ok(image) => _ = files.insert(path, keep(&mut model.images, image)?),
                        Err(error) => problems
                            .push(Problem::fatal(["materials", name, "texture"], format!("{error}. Choose the picture again."))),
                    }
                }
                texture = files.get(path.as_str()).copied().or(texture);
            }
            let mut color = model.materials[i].color;
            if let Some(Color(rgb)) = settings.color {
                color[..3].copy_from_slice(&rgb.map(|channel| channel as f32 / 255.0));
            }
            if let Some(tone) = Tone::of(settings) {
                match texture {
                    Some(image) => {
                        let place = match tones.get(&(image, tone.key())) {
                            Some(&known) => known,
                            None => {
                                let toned = picture_at(Wanted::Toned(&model.images[image], tone))?;
                                keep(&mut model.images, toned)?
                            }
                        };
                        tones.insert((image, tone.key()), place);
                        texture = Some(place);
                    }
                    None => {
                        let bytes = [color[0], color[1], color[2]].map(|channel| (channel.clamp(0.0, 1.0) * 255.0).round() as u8);
                        color[..3].copy_from_slice(&tone.shade(bytes).map(|channel| channel as f32 / 255.0));
                    }
                }
            }
            let share =
                |number: Option<f32>, usual: f32| number.filter(|number| number.is_finite()).unwrap_or(usual).clamp(0.0, 1.0);
            color[3] = share(settings.opacity, color[3]);
            let material = &mut model.materials[i];
            (material.texture, material.color) = (texture, color);
            if let Some(Color(rgb)) = settings.glow {
                material.emissive = rgb.map(|channel| channel as f32 / 255.0);
            }
            let own = if let Alpha::Mask { cutoff } = material.alpha { cutoff } else { 0.5 };
            let cutout = Alpha::Mask { cutoff: share(settings.cutoff, own) };
            material.alpha = match (settings.transparency, material.alpha) {
                (Some(Transparency::None), _) => Alpha::Opaque,
                (Some(Transparency::Cutout), _) | (None, Alpha::Mask { .. }) => cutout,
                (Some(Transparency::Blend), _) => Alpha::Blend,
                (None, own) => own,
            };
            material.shading = settings.shading.unwrap_or(material.shading);
            material.double_sided = settings.double_sided.unwrap_or(material.double_sided);
        }
    }
    forget_unused(model);
    Ok(())
}

/// Takes pictures away that no material shows any more. They would only fill the memory of games.
fn forget_unused(model: &mut Model) {
    let textures = |model: &mut Model, change: &mut dyn FnMut(&mut usize)| {
        for material in &mut model.materials {
            let own = [&mut material.texture, &mut material.emissive_texture, &mut material.normal_texture];
            own.into_iter().flatten().for_each(&mut *change);
        }
    };
    let mut is_used = vec![false; model.images.len()];
    textures(model, &mut |image| is_used[*image] = true);
    let places: Vec<usize> = (0..is_used.len()).map(|i| is_used[..i].iter().filter(|used| **used).count()).collect();
    textures(model, &mut |image| *image = places[*image]);
    let mut used = is_used.iter();
    model.images.retain(|_| *used.next().expect("one for every image"));
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tones_turn_the_wheel() {
        let tone = |hue: f32, saturation: f32, brightness: f32| {
            Tone::of(&MaterialSettings { hue, saturation, brightness, ..Default::default() }).unwrap_or(Tone {
                hue: 0.0,
                saturation: 1.0,
                brightness: 1.0,
            })
        };
        assert_eq!(tone(120.0, 1.0, 1.0).shade([255, 0, 0]), [0, 255, 0]);
        assert_eq!(tone(-60.0, 1.0, 1.0).shade([255, 0, 0]), [255, 0, 255]);
        assert_eq!(tone(77.0, 3.0, 1.0).shade([90, 90, 90]), [90, 90, 90]);
        assert_eq!(tone(0.0, 0.0, 1.0).shade([200, 100, 50]), [200, 200, 200]);
        assert_eq!(tone(0.0, 1.0, 0.5).shade([200, 100, 50]), [100, 50, 25]);
        assert_eq!(tone(0.0, 1.0, 9.0).shade([200, 100, 50]), [255, 255, 255]);
        for color in [[0, 0, 0], [255, 255, 255], [12, 200, 99], [255, 128, 3], [1, 2, 250]] {
            assert_eq!(tone(0.0, 1.0, 1.0).shade(color), color);
            assert_eq!(tone(360.0, 1.0, 1.0).shade(color), color);
        }
    }
}
