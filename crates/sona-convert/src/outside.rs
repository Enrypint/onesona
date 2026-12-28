//! Starts programs of the system from inside of an AppImage.

use std::path::PathBuf;
use std::process::Command;

/// An AppImage tells the program in it to take the libraries and settings that it brings along. Other programs do not get along with
/// them, so they do not hear of them.
pub fn outside(command: &mut Command) -> &mut Command {
    let Some(image) = std::env::var_os("APPDIR").filter(|image| !image.is_empty()) else { return command };
    for (name, value) in std::env::vars_os() {
        let (own, others): (Vec<PathBuf>, Vec<_>) = std::env::split_paths(&value).partition(|place| place.starts_with(&image));
        if own.is_empty() {
            continue;
        }
        let others = others.iter().filter(|place| !place.as_os_str().is_empty());
        match std::env::join_paths(others) {
            Ok(others) if !others.is_empty() => command.env(name, others),
            _ => command.env_remove(name),
        };
    }
    // It also chooses a look of its own.
    command.env_remove("GTK_THEME")
}
