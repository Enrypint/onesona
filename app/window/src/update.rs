//! New versions of this program. One comes from GitHub if the player allows that, or somebody puts it where this one is. Then this
//! one starts it and leaves.

use std::fs;
use std::io::Read;
use std::path::PathBuf;
use std::process::{Command, Stdio};
use std::sync::mpsc::channel;
use std::thread;
use std::time::Duration;

use onesona_installer::game::Download;
use onesona_installer::{Result, Trouble, download, hash_of, is_newer};
use serde_json::Value;
use tauri::{AppHandle, PhysicalPosition, PhysicalSize, State, WebviewWindow};

use crate::App;

const NEWEST: &str = "https://api.github.com/repos/Enrypint/onesona/releases/latest";
const FILES: &str = "https://github.com/Enrypint/onesona/releases/download/";
const FILE: &str = if cfg!(windows) { "Onesona.exe" } else { "Onesona.AppImage" };
/// Comes before the place of the window when the last version starts this one.
const AFTER: &str = "--after";
/// How long the last version may take to close.
const FAREWELL: Duration = Duration::from_secs(10);

/// The file that this program was started from.
#[derive(Clone)]
pub struct Program {
    pub path: PathBuf,
    /// Whether it is a file that releases have. On Linux, a program that somebody built does not become an AppImage.
    is_released: bool,
}

impl Program {
    pub fn start() -> std::io::Result<Self> {
        // The program itself lies inside of the AppImage.
        let image = std::env::var_os("APPIMAGE").map(PathBuf::from);
        let is_released = cfg!(windows) || image.is_some();
        let program = Self { path: image.map_or_else(std::env::current_exe, Ok)?, is_released };
        let _ = fs::remove_file(program.beside("old"));
        Ok(program)
    }

    /// The SHA-256 of what is there now.
    pub fn content(&self) -> Option<String> {
        hash_of(&self.path).ok().flatten()
    }

    fn beside(&self, end: &str) -> PathBuf {
        let mut path = self.path.clone().into_os_string();
        path.push(".");
        path.push(end);
        path.into()
    }

    /// Windows lets a running program be renamed, but not replaced.
    fn replace(&self, new: PathBuf) -> std::io::Result<()> {
        let old = self.beside("old");
        // Linux only starts files that are marked as programs.
        fs::set_permissions(&new, fs::metadata(&self.path)?.permissions())?;
        fs::rename(&self.path, &old)?;
        fs::rename(new, &self.path).inspect_err(|_| _ = fs::rename(&old, &self.path))
    }
}

/// Puts the newest version in the place of this one, which `watch` then notices. Answers with its number when that did not work,
/// so that the player can do it. Nobody is asked when the player does not allow it.
#[tauri::command(async)]
pub fn renew(app: State<App>) -> Option<String> {
    if app.choices().asks_for_updates != Some(true) {
        return None;
    }
    let release: Value = serde_json::from_slice(&download::ask(NEWEST)?).ok()?;
    let (version, file) = newer(&release)?;
    let done = file.filter(|_| app.program.is_released).is_some_and(|file| {
        let new = app.program.beside("new");
        download::save(&file, &new, &mut |_| true).is_ok() && app.program.replace(new).is_ok()
    });
    (!done).then_some(version)
}

/// The number of a release that is newer than this program, and its file for this system.
fn newer(release: &Value) -> Option<(String, Option<Download>)> {
    let version = release["tag_name"].as_str()?.trim_start_matches('v').to_owned();
    let file =
        release["assets"].as_array().and_then(|assets| assets.iter().find(|asset| asset["name"] == FILE)).and_then(|asset| {
            let url = asset["browser_download_url"].as_str().filter(|url| url.starts_with(FILES))?.to_owned();
            let sha256 = asset["digest"].as_str()?.strip_prefix("sha256:")?.to_owned();
            Some(Download { name: None, url, size: asset["size"].as_u64()?, sha256, to: String::new(), unpack: None })
        });
    is_newer(&version, env!("CARGO_PKG_VERSION")).then_some((version, file))
}

