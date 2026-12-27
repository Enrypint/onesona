//! The commands of the page Games.

use std::sync::atomic::Ordering::Relaxed;

use onesona_installer::{Consent, Result, Status, Step, Takeout, Trouble};
use tauri::ipc::{Channel, Response};
use tauri::{AppHandle, State};
use tauri_plugin_dialog::DialogExt;
use tauri_plugin_opener::OpenerExt;

use crate::{App, builds, library, picture};

#[tauri::command(async)]
pub fn games(app: State<App>) -> Result<Vec<Status>> {
    app.fresh_installer().status()
}

/// The game's picture from the player's own files.
#[tauri::command(async)]
pub fn picture(app: State<App>, id: String) -> Result<Response> {
    let installer = app.installer();
    let game = installer.pack.game(&id)?;
    let folder = installer.status_of(game)?.folder;
    Ok(Response::new(picture::find(&installer.computer, game, folder.as_deref()).unwrap_or_default()))
}

#[tauri::command(async)]
pub fn install(app: State<App>, id: String, consent: Consent, steps: Channel<Step>) -> Result<()> {
    app.cancelled.store(false, Relaxed);
    let _turn = builds::turn(&app, &id);
    app.fresh_installer().install(&id, consent, &mut |step| steps.send(step).is_ok() && !app.cancelled.load(Relaxed))?;
    library::dress_newcomer(&app)
}

#[tauri::command]
pub fn cancel(app: State<App>) {
    app.cancelled.store(true, Relaxed);
}

#[tauri::command(async)]
pub fn remove(app: State<App>, id: String, with_settings: bool) -> Result<Takeout> {
    let _turn = builds::turn(&app, &id);
    if app.is_running(&id) {
        return Err(Trouble::Running);
    }
    builds::gather(&app, &id)?;
    let left = app.installer().remove(&id, with_settings)?;
    builds::drop_programs(&app, &id);
    Ok(left)
}

/// Lets the player choose the folder of a game. Answers false when they closed the question.
#[tauri::command(async)]
pub fn name_folder(handle: AppHandle, app: State<App>, id: String) -> Result<bool> {
    let Some(folder) = handle.dialog().file().blocking_pick_folder() else { return Ok(false) };
    let folder = folder.into_path().map_err(|error| Trouble::failed("the folder", error))?;
    let mut installer = app.kept_installer();
    installer.name(&id, &folder)?;
    let mut choices = app.choices();
    choices.folders = installer.named.clone();
    choices.save(&app.sona)?;
    Ok(true)
}

#[tauri::command(async)]
pub fn allow_writing(app: State<App>, id: String, allow: bool) -> Result<()> {
    let installer = app.installer();
    if allow { installer.allow_writing(&id) } else { installer.forbid_writing(&id) }
}

/// Opens the folder of a game, the avatars, or the page of a loader. The page here only names what it means.
#[tauri::command(async)]
pub fn open(handle: AppHandle, app: State<App>, what: String) -> Result<()> {
    let opener = handle.opener();
    let opened = match what.as_str() {
        "avatars" => {
            let folder = app.sona.join("avatars");
            let _ = std::fs::create_dir_all(&folder);
            opener.open_path(folder.to_string_lossy(), None::<&str>)
        }
        "releases" => opener.open_url("https://github.com/Enrypint/onesona/releases", None::<&str>),
        // Lets Steam look for damaged files of a game and get them again.
        check if check.starts_with("check ") => {
            let installer = app.installer();
            let steam = installer.pack.game(&check["check ".len()..])?.steam.ok_or(Trouble::Missing)?;
            opener.open_url(format!("steam://validate/{steam}"), None::<&str>)
        }
        "blender" => opener.open_url("https://www.blender.org/download/", None::<&str>),
        _ => {
            let installer = app.installer();
            match installer.loaders.values().find(|loader| format!("{} {}", loader.name, loader.version) == what) {
                Some(loader) => opener.open_url(&loader.page, None::<&str>),
                None => {
                    let folder = installer.status_of(installer.pack.game(&what)?)?.folder.ok_or(Trouble::Missing)?;
                    opener.open_path(folder.to_string_lossy(), None::<&str>)
                }
            }
        }
    };
    opened.map_err(|error| Trouble::failed(what, error))
}
