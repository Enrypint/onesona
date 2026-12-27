//! Multiplayer for Sona. Games load the [`Client`]; the relay that connects them is behind the `server` feature.

#[cfg(feature = "server")]
pub mod check;
#[cfg(feature = "server")]
pub mod claims;
mod client;
#[cfg(feature = "server")]
mod limits;
mod pace;
#[cfg(feature = "server")]
mod presence;
#[cfg(feature = "server")]
pub mod server;
#[cfg(feature = "server")]
pub mod storage;
mod transfer;

pub use client::{Client, Event, Status};
pub use transfer::{upload, withdraw};

use std::fs::{self, File};
use std::io::{self, Write};
use std::path::Path;
use std::time::Duration;

/// Both sides give up on a connection that stays silent this long. The relay pings often enough to prevent it.
const IDLE_TIMEOUT: Duration = Duration::from_secs(15);
/// Longest upload or download: a package of the largest size at 1 Mbit/s.
const TRANSFER_TIMEOUT: Duration = Duration::from_secs(300);
/// The most players one connection hears about.
const MAX_WATCHED: usize = 256;
/// Fits the longest watch list, at 64 characters, two quotes and a comma per player.
const MAX_MESSAGE_BYTES: usize = 20 << 10;
/// Services in front of a relay turn away programs that do not say what they are.
const USER_AGENT: &str = concat!("Onesona/", env!("CARGO_PKG_VERSION"));
/// The relay closes a connection with this code when the same player connects again.
const REPLACED: u16 = 4001;
/// And with this one when the player id belongs to another secret.
const TAKEN: u16 = 4002;

/// Hides `name` behind a hash that everyone who knows it and its context can compute.
///
/// Players go by pseudonyms made from the game and their id in it. That is no secret from a relay: there are few enough Steam
/// ids to try them all. Only a code that friends share hides them.
pub fn pseudonym(context: &str, name: &str) -> String {
    let mut hasher = blake3::Hasher::new();
    hasher.update(&(context.len() as u64).to_le_bytes()).update(context.as_bytes()).update(name.as_bytes());
    hasher.finalize().to_string()
}

/// Reads the secret that keeps others from taking this player's names, and makes one the first time.
///
/// Without a file to keep it in there is none: a name claimed with a secret that is then lost is lost for its owner too.
pub fn secret(home: &Path) -> Option<String> {
    kept_secret(&home.join("relay.key")).ok()
}

/// Reads the secret in a file, or makes the file with a new one.
fn kept_secret(path: &Path) -> io::Result<String> {
    if let Ok(mut file) = File::create_new(path) {
        let mut random = [0; 32];
        getrandom::fill(&mut random).map_err(|error| io::Error::other(error.to_string()))?;
        file.write_all(blake3::Hash::from(random).to_hex().as_bytes())?;
    }
    let secret = fs::read_to_string(path)?.trim().to_owned();
    is_hash(&secret).then_some(secret).ok_or_else(|| io::Error::other(format!("there is no secret in {}", path.display())))
}

fn is_hash(text: &str) -> bool {
    text.len() == 64 && text.bytes().all(|byte| matches!(byte, b'0'..=b'9' | b'a'..=b'f'))
}
