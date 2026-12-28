//! What installing means for each game and each mod loader. All of it is data: `games/<game>/install.json` and `loaders.json`.

use std::io::{Cursor, Read};
use std::sync::Arc;

use indexmap::IndexMap;
use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};
use zip::ZipArchive;

use crate::archive::unpack;
use crate::change::merge;
use crate::launcher::Apart;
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
    /// Other folders in which launchers may run the game.
    pub apart: Option<Apart>,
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
    /// The builds need programs for Windows, so the game is left out on Linux.
    #[serde(default)]
    pub only_windows: bool,
    /// The options of the mod that the program can also change, with what they are at first. They live in the settings under
    /// `games.<game>`.
    #[serde(default)]
    pub options: Map<String, Value>,
    pub open: Text,
    pub note: Option<Text>,
}

impl Game {
    /// Whether the mod is for the version for Windows, which Linux runs with Proton.
    pub fn is_for_windows(&self) -> bool {
        self.has.iter().any(|file| file.ends_with(".exe"))
    }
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

/// One line in a text file of the game: below the first line that reads like another, or at the top of a block.
#[derive(Clone, Debug, Default, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct Line {
    pub file: String,
    pub text: String,
    pub below: Option<String>,
    /// The name of a block. The line has to be the first of its kind there, because the game goes by their order.
    #[serde(default)]
    pub first_in: Option<String>,
    /// Lines that come along unless the file has them.
    #[serde(default)]
    pub with: Vec<String>,
}

#[derive(Clone, Debug, Deserialize, Serialize)]
pub struct Text {
    pub en: String,
    pub ru: String,
}

/// A program by somebody else that lets a game load mods, or that builds avatars for one.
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
    /// A library of Windows whose name the loader has taken, so that games start it. Proton has to be told, or it takes its own.
    pub poses_as: Option<String>,
    /// A piece of JSON that the game's launcher needs to see.
    pub json: Option<Json>,
    /// Folders in which other mods live. While one of them has any, the loader stays.
    #[serde(default)]
    pub mods: Vec<String>,
    /// What the loader makes while the game runs. A name with `/` at its end goes only when it is an empty folder.
    #[serde(default)]
    pub leaves: Vec<String>,
    /// How many bytes it takes on the disk, for programs that are too large to be unpacked in memory.
    #[serde(default)]
    pub room: u64,
    /// What builds do not need of it: beginnings of paths.
    #[serde(default)]
    pub skip: Vec<String>,
}

#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Download {
    /// What the file is called, where its address does not tell.
    pub name: Option<String>,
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
    pub fn file_name(&self) -> String {
        let end = || self.end_of_address();
        self.name.clone().unwrap_or_else(end)
    }

    fn end_of_address(&self) -> String {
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
#[derive(Clone)]
pub struct Pack {
    archive: Arc<Vec<u8>>,
    pub games: Vec<Game>,
}

const ENGINE: &str = "sona_native.dll";

/// Reads an `install.json`. What stands under `linux` in it takes the place of the rest there.
pub fn describe(bytes: &[u8], is_linux: bool) -> serde_json::Result<Game> {
    let mut description: Value = serde_json::from_slice(bytes)?;
    let linux = description.as_object_mut().and_then(|description| description.shift_remove("linux"));
    if let Some(linux) = linux.filter(|_| is_linux) {
        merge(&mut description, &linux);
    }
    serde_json::from_value(description)
}

impl Pack {
    pub fn read(archive: Vec<u8>, is_linux: bool) -> Result<Self> {
        let mut games = Vec::new();
        for (path, bytes) in unpack(&archive, "")? {
            let Some(id) = path.strip_suffix("/install.json") else { continue };
            let game = describe(&bytes, is_linux).map_err(|error| Trouble::failed(&path, error))?;
            games.push(Game { id: id.to_owned(), ..game });
        }
        games.sort_by_key(|game| game.name.to_lowercase());
        Ok(Self { archive: archive.into(), games })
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
        let mut archive = ZipArchive::new(Cursor::new(self.archive.as_slice())).map_err(|error| Trouble::failed(path, error))?;
        let mut file = archive.by_name(path).map_err(|error| Trouble::failed(path, error))?;
        let mut bytes = Vec::new();
        file.read_to_end(&mut bytes).map_err(|error| Trouble::failed(path, error))?;
        Ok(bytes)
    }
}
