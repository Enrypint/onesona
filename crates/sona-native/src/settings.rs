//! The player's choices. One `settings.json` serves every game, so an avatar is picked once.

use std::path::Path;

use indexmap::IndexMap;
use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};
use sona::manifest::merge;

/// The relay that players meet on unless they choose another.
pub const RELAY: &str = "https://onesona.app";
/// Fewer letters than this could be guessed.
pub const SHORTEST_CODE: usize = 8;

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct Settings {
    /// Id of the avatar to wear, or empty for the game's own character.
    pub avatar: String,
    pub height: Height,
    /// What the player changed about the bodies of avatars, by avatar id.
    pub bodies: IndexMap<String, Body>,
    pub volume: f32,
    /// Larger textures are scaled down when an avatar loads.
    pub max_texture: u32,
    pub show_others: bool,
    /// Whether the avatar's mouth moves when the player speaks into the microphone, in games that know nothing of voices.
    pub microphone: bool,
    /// Whether other players may see the avatar, and the other way round. Without it, nothing goes to a relay.
    pub online: bool,
    /// Whether that goes only for players with the same `code`.
    pub friends_only: bool,
    pub code: String,
    /// Avatars that never leave this computer, by id.
    pub private: IndexMap<String, bool>,
    /// Avatars of others that the player does not want to see, by the hash of the package.
    pub hidden: IndexMap<String, bool>,
    /// Base URL of another relay than [`RELAY`], or empty.
    pub relay: String,
    /// Toggle states by avatar id and toggle name.
    pub toggles: IndexMap<String, IndexMap<String, bool>>,
    /// Options that belong to one game's mod, by game.
    pub games: Map<String, Value>,
    /// What a newer version has written. Games are not all updated at once, and an older one must not lose what it does not know.
    #[serde(flatten)]
    pub newer: Map<String, Value>,
}

/// 1 is as the author made it.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Body {
    /// On top of what [`Height`] says.
    pub size: f32,
    /// Size of the head, compared to the rest.
    pub head: f32,
    /// How much ears, tails and cloth swing.
    pub swing: f32,
}

impl Default for Body {
    fn default() -> Self {
        Self { size: 1.0, head: 1.0, swing: 1.0 }
    }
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
            bodies: IndexMap::new(),
            volume: 0.8,
            max_texture: 2048,
            show_others: true,
            microphone: false,
            online: true,
            friends_only: false,
            code: String::new(),
            private: IndexMap::new(),
            hidden: IndexMap::new(),
            relay: String::new(),
            toggles: IndexMap::new(),
            games: Map::new(),
            newer: Map::new(),
        }
    }
}

impl Settings {
    /// Missing or damaged settings fall back to the defaults. Damaged ones may have kept an avatar private, so then the player
    /// stays offline.
    pub fn load(path: &Path) -> Self {
        Self::read(path).unwrap_or_else(|| Self { online: !path.exists(), ..Self::default() })
    }

    pub fn read(path: &Path) -> Option<Self> {
        serde_json::from_slice(&std::fs::read(path).ok()?).ok()
    }

    pub fn save(&self, path: &Path) -> std::io::Result<()> {
        let draft = path.with_extension("tmp");
        std::fs::write(&draft, serde_json::to_vec_pretty(self)?)?;
        std::fs::rename(draft, path)
    }

    /// The base URL of the relay to use, or nothing while the player wants none. Without a good code, friends cannot be told
    /// from strangers, so then there is none either.
    pub fn relay(&self) -> Option<&str> {
        let is_safe = !self.friends_only || self.circle().len() >= SHORTEST_CODE;
        (self.online && is_safe).then_some(self.address())
    }

    /// The base URL of the relay, whether the player is there or not.
    pub fn address(&self) -> &str {
        if self.relay.is_empty() { RELAY } else { &self.relay }
    }

    /// The code that friends share, or nothing while everybody counts. People write codes in many ways, so only letters and
    /// digits matter.
    pub fn circle(&self) -> String {
        let letters = self.code.chars().filter(|letter| self.friends_only && letter.is_alphanumeric());
        letters.flat_map(char::to_uppercase).collect()
    }

    pub fn is_private(&self, avatar: &str) -> bool {
        self.private.get(avatar).copied().unwrap_or_default()
    }

    pub fn is_hidden(&self, package: &str) -> bool {
        self.hidden.get(package).copied().unwrap_or_default()
    }

    pub fn body(&self, avatar: &str) -> Body {
        self.bodies.get(avatar).copied().unwrap_or_default()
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
