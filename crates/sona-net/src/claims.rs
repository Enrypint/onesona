//! Whom a player id belongs to: the first who came with a secret, for as long as they keep coming back.
//!
//! Each id has a file that holds a hash of the player's secret. Whoever gets hold of the files alone cannot tell whose they are:
//! their names also depend on a secret of the relay, and they only say on which day somebody was here. The minute would show which
//! avatar came with whom.

use std::fs::{self, File};
use std::io::{self, Write};
use std::path::{Path, PathBuf};
use std::time::{Duration, SystemTime};

use crate::{is_hash, kept_secret, pseudonym};

const DAY: Duration = Duration::from_secs(24 * 3600);
/// Someone who lost their secret gets their name back after this time, counted from the beginning of the day of their last visit.
const KEPT: Duration = Duration::from_secs(7 * DAY.as_secs());

pub struct Claims {
    folder: PathBuf,
    secret: String,
}

impl Claims {
    /// `secret` is the file with the relay's secret, which is made the first time. Without it, the relay knows nobody any more.
    pub fn open(folder: &Path, secret: &Path) -> io::Result<Self> {
        let folder = folder.join("claims");
        fs::create_dir_all(&folder)?;
        Ok(Self { folder, secret: kept_secret(secret)? })
    }

    /// Whose the id is: a hash of the secret, or nothing while it is free.
    pub fn owner(&self, player: &str) -> Option<String> {
        fs::read_to_string(self.path(player)).ok().filter(|owner| is_hash(owner))
    }

    /// Gives the id to `owner`, or notes another visit.
    pub fn keep(&self, player: &str, owner: &str) -> io::Result<()> {
        let now = SystemTime::now().duration_since(SystemTime::UNIX_EPOCH).unwrap_or_default().as_secs();
        let mut file = File::create(self.path(player))?;
        file.write_all(owner.as_bytes())?;
        file.set_modified(SystemTime::UNIX_EPOCH + Duration::from_secs(now - now % DAY.as_secs()))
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
        self.folder.join(pseudonym(&self.secret, player))
    }
}
