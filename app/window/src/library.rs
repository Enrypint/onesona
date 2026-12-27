//! The avatars on this computer and what every game wears. The games read the same files.

use std::fs;
use std::path::{Path, PathBuf};

use indexmap::IndexMap;
use onesona_installer::{Result, Trouble};
use serde::Serialize;
use serde_json::Value;
use sona::manifest::{Manifest, Toggle};
use sona::{Avatar, Package};
use sona_native::settings::Settings;
use tauri::State;
use tauri::ipc::{Request, Response};

use crate::{App, others, watch};

pub const ICON: &str = "icon.png";
/// Rusk, the sample avatar that suits most games.
const FIRST: &str = "dev.sona.rusk";

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Entry {
    /// The name of the file or folder in the avatars folder.
    file: String,
    id: String,
    name: String,
    authors: Vec<String>,
    toggles: IndexMap<String, Toggle>,
    /// Differs after every change of the file.
    stamp: String,
    /// Why no game can use it.
    error: Option<String>,
}

fn folder(app: &App) -> PathBuf {
    app.sona.join("avatars")
}

fn settings_file(app: &App) -> PathBuf {
    app.sona.join("settings.json")
}

/// The path of an avatar that the page names. The name of a file never leads to another folder.
pub fn place(app: &App, file: &str) -> Result<PathBuf> {
    let is_plain = onesona_installer::archive::is_plain(file) && !file.contains('/');
    is_plain.then(|| folder(app).join(file)).ok_or_else(|| Trouble::failed(file, "this is not the name of an avatar"))
}

fn read(path: &Path) -> sona::Result<Package> {
    if path.is_dir() { Package::read_folder(path) } else { Package::unzip(&fs::read(path)?) }
}

fn write(path: &Path, bytes: &[u8]) -> Result<()> {
    let draft = path.with_extension("tmp");
    let written = path.parent().map_or(Ok(()), fs::create_dir_all).and_then(|()| fs::write(&draft, bytes));
    written.and_then(|()| fs::rename(&draft, path)).map_err(|error| Trouble::failed(path.display(), error))
}

#[tauri::command(async)]
pub fn avatars(app: State<App>) -> Vec<Entry> {
    avatars_in(&app)
}

fn avatars_in(app: &App) -> Vec<Entry> {
    let files = fs::read_dir(folder(app)).into_iter().flatten().flatten().map(|entry| entry.path());
    let is_avatar = |path: &PathBuf| path.extension().is_some_and(|end| end == "sona") || path.join("sona.json").is_file();
    let mut entries: Vec<Entry> = files.filter(is_avatar).map(|path| describe(&path)).collect();
    // Broken ones come last.
    entries.sort_by_key(|entry| (entry.error.is_some(), entry.name.to_lowercase()));
    entries
}

fn describe(path: &Path) -> Entry {
    let file = path.file_name().unwrap_or_default().to_string_lossy().into_owned();
    let stamp = format!("{:?}", watch::stamp(path));
    match read(path).and_then(|package| package.manifest("")) {
        Ok(Manifest { id, name, authors, toggles, .. }) => Entry { file, id, name, authors, toggles, stamp, error: None },
        Err(error) => Entry {
            id: file.clone(),
            name: file.clone(),
            file,
            authors: Vec::new(),
            toggles: IndexMap::new(),
            stamp,
            error: Some(error.to_string()),
        },
    }
}

/// The small picture in a package, or one that is drawn of its avatar. Empty if there is nothing to see.
#[tauri::command(async)]
pub fn icon(app: State<App>, file: String) -> Result<Response> {
    let path = place(&app, &file)?;
    let key = format!("{file} {:?}", watch::stamp(&path));
    if let Some(known) = app.icons().get(&key) {
        return Ok(Response::new(known.clone()));
    }
    let package = read(&path).map_err(|error| Trouble::failed(&file, error))?;
    let icon = package.file(ICON).map(<[u8]>::to_vec).ok().or_else(|| sona_convert::face(&package)).unwrap_or_default();
    app.icons().insert(key, icon.clone());
    Ok(Response::new(icon))
}

