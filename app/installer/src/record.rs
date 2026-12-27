//! What Sona changed in a game: `installed/<game>.json`. It is written before the first change, so that an installation that
//! was cut off can be undone, and it is the only thing that removing goes by.

use std::fs;
use std::io::Write;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};

use crate::game::Line;
use crate::install::VERSION;
use crate::{At, Result, Trouble};

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Record {
    pub folder: PathBuf,
    /// The version of the program that installed this.
    #[serde(default)]
    pub version: String,
    /// False from before the first change until after the last one.
    pub finished: bool,
    pub files: Vec<Placed>,
    /// Folders that were not there before, outer ones first.
    pub folders: Vec<PathBuf>,
    pub lines: Vec<PlacedLine>,
    pub merges: Vec<Merge>,
    /// Whether the player was given the right to write into the folder.
    #[serde(default)]
    pub permission: bool,
    /// The player switched the avatars off, so our line is missing on purpose.
    #[serde(default)]
    pub off: bool,
    /// Files of an older version that this one has no more. Only an unfinished record has any.
    #[serde(default)]
    pub gone: Vec<Placed>,
    /// What to go back to when this installation stays unfinished.
    #[serde(default)]
    pub previous: Option<Box<Record>>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Placed {
    pub path: PathBuf,
    /// SHA-256 of what was written.
    pub hash: String,
    pub part: Part,
    /// A copy of what was there before, for undoing.
    #[serde(default)]
    pub before: Option<PathBuf>,
    /// A copy of somebody else's file that was here. It comes back when this one goes.
    #[serde(default)]
    pub lent: Option<PathBuf>,
    /// The file was there already, so undoing leaves it alone.
    #[serde(default)]
    pub found: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Part {
    Mod,
    Loader,
    /// An avatar that was built for the game.
    Avatar,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct PlacedLine {
    pub path: PathBuf,
    pub part: Part,
    pub line: Line,
    /// SHA-256 of the file with the line, and a copy of the one without, for undoing.
    pub hash: String,
    #[serde(default)]
    pub before: Option<PathBuf>,
}

/// Something merged into a JSON file, with the patch that takes it out again.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Merge {
    pub path: PathBuf,
    pub part: Part,
    pub undo: serde_json::Value,
    pub hash: String,
    #[serde(default)]
    pub before: Option<PathBuf>,
}

impl Record {
    pub fn new(folder: &Path) -> Self {
        Self {
            folder: folder.to_owned(),
            version: VERSION.to_owned(),
            finished: false,
            files: Vec::new(),
            folders: Vec::new(),
            lines: Vec::new(),
            merges: Vec::new(),
            permission: false,
            off: false,
            gone: Vec::new(),
            previous: None,
        }
    }

    pub fn load(path: &Path) -> Result<Option<Self>> {
        match fs::read(path) {
            Ok(bytes) => serde_json::from_slice(&bytes).map(Some).map_err(|error| Trouble::failed(path.display(), error)),
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => Ok(None),
            Err(error) => Err(error).at(path),
        }
    }

    pub fn save(&self, path: &Path) -> Result<()> {
        write(path, &serde_json::to_vec_pretty(self).expect("records serialise"))
    }

    pub fn file(&self, path: &Path) -> Option<&Placed> {
        self.files.iter().find(|file| file.path == path)
    }

    pub fn has(&self, part: Part) -> bool {
        self.files.iter().any(|file| file.part == part)
            || self.lines.iter().any(|line| line.part == part)
            || self.merges.iter().any(|merge| merge.part == part)
    }

    /// Puts everything back as it was before an unfinished installation, and returns the record from before it. What
    /// cannot be put back is reported after the rest is done.
    pub fn undo(self) -> Result<Option<Record>> {
        let files = self.files.iter().filter(|file| !file.found).map(|file| (&file.path, &file.hash, file.before.as_ref()));
        let texts = self.lines.iter().map(|line| (&line.path, &line.hash, &line.before));
        let texts = texts.chain(self.merges.iter().map(|merge| (&merge.path, &merge.hash, &merge.before)));
        let texts = texts.filter_map(|(path, hash, before)| Some((path, hash, Some(before.as_ref()?))));
        let changed: Vec<_> = files.chain(texts).map(|(path, hash, before)| put_back(path, hash, before)).collect();
        let gone: Vec<_> =
            self.gone.iter().filter(|file| !file.path.exists()).map(|file| restore(&file.path, file.before.as_ref())).collect();
        remove_empty(&self.folders);
        changed.into_iter().chain(gone).collect::<Result<()>>()?;
        Ok(self.previous.map(|previous| *previous))
    }
}

/// Undoes one write, unless it has not happened yet.
fn put_back(path: &Path, hash: &String, before: Option<&PathBuf>) -> Result<()> {
    remove(&draft(path))?;
    if hash_of(path)?.as_ref() == Some(hash) { restore(path, before) } else { Ok(()) }
}

fn restore(path: &Path, before: Option<&PathBuf>) -> Result<()> {
    match before {
        Some(before) => write(path, &fs::read(before).at(before)?),
        None => remove(path),
    }
}

/// Writes a file whole or not at all.
pub fn write(path: &Path, bytes: &[u8]) -> Result<()> {
    let draft = draft(path);
    let mut file = fs::File::create(&draft).at(path)?;
    let written = file.write_all(bytes).and_then(|()| file.sync_all());
    drop(file);
    // Some players protect a file of the game from its updates. It stays protected.
    let protected = fs::metadata(path).map(|about| about.permissions()).ok().filter(|rights| rights.readonly());
    if let Some(mut rights) = protected.clone() {
        #[allow(clippy::permissions_set_readonly_false)]
        rights.set_readonly(false);
        fs::set_permissions(path, rights).at(path)?;
    }
    written.and_then(|()| fs::rename(&draft, path)).at(path).inspect_err(|_| _ = fs::remove_file(&draft))?;
    protected.map_or(Ok(()), |rights| fs::set_permissions(path, rights).at(path))
}

fn draft(path: &Path) -> PathBuf {
    let mut name = path.as_os_str().to_owned();
    name.push(".sona-new");
    name.into()
}

/// Deletes a file that may be gone already.
pub fn remove(path: &Path) -> Result<()> {
    match fs::remove_file(path) {
        Err(error) if error.kind() != std::io::ErrorKind::NotFound => Err(error).at(path),
        _ => Ok(()),
    }
}

/// Deletes those of the folders that are empty, inner ones first.
pub fn remove_empty(folders: &[PathBuf]) {
    for folder in folders.iter().rev() {
        let _ = fs::remove_dir(folder);
    }
}

pub fn hash(bytes: &[u8]) -> String {
    hex(&Sha256::digest(bytes))
}

pub fn hex(bytes: &[u8]) -> String {
    bytes.iter().map(|byte| format!("{byte:02x}")).collect()
}

pub fn hash_of(path: &Path) -> Result<Option<String>> {
    Ok(read(path)?.map(|bytes| hash(&bytes)))
}

/// The content of a file, or None when there is none.
pub fn read(path: &Path) -> Result<Option<Vec<u8>>> {
    if path.is_dir() {
        return Ok(None);
    }
    match fs::read(path) {
        Ok(bytes) => Ok(Some(bytes)),
        Err(error) if matches!(error.kind(), std::io::ErrorKind::NotFound | std::io::ErrorKind::NotADirectory) => Ok(None),
        Err(error) => Err(error).at(path),
    }
}
