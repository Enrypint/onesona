//! What the player decided about this program: `app.json` in Sona's folder.

use std::path::{Path, PathBuf};

use indexmap::IndexMap;
use onesona_installer::{Result, Trouble};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use tauri::State;

use crate::App;

const FILE: &str = "app.json";
const RELEASES: &str = "https://api.github.com/repos/Enrypint/onesona/releases/latest";

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct Choices {
    /// Folders of games that the player named.
    pub folders: IndexMap<String, PathBuf>,
    /// `en` or `ru`, or empty for the language of the system.
    pub language: String,
    /// `light` or `dark`, or empty for the look of the system.
    pub theme: String,
    /// Whether to ask GitHub for a newer version when the program opens. None until the player was asked.
    pub asks_for_updates: Option<bool>,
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
    *choices = Choices { language, theme, asks_for_updates, folders: choices.folders.clone() };
    choices.save(&app.sona)
}

/// The number of a newer version, if GitHub knows one. Only asked when the player allows it.
#[tauri::command(async)]
pub fn newest(app: State<App>) -> Option<String> {
    if app.choices().asks_for_updates != Some(true) {
        return None;
    }
    let bytes = onesona_installer::download::ask(RELEASES)?;
    let release: Value = serde_json::from_slice(&bytes).ok()?;
    let version = release["tag_name"].as_str()?.trim_start_matches('v').to_owned();
    onesona_installer::is_newer(&version, env!("CARGO_PKG_VERSION")).then_some(version)
}
