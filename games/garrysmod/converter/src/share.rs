//! Packs finished builds and brings them to the relay, for the games of other players.

use std::fs;
use std::io::{self, Write};
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, PoisonError};

use lzma_rust2::{LzmaOptions, LzmaWriter};
use serde_json::{Value, json};
use sha2::{Digest, Sha256};

/// Packs well and needs only 8 MB of memory to unpack.
const LEVEL: u32 = 6;

/// An upload on a thread of its own.
pub struct Share {
    progress: Arc<Mutex<Value>>,
}

impl Share {
    /// `secret` is the player's, see [`sona_net::secret`].
    pub fn start(build: PathBuf, relay: &str, secret: Option<String>) -> Self {
        let progress = Arc::new(Mutex::new(json!({ "state": "working" })));
        let share = Self { progress: progress.clone() };
        let relay = relay.to_owned();
        let work = move || {
            let result = catch_unwind(AssertUnwindSafe(|| upload(&build, &relay, secret.as_deref())));
            let result = result.unwrap_or_else(|_| Err("The build could not be packed.".into()));
            *progress.lock().unwrap_or_else(PoisonError::into_inner) = match result {
                Ok(ticket) => json!({ "state": "done", "ticket": ticket }),
                Err(error) => json!({ "state": "failed", "error": error }),
            };
        };
        if let Err(error) = std::thread::Builder::new().name("sona-share".into()).spawn(work) {
            *share.progress.lock().unwrap_or_else(PoisonError::into_inner) =
                json!({ "state": "failed", "error": error.to_string() });
        }
        share
    }

    /// An upload that the player's settings do not allow.
    pub fn refused() -> Self {
        Self { progress: Arc::new(Mutex::new(json!({ "state": "failed", "error": "The settings do not allow it." }))) }
    }

    /// JSON with a `state`: working, done or failed.
    pub fn progress(&self) -> String {
        self.progress.lock().unwrap_or_else(PoisonError::into_inner).to_string()
    }
}

/// Returns the ticket, with which others find the build and know that they got the right one.
fn upload(build: &Path, relay: &str, secret: Option<&str>) -> Result<String, String> {
    let bytes = packed(build).map_err(|error| error.to_string())?;
    let hash = sona_net::upload(relay, &bytes, secret)?;
    let id = build.file_stem().unwrap_or_default().to_string_lossy();
    let sha: String = Sha256::digest(&bytes).iter().map(|byte| format!("{byte:02x}")).collect();
    Ok(format!("{id}:{}:{hash}:{sha}", bytes.len()))
}

/// A build as it travels. Packing takes seconds, so the result stays next to the build.
fn packed(build: &Path) -> io::Result<Vec<u8>> {
    // An upload from before the map changed may still be at it.
    static TURN: Mutex<()> = Mutex::new(());
    let _turn = TURN.lock().unwrap_or_else(PoisonError::into_inner);
    let file = build.with_extension("lzma");
    if let Ok(bytes) = fs::read(&file) {
        return Ok(bytes);
    }
    let bytes = pack(&fs::read(build)?)?;
    let draft = build.with_extension("lzma.tmp");
    fs::write(&draft, &bytes)?;
    fs::rename(draft, file)?;
    Ok(bytes)
}

/// The format of the game's `util.Decompress`: LZMA with the unpacked size in front.
pub fn pack(bytes: &[u8]) -> io::Result<Vec<u8>> {
    let mut writer = LzmaWriter::new_use_header(Vec::new(), &LzmaOptions::with_preset(LEVEL), Some(bytes.len() as u64))?;
    writer.write_all(bytes)?;
    writer.finish()
}
