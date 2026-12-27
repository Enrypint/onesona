//! Unity's materials. Every shader names its settings in its own way, but most agree on the important ones.

use super::yaml::{Value, objects};
use crate::Files;
use crate::scene::{Alpha, Material};

const MATERIAL: u32 = 21;
const PICTURE: [&str; 10] = [
    "_MainTex",
    "_BaseMap",
    "_BaseColorMap",
    "_BaseTexture",
    "_MainTexture",
    "_Albedo",
    "_AlbedoMap",
    "_Diffuse",
    "_DiffuseMap",
    "_BaseColorTexture",
];
const COLOR: [&str; 3] = ["_Color", "_BaseColor", "_MainColor"];
const GLOW: [&str; 2] = ["_EmissionMap", "_Emissive_Tex"];
/// The switches for the glow in Poiyomi and in lilToon, with the masks that say where it is.
const GLOWS: [(&str, &str); 2] = [("_EnableEmission", "_EmissionMask"), ("_UseEmission", "_EmissionBlendMask")];
/// Settings that only shaders for drawn-looking characters have: MToon, lilToon, Poiyomi, UnityChan, Unlit WF, Arktoon.
const TOON: [&str; 12] = [
    "_ShadeColor",
    "_ShadeTexture",
    "_ShadowBorder",
    "_Shadow2ndBorder",
    "_LightingMode",
    "_ToonRamp",
    "_Ramp",
    "_1st_ShadeColor",
    "_ShadowColorTex",
    "_TS_Power",
    "_ShadowborderMin",
    "_ShadowRamp",
];

pub fn read(path: &str, files: &mut Files) -> Option<Material> {
    let body = properties(path, files, 0)?;
    let saved = body.get("m_SavedProperties");
    let number = |name: &str| find(saved.get("m_Floats"), name).or_else(|| find(saved.get("m_Ints"), name))?.number();
    let is_on = |name: &str| number(name).is_some_and(|value| value != 0.0);
    let color = |name: &str| {
        let value = find(saved.get("m_Colors"), name)?;
        let channel = |name: &str| value.get(name).number().unwrap_or(1.0) as f32;
        Some([linear(channel("r")), linear(channel("g")), linear(channel("b")), channel("a").clamp(0.0, 1.0)])
    };
    let picture = |name: &str| files.by_guid(find(saved.get("m_TexEnvs"), name)?.get("m_Texture").guid());
    let words: Vec<&str> = ["m_ShaderKeywords", "m_ValidKeywords", "m_InvalidKeywords"]
        .iter()
        .flat_map(|list| [body.get(list)].into_iter().chain(body.get(list).list()))
        .flat_map(|words| words.text().split_whitespace())
        .collect();

    let alpha = {
        let queue = body.get("m_CustomRenderQueue").number().unwrap_or(-1.0);
        let cutoff = Alpha::Mask(number("_Cutoff").unwrap_or(0.5).clamp(0.01, 0.99) as f32);
        let mixes = number("_DstBlend").is_some_and(|factor| factor != 0.0);
        match body.get("stringTagMap").get("RenderType").text() {
            // Some shaders leave the word there when somebody makes them transparent.
            "Opaque" if mixes && queue >= 3000.0 => Some(Alpha::Blend),
            "Transparent" => Some(Alpha::Blend),
            "TransparentCutout" => Some(cutoff),
            "Opaque" => Some(Alpha::Opaque),
            _ if mixes => Some(Alpha::Blend),
            _ if is_on("_AlphaToMask") || words.contains(&"_ALPHATEST_ON") => Some(cutoff),
            _ if queue >= 3000.0 => Some(Alpha::Blend),
            _ if queue >= 2450.0 => Some(cutoff),
            _ if number("_DstBlend").is_some() && queue >= 2000.0 => Some(Alpha::Opaque),
            _ => None,
        }
    };
    // Shaders keep pictures for effects that are switched off.
    let shader = GLOWS.iter().find(|(switch, _)| is_on(switch));
    let glows = shader.is_some() || words.contains(&"_EMISSION");
    let glow = color("_EmissionColor").filter(|_| glows).unwrap_or([0.0, 0.0, 0.0, 1.0]);
    let strength = match shader {
        Some(("_UseEmission", _)) => number("_EmissionBlend").unwrap_or(1.0) as f32 * glow[3],
        _ => number("_EmissionStrength").unwrap_or(1.0) as f32,
    };
    let mut glow_textures: Vec<String> = GLOW.iter().find_map(|name| picture(name)).filter(|_| glows).into_iter().collect();
    glow_textures.extend(shader.and_then(|(_, mask)| picture(mask)));
    let texture = PICTURE.iter().find_map(|name| picture(name));
    if glows && is_on("_EmissionBaseColorAsMap") {
        glow_textures.extend(texture.clone());
    }
    glow_textures.dedup();
    let bump = picture("_BumpMap").filter(|_| number("_UseBumpMap").is_none_or(|on| on != 0.0));
    // lilToon keeps the three numbers in a colour. Poiyomi has one setting for each, and zero changes nothing.
    let adjusted = |name: &str| number(name).unwrap_or_default() as f32;
    let wheel = if is_on("_MainHueShiftToggle") { adjusted("_MainHueShift") } else { 0.0 };
    let tone = match find(saved.get("m_Colors"), "_MainTexHSVG") {
        _ if is_on("_MainColorAdjustToggle") => [wheel, 1.0 + adjusted("_Saturation"), 1.0 + adjusted("_MainBrightness")],
        Some(tone) => [("r", 0.0), ("g", 1.0), ("b", 1.0)].map(|(name, usual)| tone.get(name).number().unwrap_or(usual) as f32),
        None => [0.0, 1.0, 1.0],
    };
    let mut own = COLOR.iter().find_map(|name| color(name)).unwrap_or([1.0; 4]);
    // Poiyomi adds to the transparency at the end. Lenses that only shine have nothing else.
    own[3] = (own[3] + number("_AlphaMod").unwrap_or_default() as f32).clamp(0.0, 1.0);
    Some(Material {
        name: body.get("m_Name").text().to_owned(),
        color: own,
        glow: [glow[0], glow[1], glow[2]].map(|channel| (channel * strength).clamp(0.0, 1.0)),
        texture,
        glow_textures,
        normal_texture: bump,
        alpha,
        tone: Some(tone).filter(|tone| *tone != [0.0, 1.0, 1.0]),
        is_double_sided: ["_Cull", "_CullMode", "_Culling"].iter().find_map(|name| number(name)) == Some(0.0),
        is_toon: TOON
            .iter()
            .any(|name| ["m_Floats", "m_Colors", "m_TexEnvs"].iter().any(|list| find(saved.get(list), name).is_some())),
    })
}

