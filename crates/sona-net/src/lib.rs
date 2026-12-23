//! Multiplayer for Sona. Games load the [`Client`]; the relay that connects them is behind the `server` feature.

mod client;
mod pace;
#[cfg(feature = "server")]
mod packages;
#[cfg(feature = "server")]
mod presence;
#[cfg(feature = "server")]
pub mod server;

pub use client::{Client, Event, Status, upload};

use std::time::Duration;

/// Both sides give up on a connection that stays silent this long. The relay pings often enough to prevent it.
const IDLE_TIMEOUT: Duration = Duration::from_secs(10);
/// Longest upload or download: a package of the largest size at 1 Mbit/s.
const TRANSFER_TIMEOUT: Duration = Duration::from_secs(300);
/// The most players one connection hears about.
const MAX_WATCHED: usize = 256;
/// Fits the longest watch list, at 64 characters, two quotes and a comma per player.
const MAX_MESSAGE_BYTES: usize = 20 << 10;

/// Hides `name` behind a hash that everyone who knows it and its context can compute.
///
/// Players go by pseudonyms made from the game and their id in it, so the relay is told neither.
pub fn pseudonym(context: &str, name: &str) -> String {
    let mut hasher = blake3::Hasher::new();
    hasher.update(&(context.len() as u64).to_le_bytes()).update(context.as_bytes()).update(name.as_bytes());
    hasher.finalize().to_string()
}

fn is_hash(text: &str) -> bool {
    text.len() == 64 && text.bytes().all(|byte| matches!(byte, b'0'..=b'9' | b'a'..=b'f'))
}
