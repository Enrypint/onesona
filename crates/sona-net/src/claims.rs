//! Whom a player id belongs to: the first who came with a secret, for as long as they keep coming back.
//!
//! Each id has a file, named after a hash of the id, that holds a hash of the secret. Its modification time is the last visit.

use std::fs;
use std::io;
use std::path::{Path, PathBuf};
use std::time::Duration;

use crate::is_hash;

/// Someone who lost their secret gets their name back after this time without visits.
const KEPT: Duration = Duration::from_secs(7 * 24 * 3600);

pub struct Claims {
    folder: PathBuf,
}

impl Claims {
    pub fn open(folder: &Path) -> io::Result<Self> {
        let folder = folder.join("claims");
        fs::create_dir_all(&folder)?;
        Ok(Self { folder })
    }

    /// Whose the id is: a hash of the secret, or nothing while it is free.
    pub fn owner(&self, player: &str) -> Option<String> {
        fs::read_to_string(self.path(player)).ok().filter(|owner| is_hash(owner))
    }

    /// Gives the id to `owner`, or notes another visit.
    pub fn keep(&self, player: &str, owner: &str) -> io::Result<()> {
        fs::write(self.path(player), owner)
    }

    pub fn release(&self, player: &str) -> io::Result<()> {
        fs::remove_file(self.path(player))
    }

    pub fn tidy(&self) -> io::Result<()> {
        for entry in fs::read_dir(&self.folder)? {
            let entry = entry?;
            if entry.metadata()?.modified()?.elapsed().is_ok_and(|age| age > KEPT) {
                fs::remove_file(entry.path())?;
            }
        }
        Ok(())
    }

    fn path(&self, player: &str) -> PathBuf {
        self.folder.join(blake3::hash(player.as_bytes()).to_hex().as_str())
    }
}
