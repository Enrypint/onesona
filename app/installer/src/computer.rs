//! What is on this computer: the folders that stores and installers filled, and the programs that run.

use std::collections::{BTreeSet, HashSet};
use std::path::{Path, PathBuf};
use std::sync::{Arc, OnceLock};

use serde::Serialize;
use steamlocate::SteamDir;

use crate::game::Game;

#[derive(Clone)]
pub struct Computer {
    /// The player's own folder, such as `C:\Users\Robin`.
    pub home: PathBuf,
    pub appdata: PathBuf,
    /// Sona's folder, with avatars, settings and records.
    pub sona: PathBuf,
    pub steam: Option<PathBuf>,
    pub places: Vec<Place>,
    /// Names of running programs in lower case.
    pub running: Vec<String>,
    /// What is in the folders one level below those of installed programs. They are many, so they are listed once
    /// and only if needed.
    pub inner: Arc<OnceLock<Vec<Inner>>>,
}

/// The names in a folder, in lower case, and the folder.
pub type Inner = (HashSet<String>, PathBuf);

/// A folder in which some program was installed.
#[derive(Clone)]
pub struct Place {
    pub store: Store,
    /// The number of a game on Steam.
    pub app: Option<u32>,
    pub folder: PathBuf,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum Store {
    Steam,
    Gog,
    Epic,
    /// The list of programs that Windows can uninstall.
    Windows,
    /// The game's usual folder in the player's files.
    Usual,
    /// The player named the folder.
    Named,
}

impl Computer {
    /// Looks around on this computer. `home`, `appdata` and `sona` are the folders that the system names.
    pub fn look(home: PathBuf, appdata: PathBuf, sona: PathBuf) -> Self {
        let steam = SteamDir::locate().ok();
        let mut places = steam.as_ref().map(steam_games).unwrap_or_default();
        places.extend(system::places());
        let steam = steam.map(|steam| steam.path().to_owned());
        Self { home, appdata, sona, steam, places, running: system::running(), inner: Arc::default() }
    }

    /// The folder of a game and how it was found. A folder that the player named comes first.
    pub fn find(&self, game: &Game, named: Option<&Path>) -> Option<(PathBuf, Store)> {
        let named = named.and_then(|folder| Some((within(game, folder)?, Store::Named)));
        let on_steam =
            || self.places.iter().find(|place| place.app.is_some() && place.app == game.steam && is(game, &place.folder));
        let anywhere = || self.places.iter().find(|place| is(game, &place.folder));
        let usual = || game.places.iter().map(|place| self.expand(place)).find(|folder| is(game, folder));
        // Collections of older games keep each in a folder of its own.
        let deeper = || {
            let installed = self.places.iter().filter(|place| place.store == Store::Windows);
            let inner = self.inner.get_or_init(|| {
                // Windows lists many programs twice.
                let folders: BTreeSet<PathBuf> = installed.flat_map(|place| inner(&place.folder)).collect();
                folders.into_iter().map(|folder| (names(&folder), folder)).collect()
            });
            let first = game.has.first()?.split('/').next()?.to_lowercase();
            let (_, folder) = inner.iter().find(|(names, folder)| names.contains(&first) && is(game, folder))?;
            Some((folder.clone(), Store::Windows))
        };
        named
            .or_else(|| on_steam().or_else(anywhere).map(|place| (place.folder.clone(), place.store)))
            .or_else(|| usual().map(|folder| (folder, Store::Usual)))
            .or_else(deeper)
    }

    /// Fills in `{home}` and `{appdata}`.
    pub fn expand(&self, path: &str) -> PathBuf {
        let places = [("{home}/", &self.home), ("{appdata}/", &self.appdata)];
        let known = places.iter().find_map(|(name, folder)| Some(folder.join(path.strip_prefix(name)?)));
        known.unwrap_or_else(|| path.into())
    }

    pub fn runs(&self, game: &Game) -> bool {
        game.runs.iter().any(|name| self.running.contains(&name.to_lowercase()))
    }
}

fn is(game: &Game, folder: &Path) -> bool {
    game.has.iter().all(|file| folder.join(file).exists())
}

/// The game in a folder, or one folder further down.
pub fn within(game: &Game, folder: &Path) -> Option<PathBuf> {
    std::iter::once(folder.to_owned()).chain(inner(folder)).find(|folder| is(game, folder))
}

fn inner(folder: &Path) -> impl Iterator<Item = PathBuf> {
    let entries = std::fs::read_dir(folder).into_iter().flatten().flatten();
    entries.filter(|entry| entry.file_type().is_ok_and(|kind| !kind.is_file())).map(|entry| entry.path())
}

/// The names in a folder, in lower case.
fn names(folder: &Path) -> HashSet<String> {
    let entries = std::fs::read_dir(folder).into_iter().flatten().flatten();
    entries.map(|entry| entry.file_name().to_string_lossy().to_lowercase()).collect()
}

fn steam_games(steam: &SteamDir) -> Vec<Place> {
    let libraries = steam.libraries().into_iter().flatten().flatten();
    let games = libraries.flat_map(|library| {
        let place = |app: steamlocate::App| (app.app_id, library.resolve_app_dir(&app));
        library.apps().flatten().map(place).collect::<Vec<_>>()
    });
    games.map(|(app, folder)| Place { store: Store::Steam, app: Some(app), folder }).collect()
}

#[cfg(windows)]
mod system {
    use std::mem::size_of;
    use std::path::PathBuf;

