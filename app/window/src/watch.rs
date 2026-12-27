//! Tells the page what changes while the window is open: the avatars, what the player chose in a game, and this program.

use std::path::Path;
use std::thread;
use std::time::{Duration, SystemTime};

use serde::Serialize;
use tauri::State;
use tauri::ipc::Channel;

use crate::App;

const PAUSE: Duration = Duration::from_secs(1);

#[derive(Clone, Copy, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum Change {
    Avatars,
    Settings,
    /// A new version lies where this one was started from.
    Program,
}

/// Newest change and total size of a file or folder.
type Stamp = Option<(SystemTime, u64)>;

#[tauri::command]
pub fn watch(app: State<App>, changes: Channel<Change>) {
    let (avatars, settings, program) = (app.sona.join("avatars"), app.sona.join("settings.json"), app.program.clone());
    thread::spawn(move || {
        let own = program.content();
        let look = || [stamp(&avatars), stamp(&settings), stamp(&program.path)];
        let mut told = look();
        let mut before = told;
        loop {
            thread::sleep(PAUSE);
            let now = look();
            for (i, change) in [Change::Avatars, Change::Settings, Change::Program].into_iter().enumerate() {
                // What still changes is still being written.
                if now[i] == told[i] || now[i] != before[i] {
                    continue;
                }
                told[i] = now[i];
                let is_news = !matches!(change, Change::Program) || program.content().is_some_and(|new| Some(new) != own);
                if is_news && changes.send(change).is_err() {
                    return;
                }
            }
            before = now;
        }
    });
}

pub fn stamp(path: &Path) -> Stamp {
    let about = path.metadata().ok()?;
    let own = (about.modified().ok()?, if about.is_file() { about.len() } else { 0 });
    let inner = path.read_dir().into_iter().flatten().flatten().filter_map(|entry| stamp(&entry.path()));
    Some(inner.fold(own, |(time, size), (newer, more)| (time.max(newer), size + more)))
}
