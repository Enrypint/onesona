//! What installing means for each game and each mod loader. All of it is data: `games/<game>/install.json` and `loaders.json`.

use std::io::{Cursor, Read};

use indexmap::IndexMap;
use serde::{Deserialize, Serialize};
use zip::ZipArchive;

use crate::archive::unpack;
use crate::{Result, Trouble};

/// `games/<game>/install.json`. Paths are relative to the game's folder.
#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Game {
    #[serde(skip)]
    pub id: String,
    pub name: String,
    /// The number of the game on Steam, for its picture and to find it.
    pub steam: Option<u32>,
    /// Files that prove that a folder is the game, wherever it came from.
    pub has: Vec<String>,
    /// Folders to look into besides those of stores, such as `{appdata}/.minecraft`.
    #[serde(default, rename = "in")]
    pub places: Vec<String>,
    /// Programs that keep the game's files open.
    #[serde(default)]
    pub runs: Vec<String>,
    pub version: Option<Version>,
    /// What the mod needs, by its name in `loaders.json`.
    #[serde(default)]
    pub loaders: Vec<String>,
    /// Where the mod goes instead of the game's folder, such as `{home}/Zomboid`.
    pub to: Option<String>,
    /// The folder that gets the engine's library, unless the mod carries its own.
    pub engine: Option<String>,
    /// Files that the mod needs in more folders than one.
    pub copies: Option<Copies>,
    pub line: Option<Line>,
    /// What the mod makes later out of avatars, such as models in the game's format. It goes with the mod.
    #[serde(default)]
    pub made: Vec<String>,
    /// Settings that the mod writes. The player decides whether they go with it.
    #[serde(default)]
    pub leaves: Vec<String>,
    /// Whether avatars are built into the game's own format.
    #[serde(default)]
    pub builds: bool,
    pub open: Text,
    pub note: Option<Text>,
}

/// Where a game keeps its version number, and the one the mod was made for.
#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Version {
    /// `globalgamemanagers` of a Unity game.
    pub file: String,
    pub made_for: String,
}

/// Puts `files` beside every file that `beside` finds. A `*` in it stands for one folder.
#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Copies {
    pub files: Vec<String>,
    pub beside: String,
}

/// One line in a text file of the game, above or below the first line that reads like another.
#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct Line {
    pub file: String,
    pub text: String,
    pub above: Option<String>,
    pub below: Option<String>,
}

#[derive(Clone, Debug, Deserialize, Serialize)]
pub struct Text {
    pub en: String,
    pub ru: String,
}

/// A program by somebody else that lets a game load mods.
#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Loader {
    pub name: String,
    pub version: String,
    /// Where its authors describe it.
    pub page: String,
    pub files: Vec<Download>,
    /// Small files that need no download, such as the description of a version for a launcher.
    #[serde(default)]
    pub writes: Vec<Written>,
    /// A file that is there when the loader is. Libraries and Java archives also tell their version.
    pub proof: String,
    /// The oldest version that works, as the proof tells it.
    pub least: Option<String>,
    pub line: Option<Line>,
    /// A piece of JSON that the game's launcher needs to see.
    pub json: Option<Json>,
    /// Folders in which other mods live. While one of them has any, the loader stays.
    #[serde(default)]
    pub mods: Vec<String>,
    /// What the loader makes while the game runs. A name with `/` at its end goes only when it is an empty folder.
    #[serde(default)]
    pub leaves: Vec<String>,
}

#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Download {
    pub url: String,
    pub size: u64,
    pub sha256: String,
    /// The folder that the file goes to.
    #[serde(default)]
    pub to: String,
    /// The folder inside an archive whose content is wanted. Files that are no archives have none.
    pub unpack: Option<String>,
}

#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Written {
    pub path: String,
    pub json: serde_json::Value,
}

#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Json {
    /// Launchers that do not have this file do not need it.
    pub file: String,
    /// Merged into the file. What was not there before is taken out again on removal.
    pub add: serde_json::Value,
}

impl Download {
    /// The name of the file, as its address ends.
    pub fn file_name(&self) -> String {
        self.url.trim_end_matches('/').rsplit('/').next().unwrap_or_default().replace("%2B", "+")
    }
}

pub fn loaders() -> IndexMap<String, Loader> {
    serde_json::from_str(include_str!("../loaders.json")).expect("loaders.json is tested")
}

/// A file with its place, relative to some folder, with `/` between folders.
pub type File = (String, Vec<u8>);

/// Our own mods as the program carries them: an archive with `<game>/install.json`, `<game>/files/...`, the engine's library
/// and the sample avatars.
pub struct Pack {
    archive: Vec<u8>,
    pub games: Vec<Game>,
}

const ENGINE: &str = "sona_native.dll";

impl Pack {
    pub fn read(archive: Vec<u8>) -> Result<Self> {
        let mut games = Vec::new();
        for (path, bytes) in unpack(&archive, "")? {
            let Some(id) = path.strip_suffix("/install.json") else { continue };
            let game: Game = serde_json::from_slice(&bytes).map_err(|error| Trouble::failed(&path, error))?;
            games.push(Game { id: id.to_owned(), ..game });
        }
        games.sort_by_key(|game| game.name.to_lowercase());
        Ok(Self { archive, games })
    }

    pub fn game(&self, id: &str) -> Result<&Game> {
        self.games.iter().find(|game| game.id == id).ok_or(Trouble::Missing)
    }

    /// The files of a game's mod, with the engine in its place.
    pub fn files(&self, game: &Game) -> Result<Vec<File>> {
        let mut files = unpack(&self.archive, &format!("{}/files/", game.id))?;
        if let Some(folder) = &game.engine {
            files.push((format!("{folder}/{ENGINE}"), self.one(ENGINE)?));
        }
        Ok(files)
    }

    pub fn avatars(&self) -> Result<Vec<File>> {
        unpack(&self.archive, "avatars/")
    }

    fn one(&self, path: &str) -> Result<Vec<u8>> {
        let mut archive = ZipArchive::new(Cursor::new(&self.archive)).map_err(|error| Trouble::failed(path, error))?;
        let mut file = archive.by_name(path).map_err(|error| Trouble::failed(path, error))?;
        let mut bytes = Vec::new();
        file.read_to_end(&mut bytes).map_err(|error| Trouble::failed(path, error))?;
        Ok(bytes)
    }
}