    use windows_sys::Win32::Foundation::{CloseHandle, INVALID_HANDLE_VALUE};
    use windows_sys::Win32::System::Diagnostics::ToolHelp::{
        CreateToolhelp32Snapshot, PROCESSENTRY32W, Process32FirstW, Process32NextW, TH32CS_SNAPPROCESS,
    };
    use winreg::{HKCU, HKLM, RegKey, enums::*};

    use super::{Place, Store};

    const GOG: &str = r"Software\GOG.com\Games";
    const PROGRAMS: &str = r"Software\Microsoft\Windows\CurrentVersion\Uninstall";
    const EPIC: &str = r"Epic\EpicGamesLauncher\Data\Manifests";

    pub fn places() -> Vec<Place> {
        let views = [(HKLM, KEY_WOW64_32KEY), (HKLM, KEY_WOW64_64KEY), (HKCU, 0)];
        let list = |path: &str, value: &'static str| -> Vec<String> {
            let keys = views.iter().filter_map(|(root, view)| root.open_subkey_with_flags(path, KEY_READ | view).ok());
            keys.flat_map(|key| values(&key, value)).collect()
        };
        let folders = |store: Store, paths: Vec<String>| {
            let folders = paths.into_iter().map(|path| path.trim_matches('"').to_owned()).filter(|path| !path.is_empty());
            folders.map(move |path| Place { store, app: None, folder: path.into() })
        };
        let known = folders(Store::Gog, list(GOG, "path")).chain(folders(Store::Epic, epic()));
        known.chain(folders(Store::Windows, list(PROGRAMS, "InstallLocation"))).collect()
    }

    /// One value of every key below `key`.
    fn values(key: &RegKey, value: &str) -> Vec<String> {
        key.enum_keys().flatten().filter_map(|name| key.open_subkey(name).ok()?.get_value(value).ok()).collect()
    }

    fn epic() -> Vec<String> {
        let folder = std::env::var_os("ProgramData").map(PathBuf::from).unwrap_or_default().join(EPIC);
        let files = std::fs::read_dir(folder).into_iter().flatten().flatten().filter_map(|file| std::fs::read(file.path()).ok());
        let games = files.filter_map(|bytes| serde_json::from_slice::<serde_json::Value>(&bytes).ok());
        games.filter_map(|game| Some(game["InstallLocation"].as_str()?.to_owned())).collect()
    }

    pub fn running() -> Vec<String> {
        let mut names = Vec::new();
        // SAFETY: the snapshot is closed after use, and `entry` tells its size as the function asks.
        unsafe {
            let snapshot = CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0);
            if snapshot == INVALID_HANDLE_VALUE {
                return names;
            }
            let mut entry = PROCESSENTRY32W { dwSize: size_of::<PROCESSENTRY32W>() as u32, ..Default::default() };
            let mut more = Process32FirstW(snapshot, &mut entry);
            while more != 0 {
                let end = entry.szExeFile.iter().position(|unit| *unit == 0).unwrap_or(entry.szExeFile.len());
                names.push(String::from_utf16_lossy(&entry.szExeFile[..end]).to_lowercase());
                more = Process32NextW(snapshot, &mut entry);
            }
            CloseHandle(snapshot);
        }
        names
    }
}

#[cfg(not(windows))]
mod system {
    use super::Place;

    pub fn places() -> Vec<Place> {
        Vec::new()
    }

    /// Games in Proton show up with the name of their Windows program.
    pub fn running() -> Vec<String> {
        let programs = std::fs::read_dir("/proc").into_iter().flatten().flatten();
        let lines = programs.filter_map(|program| std::fs::read(program.path().join("cmdline")).ok());
        let name = |line: Vec<u8>| {
            let program = String::from_utf8_lossy(line.split(|byte| *byte == 0).next()?).into_owned();
            Some(program.rsplit(['/', '\\']).next()?.to_lowercase())
        };
        lines.filter_map(name).collect()
    }
}
