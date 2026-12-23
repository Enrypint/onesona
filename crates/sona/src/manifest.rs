//! `sona.json`: everything an author can say about an avatar.

use indexmap::IndexMap;
use serde::{Deserialize, Serialize};
use serde_json::Value;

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
    pub props: IndexMap<String, Prop>,
    pub springs: IndexMap<String, SpringSettings>,
    pub toggles: IndexMap<String, Toggle>,
    pub reactions: IndexMap<String, Reaction>,
}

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

/// Physics for a bone chain of a model that does not carry VRM spring bones.
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(default)]
pub struct SpringSettings {
    /// First bone of the chain; every descendant follows.
    pub bone: String,
    pub stiffness: f32,
    pub drag: f32,
    pub gravity: f32,
    pub radius: f32,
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

impl Default for Prop {
    fn default() -> Self {
        Self { model: String::new(), bone: "hips".into(), position: [0.0; 3], rotation: [0.0; 3], scale: 1.0 }
    }
}

impl Default for SpringSettings {
    fn default() -> Self {
        Self { bone: String::new(), stiffness: 1.0, drag: 0.4, gravity: 0.0, radius: 0.02 }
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
