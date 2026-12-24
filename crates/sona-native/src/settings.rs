//! The player's choices. One `settings.json` serves every game, so an avatar is picked once.

use std::path::Path;

use indexmap::IndexMap;
use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};
use sona::manifest::merge;

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct Settings {
    /// Id of the avatar to wear, or empty for the game's own character.
    pub avatar: String,
    pub height: Height,
    pub volume: f32,
    /// Larger textures are scaled down when an avatar loads.
    pub max_texture: u32,
    pub show_others: bool,
    /// Base URL of the multiplayer relay, or empty to stay offline.
    pub relay: String,
    /// Toggle states by avatar id and toggle name.
    pub toggles: IndexMap<String, IndexMap<String, bool>>,
    /// Options that belong to one game's mod, by game.
    pub games: Map<String, Value>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Height {
    /// The avatar keeps its own size.
    Own,
    /// The avatar is scaled to the height of the game's character.
    Game,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            avatar: String::new(),
            height: Height::Own,
            volume: 0.8,
            max_texture: 2048,
            show_others: true,
            relay: String::new(),
            toggles: IndexMap::new(),
            games: Map::new(),
        }
    }
}

impl Settings {
    /// Missing or damaged settings fall back to the defaults.
    pub fn load(path: &Path) -> Self {
        Self::read(path).unwrap_or_default()
    }

    pub fn read(path: &Path) -> Option<Self> {
        serde_json::from_slice(&std::fs::read(path).ok()?).ok()
    }

    pub fn save(&self, path: &Path) -> std::io::Result<()> {
        let draft = path.with_extension("tmp");
        std::fs::write(&draft, serde_json::to_vec_pretty(self)?)?;
        std::fs::rename(draft, path)
    }

    /// Applies a JSON merge patch such as `{"avatar": "dev.sona.pip"}`.
    pub fn patched(&self, patch: &Value) -> serde_json::Result<Self> {
        let mut value = serde_json::to_value(self)?;
        merge(&mut value, patch);
        serde_json::from_value(value)
    }

    /// Changes the saved settings and returns them. Another program may have changed them since these were read.
    pub fn change(&self, path: &Path, patch: &Value) -> Result<Self, String> {
        let saved = Self::read(path).unwrap_or_else(|| self.clone());
        let settings = saved.patched(patch).map_err(|error| error.to_string())?;
        if settings != saved {
            settings.save(path).map_err(|error| error.to_string())?;
        }
        Ok(settings)
    }
}
