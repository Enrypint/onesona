//! Writes the avatar's materials as the game's own, and lets the hero's health change them.

use std::fmt::Write as _;
use std::fs;
use std::path::Path;

use anyhow::Result;
use image::RgbImage;
use sona::Avatar;
use sona::model::{Alpha, Image, Shading};

use crate::mesh::{Outfit, STATES};

const LOW_HEALTH: f32 = 0.25;
/// Full opacity of a part that can disappear. The game compares it with a limit between 0 and 1.
const SOLID: f32 = 0.8;
const HIDDEN: f32 = 0.99;

/// Writes one material for every slot of the outfit into `folder`, which the game knows as `path`.
pub fn write(avatar: &Avatar, outfit: &Outfit, folder: &Path, path: &str) -> Result<Vec<String>> {
    fs::create_dir_all(folder)?;
    let mut paths = Vec::new();
    for (i, slot) in outfit.slots.iter().enumerate() {
        let shown = || slot.materials.iter().copied().flatten();
        let first = shown().next().expect("slots are visible in some state");
        let material = &avatar.model.materials[first];
        let image = |index: Option<usize>| index.map(|index| &avatar.model.images[index]);
        let save = |name: String, picture: RgbImage| -> Result<String> {
            picture.save(folder.join(&name))?;
            Ok(format!("{path}/{name}"))
        };
        let color = |index: usize| {
            let material = &avatar.model.materials[index];
            let tint = |value: u8, factor: f32| (f32::from(value) * factor).clamp(0.0, 255.0) as u8;
            let [r, g, b, _] = material.color;
            let tinted = |pixel: [u8; 4]| [tint(pixel[0], r), tint(pixel[1], g), tint(pixel[2], b)];
            // Metal has no picture. What it mirrors is up to the game.
            let texture = material.texture.filter(|_| material.shading != Shading::Metal);
            save(format!("{index}_color.png"), picture(image(texture), tinted))
        };

        let mut vmat = Vmat::default();
        for flag in ["F_USE_NPR_LIGHTING", "F_USE_STATUS_EFFECTS_PROXY", "F_NO_SPECULAR_AT_FULL_ROUGHNESS"] {
            vmat.set(flag, "1");
        }
        vmat.set("TextureColor1", &color(first)?);
        let roughness = if material.shading == Shading::Metal { 0.2 } else { 0.9 };
        vmat.set("TextureRoughness1", &format!("[{roughness:.6} {roughness:.6} {roughness:.6} 0.000000]"));
        if material.normal_texture.is_some() {
            let normals = picture(image(material.normal_texture), |[x, y, z, _]| [x, y, z]);
            vmat.set("TextureNormal1", &save(format!("{i}_normal.png"), normals)?);
        }
        if material.double_sided {
            vmat.set("F_RENDER_BACKFACES", "1");
        }

        // Another material in some state is a second texture that takes over.
        if let Some(other) = shown().find(|&other| other != first) {
            vmat.set("TextureAltColor1", &color(other)?);
            vmat.set("TextureAltTextureReveal", "[0.500000 0.500000 0.500000 0.000000]");
            vmat.set("g_flAltTextureAmount1", "0.000000");
            vmat.by_health(
                "g_flAltTextureAmount1",
                slot.materials.map(|material| if material == Some(other) { 1.0 } else { 0.0 }),
            );
        }

        let opacity = |full: f32| {
            let share = full * material.color[3];
            let alpha = |[.., a]: [u8; 4]| if material.alpha == Alpha::Opaque { 255.0 * full } else { f32::from(a) * share };
            save(format!("{i}_opacity.png"), picture(image(material.texture), |pixel| [alpha(pixel) as u8; 3]))
        };
        let hides = slot.materials.contains(&None);
        let either = |shown: f32, hidden: f32| slot.materials.map(|material| if material.is_some() { shown } else { hidden });
        let cutoff = if let Alpha::Mask { cutoff } = material.alpha { cutoff } else { 0.5 };
        if material.alpha == Alpha::Blend {
            vmat.set("F_TRANSLUCENT", "1");
            vmat.set("TextureTranslucency1", &opacity(1.0)?);
            vmat.set("g_flOpacityScale1", "1.000000");
            if hides {
                vmat.by_health("g_flOpacityScale1", either(1.0, 0.0));
            }
        } else if hides || material.alpha != Alpha::Opaque {
            vmat.set("F_ALPHA_TEST", "1");
            // Otherwise distance and angle change the opacity, and hidden parts come back.
            vmat.set("g_flAlphaBoostStrength1", "1.000000");
            vmat.set("g_flAlphaAnglePower1", "0.000000");
            vmat.set("TextureTranslucency1", &opacity(SOLID)?);
            vmat.set("g_flAlphaTestReference1", &format!("{:.6}", cutoff * SOLID));
            if hides {
                vmat.by_health("g_flAlphaTestReference1", either(cutoff * SOLID, HIDDEN));
            }
        }

        let [r, g, b] = material.emissive;
        if r + g + b > 0.0 {
            let glow = picture(image(material.emissive_texture), |[r, g, b, _]| [r.max(g).max(b); 3]);
            vmat.set("F_SELF_ILLUM", "1");
            vmat.set("TextureSelfIllumMask1", &save(format!("{i}_glow.png"), glow)?);
            vmat.set("g_vSelfIllumTint1", &format!("[{r:.6} {g:.6} {b:.6} 0.000000]"));
            vmat.set("g_flSelfIllumScale1", "1.000000");
            // A glowing picture keeps its own colours.
            vmat.set("g_flSelfIllumAlbedoFactor1", if material.emissive_texture.is_some() { "1.000000" } else { "0.000000" });
        }
        fs::write(folder.join(format!("{i}.vmat")), vmat.finish())?;
        paths.push(format!("{path}/{i}.vmat"));
    }
    Ok(paths)
}

#[derive(Default)]
struct Vmat {
    settings: String,
    formulas: String,
}

impl Vmat {
    fn set(&mut self, name: &str, value: &str) {
        let _ = writeln!(self.settings, "\t\"{name}\" \"{value}\"");
    }

    /// Makes a number follow the hero's health, which is a share from 0 to 1. Models without health count as unhurt.
    fn by_health(&mut self, name: &str, [well, low, dead]: [f32; STATES.len()]) {
        let formula = format!("return $ent_health <= 0 ? {dead:.3} : ($ent_health < {LOW_HEALTH} ? {low:.3} : {well:.3});");
        let _ = writeln!(self.formulas, "\t\t\"{name}\" \"{formula}\"");
    }

    fn finish(self) -> String {
        let formulas =
            if self.formulas.is_empty() { String::new() } else { format!("\t\"DynamicParams\"\n\t{{\n{}\t}}\n", self.formulas) };
        format!("\"Layer0\"\n{{\n\t\"shader\" \"pbr.vfx\"\n{}{formulas}}}\n", self.settings)
    }
}

/// Changes every pixel of an image, or of a small white one.
fn picture(image: Option<&Image>, change: impl Fn([u8; 4]) -> [u8; 3]) -> RgbImage {
    let (width, height, pixels) = image.map_or((4, 4, &[255; 64][..]), |image| (image.width, image.height, &image.pixels[..]));
    let changed = pixels.as_chunks::<4>().0.iter().flat_map(|pixel| change(*pixel)).collect();
    RgbImage::from_raw(width, height, changed).expect("images have four bytes per pixel")
}