/// The settings of a material on top of those of the one it is a variant of.
fn properties(path: &str, files: &mut Files, depth: usize) -> Option<Value> {
    let text = files.text(path).ok()?;
    let mut body = objects(&text).into_iter().find(|object| object.class == MATERIAL)?.body;
    let parent = files.by_guid(body.get("m_Parent").guid()).filter(|_| depth < 8);
    let Some(parent) = parent.and_then(|parent| properties(&parent, files, depth + 1)) else { return Some(body) };
    let mut saved = parent.get("m_SavedProperties").clone();
    for (list, own) in body.get("m_SavedProperties").entries() {
        let mut all = own.list().to_vec();
        all.extend(saved.get(list).list().iter().cloned());
        saved.set(list, Value::List(all));
    }
    body.set("m_SavedProperties", saved);
    if body.get("stringTagMap").entries().is_empty() {
        body.set("stringTagMap", parent.get("stringTagMap").clone());
    }
    Some(body)
}

/// Settings are lists of maps with one entry each.
fn find<'a>(list: &'a Value, name: &str) -> Option<&'a Value> {
    list.list().iter().flat_map(Value::entries).find(|(key, _)| key == name).map(|(_, value)| value)
}

fn linear(channel: f32) -> f32 {
    if channel <= 0.04045 { channel / 12.92 } else { ((channel + 0.055) / 1.055).powf(2.4) }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn shaders_mean_what_they_show() {
        let mut files = Files::default();
        let mut read = |tags: &str, floats: &str| {
            let text = format!(
                "%YAML 1.1\n--- !u!21 &2100000\nMaterial:\n  m_Name: Lens\n  m_CustomRenderQueue: 3000\n  stringTagMap: {{{tags}}}\n  \
                 m_SavedProperties:\n    m_Floats:\n{floats}\n    m_Colors:\n    - _Color: {{r: 1, g: 1, b: 1, a: 1}}\n    \
                 - _EmissionColor: {{r: 1, g: 0, b: 0, a: 0.5}}\n"
            );
            files.keep("lens.mat", text.into_bytes());
            super::read("lens.mat", &mut files).unwrap()
        };
        let lens = read("RenderType: Opaque", "    - _DstBlend: 10\n    - _AlphaMod: -1");
        assert_eq!((lens.alpha, lens.color[3], lens.glow), (Some(Alpha::Blend), 0.0, [0.0; 3]));
        // Poiyomi has a number for how strong it glows, and lilToon has two others.
        let own = read("RenderType: Opaque", "    - _EnableEmission: 1\n    - _EmissionStrength: 0.25");
        assert_eq!((own.alpha, own.color[3], own.glow), (Some(Alpha::Opaque), 1.0, [0.25, 0.0, 0.0]));
        assert_eq!(read("", "    - _UseEmission: 1\n    - _EmissionStrength: 0").glow, [0.5, 0.0, 0.0]);
        let adjusted =
            "    - _MainColorAdjustToggle: 1\n    - _MainHueShiftToggle: 1\n    - _MainHueShift: 0.5\n    - _Saturation: -1";
        assert_eq!((read("", adjusted).tone, own.tone), (Some([0.5, 0.0, 1.0]), None));
    }
}