/// Dresses a player who never chose anything, so that the first game shows an avatar at once.
pub fn dress_newcomer(app: &App) -> Result<()> {
    let file = settings_file(app);
    if !file.exists() && avatars_in(app).iter().any(|entry| entry.id == FIRST) {
        let patch = serde_json::json!({ "avatar": FIRST });
        Settings::default().change(&file, &patch).map_err(|error| Trouble::failed(file.display(), error))?;
    }
    Ok(())
}

/// The whole package. A folder is packed first.
#[tauri::command(async)]
pub fn read_avatar(app: State<App>, file: String) -> Result<Response> {
    let path = place(&app, &file)?;
    let bytes = if path.is_dir() { read(&path).and_then(|package| package.zip()) } else { fs::read(&path).map_err(Into::into) };
    bytes.map(Response::new).map_err(|error| Trouble::failed(file, error))
}

/// Keeps the avatar that was opened. A newer version takes the place of the old one. Answers with the name of its file.
#[tauri::command(async)]
pub fn add_opened(app: State<App>) -> Result<String> {
    let failed = |error: sona::Error| Trouble::failed("the avatar", error);
    let package = app.opened().take().ok_or_else(|| Trouble::failed("", sona_convert::Error::NoModel))?;
    let id = Avatar::load(&package, "", 1).map_err(failed)?.manifest.id;
    let known = avatars_in(&app).into_iter().find(|entry| entry.error.is_none() && entry.id == id);
    let file = known.map_or_else(
        || id.replace(|c: char| !c.is_ascii_alphanumeric() && c != '.' && c != '-', "_") + ".sona",
        |entry| entry.file,
    );
    let path = place(&app, &file)?;
    if path.is_dir() {
        return Err(Trouble::failed(file, "an unpacked avatar with the same id is there; change that one instead"));
    }
    write(&path, &package.zip().map_err(failed)?)?;
    Ok(file)
}

/// Saves what the editor made of an avatar, into the same file.
#[tauri::command(async)]
pub fn save_avatar(app: State<App>, request: Request) -> Result<()> {
    let tauri::ipc::InvokeBody::Raw(bytes) = request.body() else { return Err(Trouble::failed("the avatar", "it is empty")) };
    let file = request.headers().get("file").and_then(|file| file.to_str().ok()).unwrap_or_default();
    let path = place(&app, file)?;
    if !path.is_dir() {
        return write(&path, bytes);
    }
    // An author's folder stays a folder.
    let package = Package::unzip(bytes).map_err(|error| Trouble::failed(file, error))?;
    for (name, content) in &package.files {
        if !onesona_installer::archive::is_plain(name) {
            return Err(Trouble::failed(name, "this name leads out of the folder"));
        }
        let inner = path.join(name);
        if fs::read(&inner).ok().as_ref() != Some(content) {
            write(&inner, content)?;
        }
    }
    Ok(())
}

/// Moves an avatar to the recycle bin, and deletes it from the relay.
#[tauri::command(async)]
pub fn delete_avatar(app: State<App>, file: String) -> Result<()> {
    let place = place(&app, &file)?;
    others::withdraw(&app, &place)?;
    trash::delete(place).map_err(|error| Trouble::failed(file, error))
}

#[tauri::command]
pub fn settings(app: State<App>) -> Settings {
    Settings::load(&settings_file(&app))
}

#[tauri::command]
pub fn change_settings(app: State<App>, patch: Value) -> Result<Settings> {
    let file = settings_file(&app);
    let _ = fs::create_dir_all(&app.sona);
    Settings::load(&file).change(&file, &patch).map_err(|error| Trouble::failed(file.display(), error))
}
