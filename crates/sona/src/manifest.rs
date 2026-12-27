//! `sona.json`: everything an author can say about an avatar.

use indexmap::IndexMap;
use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::model::Shading;
use crate::{Error, Result};

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Manifest {
    /// Reverse-domain identifier, unique per avatar.
    pub id: String,
    pub name: String,
    pub version: String,
    pub authors: Vec<String>,
    pub license: String,
    /// Path of the `.vrm` or `.glb` file.
    pub model: String,
    /// The model's bone for a human one, such as `leftHand`, where names do not tell. An empty name means that it has none.
    pub bones: IndexMap<String, String>,
    /// What the author changes about parts and materials of the model, by their names.
    pub parts: IndexMap<String, PartSettings>,
    pub materials: IndexMap<String, MaterialSettings>,
    pub props: IndexMap<String, Prop>,
    pub springs: IndexMap<String, SpringSettings>,
    /// What springs can hit.
    pub colliders: IndexMap<String, ColliderSettings>,
    pub toggles: IndexMap<String, Toggle>,
    pub reactions: IndexMap<String, Reaction>,
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct PartSettings {
    /// Stays away until a look shows it.
    pub hidden: bool,
}

/// How a material looks. What is empty here stays as the model has it.
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct MaterialSettings {
    /// Makes this a new material that begins like the one with this name. Looks can draw it instead of others.
    pub copy: Option<String>,
    /// A picture in the package.
    pub texture: Option<String>,
    /// Multiplied with the picture.
    pub color: Option<Color>,
    /// How far the colours of the picture turn around the colour wheel, in degrees.
    pub hue: f32,
    pub saturation: f32,
    pub brightness: f32,
    /// Light of its own.
    pub glow: Option<Color>,
    pub transparency: Option<Transparency>,
    /// For a `blend`, from 0 to 1.
    pub opacity: Option<f32>,
    /// The opacity below which a `cutout` has a hole.
    pub cutoff: Option<f32>,
    pub shading: Option<Shading>,
    pub double_sided: Option<bool>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Transparency {
    None,
    /// Every point is there or not, as with leaves and lace.
    Cutout,
    Blend,
}

/// Red, green and blue as on a screen, written like `#ff8800`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Color(pub [u8; 3]);

/// A separate model carried by a bone of the avatar.
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(default)]
pub struct Prop {
    pub model: String,
    pub bone: String,
    pub position: [f32; 3],
    /// Euler angles in degrees, applied in X, Y, Z order.
    pub rotation: [f32; 3],
    pub scale: f32,
}

/// Physics for a chain of bones. It takes the place of what the model says about them.
///
/// Numbers count from 0 to 1, and most can change along the chain.
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(default)]
pub struct SpringSettings {
    /// First bone of the chain; every descendant follows. Human bones never swing, but what hangs on them does.
    pub bone: String,
    /// Bones that stay as they are, with everything on them.
    pub skip: Vec<String>,
    /// Share of the way back to its place that a bone moves in 1/60 of a second.
    pub stiffness: Along,
    /// Share of its speed that it loses in that time.
    pub drag: Along,
    /// How much it keeps its direction when what it hangs on moves.
    pub hold: Along,
    /// How strongly it hangs down. As strong as `stiffness`, it holds a bone halfway. Negative numbers pull up.
    pub gravity: Along,
    /// How much of the gravity is missing in the rest pose.
    pub falloff: Along,
    /// How little it notices that the character walks.
    pub calm: f32,
    /// How little it notices any movement of what it hangs on.
    pub follow: f32,
    /// Metres around the bones that do not enter colliders.
    pub radius: Along,
    pub limit: Option<Limit>,
    pub fork: Fork,
    /// Where the last bones end, relative to them. They stay still if that is where they begin. Without it, they are 7 cm long.
    pub end: Option<[f32; 3]>,
    pub colliders: Vec<String>,
}

/// A number, or a list of numbers spread evenly from the first bone of a chain to the last.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(untagged)]
pub enum Along {
    Same(f32),
    Changing(Vec<f32>),
}

/// How far a bone may turn away from its place, in degrees to each side.
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(default)]
pub struct Limit {
    pub shape: LimitShape,
    pub angle: Along,
    /// Sideways, for a `window`.
    pub side: Along,
    /// Turns what is allowed. Euler angles in degrees, applied in X, Y, Z order.
    pub rotation: [Along; 3],
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum LimitShape {
    #[default]
    Cone,
    /// Back and forth like a door.
    Hinge,
    Window,
}

/// What a bone does that several others hang on.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Fork {
    /// Points at the first of them.
    #[default]
    First,
    /// Stays still.
    Still,
    /// Points at the middle of them.
    Middle,
}

