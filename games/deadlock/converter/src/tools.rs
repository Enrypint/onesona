//! The programs a build needs: the player's own game, Source 2 Viewer and the compiler of CSDK 13.

use std::collections::HashMap;
use std::ffi::OsStr;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

use anyhow::{Context, Result, bail, ensure};
use serde::{Deserialize, Serialize};

const APP: u32 = 1422450;
const FILE: &str = "deadlock.json";
const ARCHIVE: &str = "pak01_dir.vpk";
const VIEWER: &str = "Source2Viewer-CLI.exe";
const VIEWER_LINK: &str = "https://github.com/ValveResourceFormat/ValveResourceFormat/releases";
const COMPILER: &str = "game/bin/win64/resourcecompiler.exe";
const COMPILER_LINK: &str = "https://deadlockmodding.pages.dev/modding-tools/csdk-13";

/// The folder that has `file`: this one, or one inside it, because unpacking often adds a folder.
pub fn find(file: &str, folder: &Path) -> Option<PathBuf> {
    let inner = fs::read_dir(folder).into_iter().flatten().flatten().map(|entry| entry.path());
    std::iter::once(folder.to_owned()).chain(inner).find(|folder| folder.join(file).is_file())
}

/// Where the tools are. Remembered after they were named once.
#[derive(Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Tools {
    /// The folder of the game, `Deadlock`. Found through Steam when it is not named.
    pub game: Option<PathBuf>,
    pub viewer: Option<PathBuf>,
    /// The folder with `content` and `game`.
    pub csdk: Option<PathBuf>,
}

impl Tools {
    /// The remembered places. `home` is Sona's folder for application data.
    pub fn load(home: &Path) -> Self {
        fs::read(home.join(FILE)).ok().and_then(|bytes| serde_json::from_slice(&bytes).ok()).unwrap_or_default()
    }

    pub fn save(&self, home: &Path) -> Result<()> {
        fs::create_dir_all(home)?;
        Ok(fs::write(home.join(FILE), serde_json::to_vec_pretty(self)?)?)
    }

    /// Changes the remembered places to the newly named ones and keeps the others.
    pub fn renamed(self, named: Self) -> Self {
        // The next call can come from another folder.
        let place = |named: Option<PathBuf>, known| named.map(|path| std::path::absolute(&path).unwrap_or(path)).or(known);
        Self { game: place(named.game, self.game), viewer: place(named.viewer, self.viewer), csdk: place(named.csdk, self.csdk) }
    }

    /// The folder with `gameinfo.gi` and the game's own archives.
    pub fn citadel(&self) -> Result<PathBuf> {
        let folder = match &self.game {
            Some(folder) => folder.clone(),
            None => {
                let steam = steamlocate::SteamDir::locate().context("Steam was not found; name the game's folder with --game")?;
                let (app, library) = steam.find_app(APP)?.context("Steam has no Deadlock; name the game's folder with --game")?;
                library.resolve_app_dir(&app)
            }
        };
        let citadel = folder.join("game/citadel");
        ensure!(citadel.join(ARCHIVE).is_file(), "{} is not the folder of Deadlock; name it with --game", folder.display());
        Ok(citadel)
    }

    pub fn archive(&self) -> Result<PathBuf> {
        Ok(self.citadel()?.join(ARCHIVE))
    }

    /// The heroes' names in a language of the game, by their names in its files.
    pub fn names(&self, language: &str) -> HashMap<String, String> {
        let file = format!("resource/localization/citadel_gc_hero_names/citadel_gc_hero_names_{language}.txt");
        let text = self.citadel().and_then(|citadel| Ok(fs::read_to_string(citadel.join(file))?)).unwrap_or_default();
        let name = |line: &str| {
            let mut quoted = line.split('"').skip(1).step_by(2);
            let code = quoted.next()?.strip_prefix("hero_")?.strip_suffix(":n")?;
            // `#|f|#` before a name tells its gender.
            Some((code.to_owned(), quoted.next()?.rsplit("|#").next()?.to_owned()))
        };
        text.lines().filter_map(name).collect()
    }

    /// Changes with every update of the game.
    pub fn version(&self) -> Result<u64> {
        let changed = fs::metadata(self.archive()?)?.modified()?;
        Ok(changed.duration_since(std::time::UNIX_EPOCH).map_or(0, |time| time.as_secs()))
    }

    pub fn viewer(&self) -> Result<PathBuf> {
        let named = self.viewer.clone().map(|path| if path.is_dir() { path.join(VIEWER) } else { path });
        let viewer = named.filter(|path| path.is_file());
        viewer.with_context(|| format!("{VIEWER} is needed: download it from {VIEWER_LINK} and name it once with --viewer"))
    }

    pub fn csdk(&self) -> Result<PathBuf> {
        let csdk = self.csdk.clone().filter(|folder| folder.join(COMPILER).is_file());
        csdk.with_context(|| format!("CSDK 13 is needed: download it from {COMPILER_LINK} and name its folder once with --csdk"))
    }

    /// Whether the viewer can pack archives. Old versions only take them apart.
    pub fn can_pack(&self) -> Result<bool> {
        let viewer = self.viewer()?;
        let output = quiet(&viewer).arg("--help").stdin(Stdio::null()).output();
        let output = output.with_context(|| format!("cannot start {}", viewer.display()))?;
        Ok(String::from_utf8_lossy(&output.stdout).contains("--vpk_create"))
    }

