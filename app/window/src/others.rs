//! What has to do with other players: the avatars that the player met, and taking one's own back from the relay.

use std::panic::{AssertUnwindSafe, catch_unwind};
use std::path::PathBuf;
use std::time::SystemTime;
use std::{fs, io};

use onesona_installer::{Result, Trouble};
use serde::Serialize;
use serde_json::json;
use sona::Package;
use sona_native::settings::{RELAY, Settings};
use tauri::ipc::Response;
use tauri::{AppHandle, State};
use tauri_plugin_opener::OpenerExt;

use crate::{App, library};

/// Older ones are hardly the one that somebody looks for.
const MOST: usize = 40;
const CONTACT: &str = "reports@onesona.app";

/// Somebody else's avatar.
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Met {
    /// The hash of its package, which is its name on the relay too.
    hash: String,
    name: String,
    authors: Vec<String>,
    has_icon: bool,
    /// When this computer got it, in milliseconds since 1970.
    time: u128,
}

/// The newest come first.
#[tauri::command(async)]
pub fn met(app: State<App>) -> Vec<Met> {
    let mut files: Vec<(SystemTime, PathBuf)> = fs::read_dir(app.sona.join("shared"))
        .into_iter()
        .flatten()
        .flatten()
        .filter_map(|file| Some((file.metadata().ok()?.modified().ok()?, file.path())))
        .collect();
    files.sort_by(|one, other| other.cmp(one));
    let describe = |(time, path): (SystemTime, PathBuf)| {
        let hash = path.file_stem()?.to_str().filter(|name| is_hash(name))?.to_owned();
        let package = open(&app, &hash)?;
        let manifest = package.manifest("").ok()?;
        let time = time.duration_since(SystemTime::UNIX_EPOCH).unwrap_or_default().as_millis();
        Some(Met { hash, name: manifest.name, authors: manifest.authors, has_icon: package.file(library::ICON).is_ok(), time })
    };
    files.into_iter().filter_map(describe).take(MOST).collect()
}

#[tauri::command(async)]
pub fn met_icon(app: State<App>, hash: String) -> Result<Response> {
    let package = Some(&hash).filter(|hash| is_hash(hash)).and_then(|hash| open(&app, hash));
    let icon = package.and_then(|package| package.file(library::ICON).ok().map(<[u8]>::to_vec));
    icon.map(Response::new).ok_or_else(|| Trouble::failed(hash, "there is no picture"))
}

/// Strangers made these files, so one that finds a bug must not take the others along.
fn open(app: &App, hash: &str) -> Option<Package> {
    let bytes = fs::read(app.sona.join("shared").join(hash).with_extension("sona")).ok()?;
    catch_unwind(AssertUnwindSafe(|| Package::unzip(&bytes).ok())).ok().flatten()
}

fn is_hash(text: &str) -> bool {
    text.len() == 64 && text.bytes().all(|byte| byte.is_ascii_hexdigit())
}

/// Begins a letter to whoever runs the usual relay. Any other says on its page whom to write to.
#[tauri::command]
pub fn report(handle: AppHandle, app: State<App>, hash: String) -> Result<()> {
    let relay = library::settings(app).relay;
    let is_usual = relay.is_empty() || relay == RELAY;
    let address = if is_usual { format!("mailto:{CONTACT}?subject=Onesona&body=Avatar%20{hash}%0A%0A") } else { relay };
    if !is_hash(&hash) || !["mailto:", "http://", "https://"].iter().any(|start| address.starts_with(start)) {
        return Err(Trouble::failed(address, "nobody can be asked"));
    }
    handle.opener().open_url(&address, None::<&str>).map_err(|error| Trouble::failed(address, error))
}

/// Keeps an avatar on this computer, or lets others see it again.
#[tauri::command(async)]
pub fn keep_private(app: State<App>, file: String, id: String, on: bool) -> Result<Settings> {
    let place = library::place(&app, &file)?;
    let settings =
        library::change_settings(app.clone(), json!({ "private": { id: if on { json!(true) } else { json!(null) } } }))?;
    if on {
        withdraw(&app, &place)?;
    }
    Ok(settings)
}

/// Deletes the player's avatar from the relay, as far as this computer put it there. Nobody has to wait for that, and what
/// does not work now happens by itself after a week.
pub fn withdraw(app: &App, avatar: &std::path::Path) -> Result<()> {
    let failed = |error: io::Error| Trouble::failed(avatar.display(), error);
    sona_native::library::withdraw(&app.sona, avatar).map_err(failed)
}