/// Something that the bones of springs do not enter.
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(default)]
pub struct ColliderSettings {
    pub bone: String,
    pub shape: ColliderShape,
    pub radius: f32,
    /// Of a capsule, with its round ends.
    pub height: f32,
    pub position: [f32; 3],
    /// Euler angles in degrees, applied in X, Y, Z order. Capsules and planes point up without it.
    pub rotation: [f32; 3],
    /// Keeps the bones in, not out.
    pub inside: bool,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum ColliderShape {
    #[default]
    Sphere,
    Capsule,
    /// Endless. Bones stay above it.
    Plane,
}

/// A change of appearance. A part listed in any `show` stays hidden until a look shows it.
#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Look {
    pub show: Vec<String>,
    pub hide: Vec<String>,
    /// Material name to the material drawn instead of it.
    pub materials: IndexMap<String, String>,
    /// Blend shape or VRM expression name to its weight.
    pub shapes: IndexMap<String, f32>,
    /// Looks with the same name here take each other's place, such as faces: the later one wins, and only one toggle is on.
    pub group: String,
}

/// A look the player switches.
#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Toggle {
    pub on: bool,
    #[serde(flatten)]
    pub look: Look,
}

/// A look the game switches, with a sound.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Reaction {
    pub on: Trigger,
    #[serde(default)]
    pub tier: Option<Tier>,
    /// How long the look stays after an event. States keep it for as long as they last.
    #[serde(default = "half_second")]
    pub seconds: f32,
    /// One of these sound files is picked at random.
    #[serde(default)]
    pub play: Vec<String>,
    #[serde(flatten)]
    pub look: Look,
}

/// What games report. The first four are events, the rest are states that start and end.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
#[repr(u32)]
pub enum Trigger {
    Damaged,
    Dying,
    Attacking,
    Killing,
    Dead,
    LowHealth,
    Burning,
    Sleeping,
}

/// How hard a hit was. `Big` takes at least a quarter of the full health.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Tier {
    Small,
    Big,
}

impl Manifest {
    /// Reads `sona.json` strictly, so that a misspelt key is an error instead of a setting without effect.
    pub fn read(written: &Value) -> Result<Self> {
        let manifest = Self::deserialize(written).map_err(|error| Error::Manifest(error.to_string()))?;
        let understood = serde_json::to_value(&manifest).expect("manifests serialise");
        match unknown_keys(written, &understood).first() {
            Some(key) => Err(Error::Manifest(format!("unknown key `{key}`"))),
            None => Ok(manifest),
        }
    }
}

impl Manifest {
    /// What to switch for a toggle: itself, and the others of its group when it goes on.
    pub fn switched(&self, name: &str, on: bool) -> impl Iterator<Item = (&str, bool)> {
        let group = self.toggles.get(name).map(|toggle| toggle.look.group.as_str()).filter(|group| on && !group.is_empty());
        let others =
            self.toggles.iter().filter(move |(other, toggle)| *other != name && Some(toggle.look.group.as_str()) == group);
        let own = self.toggles.get_key_value(name).map(|(name, _)| (name.as_str(), on));
        others.map(|(other, _)| (other.as_str(), false)).chain(own)
    }
}

impl Trigger {
    pub const ALL: [Trigger; 8] = {
        use Trigger::*;
        [Damaged, Dying, Attacking, Killing, Dead, LowHealth, Burning, Sleeping]
    };

    pub fn is_state(self) -> bool {
        self as u32 >= Trigger::Dead as u32
    }
}

impl Tier {
    pub fn of(strength: f32) -> Self {
        if strength >= 0.25 { Tier::Big } else { Tier::Small }
    }
}

impl Default for MaterialSettings {
    fn default() -> Self {
        Self {
            copy: None,
            texture: None,
            color: None,
            hue: 0.0,
            saturation: 1.0,
            brightness: 1.0,
            glow: None,
            transparency: None,
            opacity: None,
            cutoff: None,
            shading: None,
            double_sided: None,
        }
    }
}

impl Serialize for Color {
    fn serialize<S: serde::Serializer>(&self, serializer: S) -> std::result::Result<S::Ok, S::Error> {
        let [red, green, blue] = self.0;
        serializer.serialize_str(&format!("#{red:02x}{green:02x}{blue:02x}"))
    }
}