    /// Fails early when something is missing.
    pub fn check(&self) -> Result<()> {
        self.citadel()?;
        ensure!(self.can_pack()?, "this Source 2 Viewer is too old: download a newer one from {VIEWER_LINK}");
        self.csdk().map(|_| ())
    }

    fn view(&self, arguments: &[&str]) -> Result<()> {
        let viewer = self.viewer()?;
        let output = quiet(&viewer).args(arguments).stdin(Stdio::null()).output();
        let output = output.with_context(|| format!("cannot start {}", viewer.display()))?;
        if !output.status.success() {
            let text = [output.stdout, output.stderr].concat();
            let text = String::from_utf8_lossy(&text);
            // The rest is about the insides of the viewer.
            let reason = text.lines().find(|line| line.contains("Exception")).unwrap_or(&text);
            bail!("Source 2 Viewer failed: {}", reason.trim());
        }
        Ok(())
    }

    /// Takes files of the game apart. `paths` can list several, with commas.
    pub fn extract(&self, paths: &str, folder: &Path) -> Result<()> {
        let (citadel, archive) = (self.citadel()?, self.archive()?);
        let game = ["-i", &archive.to_string_lossy(), "--game", &citadel.to_string_lossy()].map(str::to_owned);
        let options = ["-f", paths, "-o", &folder.to_string_lossy(), "-d", "-q"].map(str::to_owned);
        let arguments: Vec<&str> = game.iter().chain(&options).map(String::as_str).collect();
        self.view(&arguments)
    }

    /// Packs a folder into an archive and checks it.
    pub fn pack(&self, folder: &Path, file: &Path) -> Result<()> {
        fs::create_dir_all(file.parent().unwrap_or(Path::new("")))?;
        self.view(&["-q", "-i", &folder.to_string_lossy(), "--vpk_create", &file.to_string_lossy()])?;
        self.view(&["-i", &file.to_string_lossy(), "--vpk_verify"])
    }

    /// A folder of our own for the sources of a hero, and the one the compiler writes to. Both start out empty.
    pub fn workshop(&self, name: &str) -> Result<[PathBuf; 2]> {
        let csdk = self.csdk()?;
        let folders = ["content", "game"].map(|side| csdk.join(side).join("citadel_addons").join(name));
        for folder in &folders {
            if folder.exists() {
                fs::remove_dir_all(folder).with_context(|| format!("cannot empty {}", folder.display()))?;
            }
            fs::create_dir_all(folder).with_context(|| format!("cannot write to {}", folder.display()))?;
        }
        Ok(folders)
    }

    /// Compiles a model and everything it uses.
    pub fn compile(&self, source: &Path, log: &Path) -> Result<()> {
        let csdk = self.csdk()?;
        let compiler = csdk.join(COMPILER);
        let output = quiet(&compiler)
            .args(["-nop4", "-danger_mode_ignore_schema_mismatches", "-game"])
            .arg(csdk.join("game/citadel"))
            .args(["-f", "-i"])
            .arg(source)
            .current_dir(compiler.parent().unwrap_or(&csdk))
            .stdin(Stdio::null())
            .output()
            .with_context(|| format!("cannot start {}", compiler.display()))?;
        fs::write(log, &output.stdout)?;
        let text = String::from_utf8_lossy(&output.stdout);
        if !output.status.success() || !text.contains(" 0 failed") {
            let complaint = text.lines().find(|line| line.to_lowercase().contains("error")).unwrap_or("it gave no reason");
            bail!("the compiler of CSDK 13 failed: {}\nIts whole report is in {}", complaint.trim(), log.display());
        }
        Ok(())
    }
}

/// A program that runs unseen. Under a program with a window, Windows would open a console for each of them.
fn quiet(program: impl AsRef<OsStr>) -> Command {
    #[cfg_attr(not(windows), allow(unused_mut))]
    let mut command = Command::new(program);
    #[cfg(windows)]
    {
        const CREATE_NO_WINDOW: u32 = 0x0800_0000;
        std::os::windows::process::CommandExt::creation_flags(&mut command, CREATE_NO_WINDOW);
    }
    command
}

/// Whether the game runs, which keeps its files open.
pub fn is_game_running() -> bool {
    let tasks = quiet("tasklist").args(["/fi", "imagename eq deadlock.exe", "/fo", "csv", "/nh"]).output();
    tasks.is_ok_and(|output| String::from_utf8_lossy(&output.stdout).to_lowercase().contains("deadlock.exe"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn finds_a_tool_one_folder_deeper() {
        let home = std::env::temp_dir().join(format!("sona-deadlock-tools-{}", std::process::id()));
        let csdk = home.join("csdk13/Reduced_CSDK_13");
        let compiler = csdk.join(COMPILER);
        fs::create_dir_all(compiler.parent().unwrap()).unwrap();
        fs::write(&compiler, "").unwrap();

        assert_eq!(find(COMPILER, &csdk), Some(csdk.clone()));
        assert_eq!(find(COMPILER, &home.join("csdk13")), Some(csdk));
        assert_eq!(find(COMPILER, &home), None);
        assert_eq!(find(VIEWER, &home.join("csdk13")), None);
        fs::remove_dir_all(home).unwrap();
    }
}
