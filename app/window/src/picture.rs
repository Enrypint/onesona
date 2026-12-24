//! Finds a picture of a game in the player's own files: what Steam keeps for its library, or the icon of the program.

use std::fs;
use std::path::{Path, PathBuf};

use onesona_installer::Computer;
use onesona_installer::game::Game;
use pelite::{FileMap, PeFile};

/// Best ones first.
const NAMES: [&str; 4] = ["library_600x900.jpg", "library_capsule.jpg", "library_header.jpg", "header.jpg"];

pub fn find(computer: &Computer, game: &Game, folder: Option<&Path>) -> Option<Vec<u8>> {
    let from_steam = || {
        let kept = computer.steam.as_ref()?.join("appcache/librarycache").join(game.steam?.to_string());
        // Newer versions of Steam put each picture into a folder of its own.
        let inner = fs::read_dir(&kept).ok()?.flatten().map(|entry| entry.path()).filter(|path| path.is_dir());
        let folders: Vec<PathBuf> = [kept.clone()].into_iter().chain(inner).collect();
        NAMES.iter().find_map(|name| folders.iter().find_map(|folder| fs::read(folder.join(name)).ok()))
    };
    let programs = || game.has.iter().chain(&game.runs).filter(|name| name.ends_with(".exe"));
    from_steam().or_else(|| programs().find_map(|program| icon(&folder?.join(program))))
}

/// The icon of a Windows program as an `.ico` file.
fn icon(program: &Path) -> Option<Vec<u8>> {
    let map = FileMap::open(program).ok()?;
    let resources = PeFile::from_bytes(&map).ok()?.resources().ok()?;
    let (_, group) = resources.icons().filter_map(Result::ok).next()?;
    let mut bytes = Vec::new();
    group.write(&mut bytes).ok()?;
    Some(bytes)
}