impl<'de> Deserialize<'de> for Color {
    fn deserialize<D: serde::Deserializer<'de>>(deserializer: D) -> std::result::Result<Self, D::Error> {
        let text = String::deserialize(deserializer)?;
        let digits = text.strip_prefix('#').filter(|digits| digits.len() == 6 && digits.bytes().all(|c| c.is_ascii_hexdigit()));
        let number = digits.and_then(|digits| u32::from_str_radix(digits, 16).ok());
        let [_, rgb @ ..] =
            number.ok_or_else(|| serde::de::Error::custom(format!("`{text}` is no colour like `#ff8800`")))?.to_be_bytes();
        Ok(Self(rgb))
    }
}

impl Default for Prop {
    fn default() -> Self {
        Self { model: String::new(), bone: "hips".into(), position: [0.0; 3], rotation: [0.0; 3], scale: 1.0 }
    }
}

impl Default for SpringSettings {
    fn default() -> Self {
        Self {
            bone: String::new(),
            skip: Vec::new(),
            stiffness: 0.15.into(),
            drag: 0.4.into(),
            hold: 0.0.into(),
            gravity: 0.0.into(),
            falloff: 0.0.into(),
            calm: 0.7,
            follow: 0.0,
            radius: 0.02.into(),
            limit: None,
            fork: Fork::First,
            end: None,
            colliders: Vec::new(),
        }
    }
}

impl Default for Limit {
    fn default() -> Self {
        Self { shape: LimitShape::Cone, angle: 45.0.into(), side: 45.0.into(), rotation: [0.0; 3].map(Along::from) }
    }
}

impl Default for ColliderSettings {
    fn default() -> Self {
        Self {
            bone: "hips".into(),
            shape: ColliderShape::Sphere,
            radius: 0.1,
            height: 0.3,
            position: [0.0; 3],
            rotation: [0.0; 3],
            inside: false,
        }
    }
}

impl From<f32> for Along {
    fn from(number: f32) -> Self {
        Self::Same(number)
    }
}

impl Along {
    /// The number at a place of the chain, from 0 for the first bone to 1 for the last.
    pub fn at(&self, place: f32) -> f32 {
        match self {
            Self::Same(number) => *number,
            Self::Changing(numbers) => {
                let Some(last) = numbers.len().checked_sub(1) else { return 0.0 };
                let place = place.clamp(0.0, 1.0) * last as f32;
                let (before, after) = (numbers[place as usize], numbers[(place as usize + 1).min(last)]);
                before + (after - before) * place.fract()
            }
        }
    }
}

fn half_second() -> f32 {
    0.5
}

/// Applies a JSON merge patch (RFC 7396). This is how `games/<game>.json` overrides `sona.json`.
pub fn merge(target: &mut Value, patch: &Value) {
    let Value::Object(patch) = patch else {
        *target = patch.clone();
        return;
    };
    if !target.is_object() {
        *target = Value::Object(Default::default());
    }
    let target = target.as_object_mut().expect("made an object above");
    for (key, value) in patch {
        if value.is_null() {
            target.shift_remove(key);
        } else {
            merge(target.entry(key).or_insert(Value::Null), value);
        }
    }
}

/// The merge patch that turns `base` into `edited`.
pub fn diff(base: &Value, edited: &Value) -> Value {
    let (Value::Object(old), Value::Object(new)) = (base, edited) else { return edited.clone() };
    let changed = new.iter().filter(|(key, value)| old.get(*key) != Some(value));
    let changed = changed.map(|(key, value)| (key.clone(), old.get(key).map_or_else(|| value.clone(), |old| diff(old, value))));
    let removed = old.keys().filter(|key| !new.contains_key(*key)).map(|key| (key.clone(), Value::Null));
    Value::Object(changed.chain(removed).collect())
}

/// Lists the keys of `written` that `understood` does not have, as dotted paths.
fn unknown_keys(written: &Value, understood: &Value) -> Vec<String> {
    let (Value::Object(written), Value::Object(understood)) = (written, understood) else {
        return Vec::new();
    };
    written
        .iter()
        .flat_map(|(key, value)| match understood.get(key) {
            None => vec![key.clone()],
            Some(known) => unknown_keys(value, known).into_iter().map(|rest| format!("{key}.{rest}")).collect(),
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::{diff, merge};
    use serde_json::json;

    #[test]
    fn diff_undoes_merge() {
        let base = json!({ "a": 1, "list": [1, 2], "deep": { "keep": true, "drop": 1, "change": "x" } });
        let edited = json!({ "a": 1, "list": [2], "deep": { "keep": true, "change": "y", "new": { "b": 0 } } });
        let patch = diff(&base, &edited);
        assert_eq!(patch, json!({ "list": [2], "deep": { "change": "y", "new": { "b": 0 }, "drop": null } }));
        let mut patched = base.clone();
        merge(&mut patched, &patch);
        assert_eq!(patched, edited);
        assert_eq!(diff(&base, &base), json!({}));
    }
}
