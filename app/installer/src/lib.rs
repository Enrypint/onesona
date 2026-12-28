//! Puts Sona's mods into games and takes them out again. Nothing here shows a window, and nothing here starts a
//! program that was downloaded.

pub mod archive;
mod change;
pub mod computer;
pub mod download;
mod equip;
pub mod game;
mod install;
mod launcher;
mod permission;
mod record;
#[cfg(test)]
mod tests;
mod text;
mod version;

use std::io;
use std::path::{Path, PathBuf};

use serde::Serialize;

pub use computer::{Computer, Store};
pub use equip::{equip, left};
pub use install::{Consent, Installer, LoaderState, Need, State, Status, Step, Takeout};
pub use record::hash_of;
pub use version::is_newer;

pub type Result<T, E = Trouble> = std::result::Result<T, E>;

/// Why something could not be done. The window has its own words for each.
#[derive(Debug, thiserror::Error, Serialize)]
#[serde(tag = "kind", rename_all = "camelCase")]
pub enum Trouble {
    #[error("this game was not found")]
    Missing,
    #[error("the folder is not the one of this game")]
    WrongFolder,
    #[error("the folder has no {}", files.join(", "))]
    Lacks { files: Vec<String> },
    #[error("{name} is too old")]
    Old { name: String },
    #[error("the game is running")]
    Running,
    #[error("the mod cannot go in yet: {need:?}")]
    Needs { need: Need },
    #[error("no permission to write into {folder}")]
    Forbidden { folder: PathBuf },
    #[error("other files are in the way: {}", files.join(", "))]
    Foreign { files: Vec<String> },
    #[error("{name} cannot be downloaded: {reason}")]
    Offline { name: String, reason: String },
    #[error("{name} is not the file that Sona knows, so it was thrown away")]
    Changed { name: String },
    #[error("the server does not hand out {name} now")]
    Refused { name: String },
    /// A text file of the game that is gone or has no place for our line.
    #[error("the game's file {file} is damaged")]
    Damaged { file: String },
    #[error("{lacks} bytes more are needed on the disk of {folder}")]
    Full { folder: PathBuf, lacks: u64 },
    #[error("cancelled")]
    Cancelled,
    #[error("{what}: {reason}")]
    Failed { what: String, reason: String },
}

impl Trouble {
    pub fn failed(what: impl ToString, reason: impl ToString) -> Self {
        Self::Failed { what: what.to_string(), reason: reason.to_string() }
    }
}

/// Names the file in errors of the system, and tells missing permission apart.
trait At<T> {
    fn at(self, path: &Path) -> Result<T>;
}

impl<T> At<T> for io::Result<T> {
    fn at(self, path: &Path) -> Result<T> {
        // Windows' number for a file that another program holds open.
        const IN_USE: i32 = 32;
        self.map_err(|error| match error.kind() {
            io::ErrorKind::PermissionDenied => Trouble::Forbidden { folder: path.parent().unwrap_or(path).to_owned() },
            _ if cfg!(windows) && error.raw_os_error() == Some(IN_USE) => Trouble::Running,
            _ => Trouble::failed(path.display(), error),
        })
    }
}
