//! What the player decided about this program: `app.json` in Sona's folder.

use std::path::{Path, PathBuf};

use indexmap::IndexMap;
use onesona_installer::{Result, Trouble};
use serde::{Deserialize, Serialize};
use tauri::State;

use crate::App;

const FILE: &str = "app.json";

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct Choices {
    /// Folders of games that the player named.
    pub folders: IndexMap<String, PathBuf>,
    /// `en` or `ru`, or empty for the language of the system.
    pub language: String,
    /// `light` or `dark`, or empty for the look of the system.
    pub theme: String,
    /// Whether this program and the mods renew themselves. None until the player was asked, and until then nothing asks GitHub.
    pub asks_for_updates: Option<bool>,
    /// The SHA-256 of the sample avatars that came from here, by file.
    pub samples: IndexMap<String, String>,
}

impl Choices {
    pub fn load(sona: &Path) -> Self {
        std::fs::read(sona.join(FILE)).ok().and_then(|bytes| serde_json::from_slice(&bytes).ok()).unwrap_or_default()
    }

    pub fn save(&self, sona: &Path) -> Result<()> {
        let (file, draft) = (sona.join(FILE), sona.join(FILE).with_extension("tmp"));
        let bytes = serde_json::to_vec_pretty(self).expect("choices serialise");
        let saved = std::fs::create_dir_all(sona).and_then(|()| std::fs::write(&draft, bytes));
        saved.and_then(|()| std::fs::rename(&draft, &file)).map_err(|error| Trouble::failed(file.display(), error))
    }
}

#[tauri::command]
pub fn choices(app: State<App>) -> Choices {
    app.choices().clone()
}

#[tauri::command]
pub fn choose(app: State<App>, language: String, theme: String, asks_for_updates: Option<bool>) -> Result<()> {
    let mut choices = app.choices();
    *choices = Choices { language, theme, asks_for_updates, ..choices.clone() };
    choices.save(&app.sona)
}
