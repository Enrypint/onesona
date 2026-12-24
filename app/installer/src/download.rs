//! Fetches files whose size and SHA-256 are known beforehand. Anything else is thrown away unread.

use std::fs;
use std::io::Read;
use std::path::Path;
use std::time::Duration;

use ureq::Agent;

use crate::game::Download;
use crate::record::{hash, write};
use crate::{At, Result, Trouble};

const PIECE: usize = 128 << 10;

/// The content of a file, from `folder` if it is there already. `tell` hears how many bytes have come and stops the
/// download by answering false.
pub fn fetch(file: &Download, folder: &Path, tell: &mut dyn FnMut(u64) -> bool) -> Result<Vec<u8>> {
    let kept = folder.join(&file.sha256);
    if let Ok(bytes) = fs::read(&kept)
        && is_expected(file, &bytes)
    {
        return Ok(bytes);
    }
    let bytes = download(file, tell)?;
    if !is_expected(file, &bytes) {
        return Err(Trouble::Changed { name: file.file_name() });
    }
    fs::create_dir_all(folder).at(folder)?;
    write(&kept, &bytes)?;
    Ok(bytes)
}

fn is_expected(file: &Download, bytes: &[u8]) -> bool {
    bytes.len() as u64 == file.size && hash(bytes) == file.sha256
}

/// Asks a server for a short answer, such as the number of the newest version.
pub fn ask(url: &str) -> Option<Vec<u8>> {
    agent().get(url).header("User-Agent", "onesona").call().ok()?.into_body().with_config().limit(1 << 20).read_to_vec().ok()
}

/// Addresses of releases lead to other servers. All of them have to use HTTPS.
fn agent() -> Agent {
    let settings = Agent::config_builder().https_only(true).timeout_connect(Some(Duration::from_secs(20)));
    settings.timeout_recv_response(Some(Duration::from_secs(30))).build().into()
}

fn download(file: &Download, tell: &mut dyn FnMut(u64) -> bool) -> Result<Vec<u8>> {
    let offline = |reason: &dyn ToString| Trouble::Offline { name: file.file_name(), reason: reason.to_string() };
    let mut body = agent().get(&file.url).call().map_err(|error| offline(&error))?.into_body();
    let mut source = body.as_reader().take(file.size + 1);
    let mut bytes = Vec::with_capacity(file.size as usize);
    loop {
        let before = bytes.len();
        source.by_ref().take(PIECE as u64).read_to_end(&mut bytes).map_err(|error| offline(&error))?;
        if bytes.len() == before {
            return Ok(bytes);
        }
        if !tell(bytes.len() as u64) {
            return Err(Trouble::Cancelled);
        }
    }
}