/// Starts the version that lies in the place of this one, with its window in the same spot.
#[tauri::command]
pub fn restart(handle: AppHandle, app: State<App>, window: WebviewWindow) -> Result<()> {
    let failed = |error: &dyn ToString| Trouble::failed(app.program.path.display(), error.to_string());
    let (at, size) = window.outer_position().and_then(|at| Ok((at, window.inner_size()?))).map_err(|error| failed(&error))?;
    let is = |state: tauri::Result<bool>| u32::from(state.unwrap_or(false));
    let place =
        format!("{},{},{},{},{},{}", at.x, at.y, size.width, size.height, is(window.is_maximized()), is(window.is_minimized()));
    let mut next = Command::new(&app.program.path);
    let next = sona_convert::outside(next.args([AFTER, &place]).stdin(Stdio::piped())).spawn().map_err(|error| failed(&error))?;
    // The next one reads from here until this process ends.
    std::mem::forget(next);
    handle.exit(0);
    Ok(())
}

/// Whether the last version started this one.
pub fn is_after() -> bool {
    std::env::args().any(|argument| argument == AFTER)
}

/// Where the last version had its window, if that has just started this one. Waits until it has closed.
pub fn place() -> Option<String> {
    let mut arguments = std::env::args().skip_while(|argument| argument != AFTER).skip(1);
    let place = arguments.next()?;
    let (closed, wait) = channel();
    thread::spawn(move || {
        let _ = std::io::stdin().read_to_end(&mut Vec::new());
        let _ = closed.send(());
    });
    let _ = wait.recv_timeout(FAREWELL);
    Some(place)
}

/// Puts the window where the last version had it.
pub fn move_to(window: &WebviewWindow, place: &str) -> tauri::Result<()> {
    let numbers: Vec<i32> = place.split(',').filter_map(|number| number.parse().ok()).collect();
    let [x, y, width, height, is_maximized, is_minimized] = numbers[..] else { return Ok(()) };
    if is_minimized == 1 {
        // Windows keeps the place of a minimized window to itself.
        return window.minimize();
    }
    window.set_size(PhysicalSize::new(width.unsigned_abs(), height.unsigned_abs()))?;
    window.set_position(PhysicalPosition::new(x, y))?;
    if is_maximized == 1 { window.maximize() } else { Ok(()) }
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;

    fn release(tag: &str, url: &str, digest: Value) -> Value {
        json!({ "tag_name": tag, "assets": [
            { "name": "onesona-peak-9.0.0.zip", "size": 1, "browser_download_url": url, "digest": digest },
            { "name": FILE, "size": 5, "browser_download_url": url, "digest": digest },
        ] })
    }

    #[test]
    fn takes_only_a_newer_file_of_ours_with_a_known_content() {
        let url = format!("{FILES}v9.0.0/{FILE}");
        let (version, file) = newer(&release("v9.0.0", &url, json!("sha256:abc"))).unwrap();
        assert_eq!((version.as_str(), file.map(|file| (file.sha256, file.size))), ("9.0.0", Some(("abc".to_owned(), 5))));
        assert!(newer(&release(concat!("v", env!("CARGO_PKG_VERSION")), &url, json!("sha256:abc"))).is_none());
        for (url, digest) in [(url.as_str(), Value::Null), ("https://example.com/Onesona.exe", json!("sha256:abc"))] {
            assert!(newer(&release("v9.0.0", url, digest)).unwrap().1.is_none());
        }
    }

    #[test]
    fn makes_room_for_a_new_version() {
        let folder = tempfile::tempdir().unwrap();
        let program = Program { path: folder.path().join(FILE), is_released: true };
        fs::write(&program.path, "old").unwrap();
        #[cfg(unix)]
        fs::set_permissions(&program.path, std::os::unix::fs::PermissionsExt::from_mode(0o755)).unwrap();
        let old = program.content();
        fs::write(program.beside("new"), "new").unwrap();
        program.replace(program.beside("new")).unwrap();
        assert_eq!(fs::read(&program.path).unwrap(), b"new");
        assert_ne!(program.content(), old);
        #[cfg(unix)]
        assert_eq!(std::os::unix::fs::PermissionsExt::mode(&fs::metadata(&program.path).unwrap().permissions()) & 0o777, 0o755);
        // Without a new version, this one stays.
        assert!(program.replace(program.beside("new")).is_err());
        assert_eq!(fs::read(&program.path).unwrap(), b"new");
    }
}
