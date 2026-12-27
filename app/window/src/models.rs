//! Opens models and avatars that the player picks or drops, whatever program they are from.

use std::path::PathBuf;
use std::sync::Arc;

use onesona_installer::{Result, Trouble};
use serde::Serialize;
use sona::Avatar;
use sona_convert::{Bundle, Error, Model, Offer};
use tauri::ipc::{Channel, Response};
use tauri::{AppHandle, DragDropEvent, Manager, State, Window, WindowEvent};
use tauri_plugin_dialog::DialogExt;

use crate::App;

/// What the dialog for files shows.
const ENDINGS: [&str; 10] = ["sona", "vrm", "glb", "fbx", "blend", "unitypackage", "unitypackage.gz", "zip", "7z", "rar"];

/// How large the pictures are out of which the player chooses. Twice as many pixels as the page needs, for sharp screens.
const PICTURE: (u32, u32) = (300, 400);

#[derive(Serialize)]
#[serde(tag = "kind", rename_all = "camelCase", rename_all_fields = "camelCase")]
pub enum Opened {
    /// It waits in [`App::opened`] now. The textures were nowhere.
    Ready {
        missing: Vec<String>,
        /// Without a body it is a thing or a part of somebody else's avatar.
        is_body: bool,
    },
    /// The models are only there if no package has to be chosen before.
    Several {
        bundles: Vec<Bundle>,
        models: Vec<Model>,
    },
    NoBlender,
}

/// Files that hang over the window. The page itself would not learn where they lie.
#[derive(Clone, Serialize)]
#[serde(tag = "kind", rename_all = "camelCase")]
pub enum Drag {
    Over { x: f64, y: f64 },
    Left,
    Dropped { x: f64, y: f64, paths: Vec<PathBuf> },
}

/// Lets the player pick files. None when they closed the dialog.
#[tauri::command(async)]
pub fn pick_model(handle: AppHandle, title: String) -> Option<Vec<PathBuf>> {
    let files = handle.dialog().file().add_filter(title, &ENDINGS).blocking_pick_files()?;
    Some(files.into_iter().filter_map(|file| file.into_path().ok()).collect())
}

/// Lets the player pick a picture for a material.
#[tauri::command(async)]
pub fn pick_picture(handle: AppHandle, title: String) -> Option<PathBuf> {
    handle.dialog().file().add_filter(title, &sona_convert::PICTURES).blocking_pick_file()?.into_path().ok()
}

/// The picture as PNG or JPEG, whatever it was before, and not larger than games show it.
#[tauri::command(async)]
pub fn read_picture(path: PathBuf) -> Result<Response> {
    let name = path.file_name().unwrap_or_default().display().to_string();
    sona_convert::picture(&path).map(Response::new).map_err(|error| Trouble::failed(name, error))
}

/// Makes an avatar of files or a folder, or lists what is in them if there is more than one.
#[tauri::command(async)]
pub fn open_model(app: State<App>, paths: Vec<PathBuf>) -> Result<Opened> {
    let name = paths.first().and_then(|path| path.file_name()).unwrap_or_default().display().to_string();
    let open = || {
        if let Some(finished) = sona_convert::finished(&paths) {
            return finished.map(|opened| ready(&app, opened));
        }
        let offer = Offer::new(&paths)?;
        let bundles = offer.bundles();
        let models = if bundles.is_empty() { offer.models("")? } else { Vec::new() };
        if let [only] = &models[..] {
            return offer.take("", &only.path).map(|opened| ready(&app, opened));
        }
        *app.offer() = Some(offer.into());
        Ok(Opened::Several { bundles, models })
    };
    answer(open(), &name)
}

/// The models in one of the packages.
#[tauri::command(async)]
pub fn models_in(app: State<App>, bundle: String) -> Result<Vec<Model>> {
    offer(&app)?.models(&bundle).map_err(|error| Trouble::failed("", error))
}

#[tauri::command(async)]
pub fn model_picture(app: State<App>, bundle: String, model: String) -> Result<Response> {
    let picture = offer(&app)?.picture(&bundle, &model, PICTURE.0, PICTURE.1);
    picture.map(Response::new).map_err(|error| Trouble::failed("", error))
}

/// Makes an avatar of the model that the player chose.
#[tauri::command(async)]
pub fn take_model(app: State<App>, bundle: String, model: String) -> Result<Opened> {
    let taken = offer(&app)?.take(&bundle, &model).map(|opened| ready(&app, opened));
    close_offer(app);
    answer(taken, "")
}

/// Forgets the files that the player chose from, which can take a lot of memory.
#[tauri::command]
pub fn close_offer(app: State<App>) {
    *app.offer() = None;
}

fn offer(app: &App) -> Result<Arc<Offer>> {
    app.offer().clone().ok_or_else(|| Trouble::failed("", Error::NoModel))
}

fn ready(app: &App, opened: sona_convert::Opened) -> Opened {
    // What is wrong with an avatar, the page says later.
    let is_body = Avatar::load(&opened.package, "", 1).map_or(true, |avatar| sona_convert::is_somebody(&avatar.model));
    *app.opened() = Some(opened.package);
    Opened::Ready { missing: opened.missing, is_body }
}

fn answer(opened: sona_convert::Result<Opened>, name: &str) -> Result<Opened> {
    match opened {
        Err(Error::NoBlender) => Ok(Opened::NoBlender),
        // Some of these name the file already.
        Err(error @ (Error::Damaged(..) | Error::Packed(_) | Error::Locked(_))) => Err(Trouble::failed("", error)),
        opened => opened.map_err(|error| Trouble::failed(name, error)),
    }
}

/// Hands what was opened last to the editor, as a package.
#[tauri::command(async)]
pub fn read_opened(app: State<App>) -> Result<Response> {
    let package = app.opened().take().ok_or_else(|| Trouble::failed("", Error::NoModel))?;
    package.zip().map(Response::new).map_err(|error| Trouble::failed("the model", error))
}

#[tauri::command]
pub fn watch_drops(app: State<App>, drops: Channel<Drag>) {
    *app.drops() = Some(drops);
}

/// Tells the page about files over the window.
pub fn on_event(window: &Window, event: &WindowEvent) {
    let WindowEvent::DragDrop(event) = event else { return };
    let scale = window.scale_factor().unwrap_or(1.0);
    let drag = match event {
        DragDropEvent::Enter { position, .. } | DragDropEvent::Over { position } => {
            Drag::Over { x: position.x / scale, y: position.y / scale }
        }
        DragDropEvent::Drop { paths, position } => {
            Drag::Dropped { x: position.x / scale, y: position.y / scale, paths: paths.clone() }
        }
        _ => Drag::Left,
    };
    if let Some(drops) = window.state::<App>().drops().as_ref() {
        let _ = drops.send(drag);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_page_understands_the_answer() {
        // The names are those of `Opened` in studio/src/opening.svelte.ts.
        let ready = Opened::Ready { missing: Vec::new(), is_body: true };
        assert_eq!(serde_json::to_value(ready).unwrap(), serde_json::json!({ "kind": "ready", "missing": [], "isBody": true }));
        let several = Opened::Several { bundles: Vec::new(), models: Vec::new() };
        assert_eq!(serde_json::to_value(several).unwrap(), serde_json::json!({ "kind": "several", "bundles": [], "models": [] }));
    }
}
