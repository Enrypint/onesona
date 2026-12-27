//! What Sona has to know about each game: where its files and its compiler are, and whom an avatar can replace.

use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};

use anyhow::{Context, Result, ensure};
use serde::{Deserialize, Serialize};
use steamlocate::SteamDir;

use crate::compiler::quiet;
use crate::vpk::Files;

pub struct Game {
    /// What this game is called in an avatar's `games` folder.
    pub id: &'static str,
    pub name: &'static str,
    /// The number of the game in Steam.
    pub app: u32,
    /// The programs that keep the game's files open while they run.
    pub runs: &'static [&'static str],
    /// The folder with `gameinfo.txt`, below that of the game.
    pub content: &'static str,
    /// Archives that the game knows without being told, such as those of its updates. `gameinfo.txt` names all others.
    pub updates: &'static [&'static str],
    /// Where a compiler for the game's version of models can be: a number in Steam and a path below that program's folder.
    pub compilers: &'static [(u32, &'static str)],
    /// How to get one that is missing.
    pub compiler_help: &'static str,
    /// The number in Steam of the free program that brings one, if it is not a part of the game.
    pub compiler_app: Option<u32>,
    pub max_bones: usize,
    /// The folder for finished archives.
    pub shelf: &'static str,
    /// How the game wants archives to be called there.
    pub names: Names,
    /// Everybody an avatar can replace, as JSON.
    pub characters: &'static str,
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Names {
    /// Any name will do.
    Free,
    /// `pak01_dir.vpk`, `pak02_dir.vpk` and so on.
    Numbered,
}

/// Somebody whom an avatar can replace.
#[derive(Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Character {
    #[serde(skip)]
    pub id: String,
    pub name: String,
    /// Models below `models`, without the extension. The first has to exist, the others are for some versions of the game.
    #[serde(default)]
    pub bodies: Vec<String>,
    /// Models of the arms that the player sees in first person.
    #[serde(default)]
    pub arms: Vec<String>,
    /// Models of weapons that have the hands of the player in them. The weapon stays, the hands change. A star at the end
    /// stands for all that begin like this.
    #[serde(default)]
    pub weapons: Vec<String>,
    /// The hands of those weapons once more, but with all bones, if some weapons lack them.
    pub gloves: Option<String>,
    /// Somebody of the same build, for a player whose body the game never shows.
    pub stands_on: Option<String>,
    /// Bones that their names do not tell, by human bone.
    #[serde(default)]
    pub bones: BTreeMap<String, String>,
}

/// Where the tools are. Remembered after they were named once.
#[derive(Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Tools {
    /// The folder of the game. Found through Steam when it is not named.
    pub game: Option<PathBuf>,
    /// `studiomdl.exe`. Found through Steam when it is not named.
    pub compiler: Option<PathBuf>,
}

impl Game {
    pub fn characters(&self) -> Result<Vec<Character>> {
        let all: BTreeMap<String, Character> = serde_json::from_str(self.characters)
            .with_context(|| format!("the list of characters of {} is damaged", self.name))?;
        Ok(all.into_iter().map(|(id, character)| Character { id, ..character }).collect())
    }

    pub fn character(&self, id: &str) -> Result<Character> {
        let all = self.characters()?;
        let known: Vec<String> = all.iter().map(|character| character.id.clone()).collect();
        let found = all.into_iter().find(|character| character.id == id.to_lowercase());
        found.with_context(|| format!("nobody in {} is called `{id}`; there are: {}", self.name, known.join(", ")))
    }

    /// Whether the game runs, which keeps its files open.
    pub fn is_running(&self) -> bool {
        let tasks = quiet("tasklist").args(["/fo", "csv", "/nh"]).output();
        let tasks = tasks.map(|output| String::from_utf8_lossy(&output.stdout).to_lowercase()).unwrap_or_default();
        self.runs.iter().any(|program| tasks.contains(&format!("\"{program}\"")))
    }
}

impl Tools {
    /// The remembered places. `home` is Sona's folder for application data.
    pub fn load(home: &Path, game: &Game) -> Self {
        let file = home.join(game.id).with_extension("json");
        fs::read(file).ok().and_then(|bytes| serde_json::from_slice(&bytes).ok()).unwrap_or_default()
    }

    pub fn save(&self, home: &Path, game: &Game) -> Result<()> {
        fs::create_dir_all(home)?;
        Ok(fs::write(home.join(game.id).with_extension("json"), serde_json::to_vec_pretty(self)?)?)
    }

    /// Changes the remembered places to the newly named ones and keeps the others.
    pub fn renamed(self, named: Self) -> Self {
        // The next call can come from another folder.
        let place = |named: Option<PathBuf>, known| named.map(|path| std::path::absolute(&path).unwrap_or(path)).or(known);
        Self { game: place(named.game, self.game), compiler: place(named.compiler, self.compiler) }
    }

    /// The folder of the game.
    pub fn game(&self, game: &Game) -> Result<PathBuf> {
        let folder = match &self.game {
            Some(folder) => folder.clone(),
            None => {
                program(game.app).with_context(|| format!("Steam has no {}; name the game's folder with --game", game.name))?
            }
        };
        let is_game = folder.join(game.content).join("gameinfo.txt").is_file();
        ensure!(is_game, "{} is not the folder of {}; name it with --game", folder.display(), game.name);
        Ok(folder)
    }

    /// The archives of the game, the most important first. Loose files and add-ons are left out, because they are mods.
    pub fn files(&self, game: &Game) -> Result<Files> {
        let folder = self.game(game)?;
        let info = fs::read(folder.join(game.content).join("gameinfo.txt"))?;
        let updates = game.updates.iter().map(|place| (*place).to_owned());
        let places = updates.chain(search_paths(&String::from_utf8_lossy(&info), game.content));
        Files::open(places.flat_map(|place| archives(&folder.join(place))))
    }

    pub fn compiler(&self, game: &Game) -> Result<PathBuf> {
        let own = self.game(game).ok();
        let known = game.compilers.iter().filter_map(|&(app, path)| {
            let folder = if app == game.app { own.clone() } else { program(app) };
            Some(folder?.join(path))
        });
        let found = self.compiler.clone().into_iter().chain(known).find(|path| path.is_file());
        found.with_context(|| format!("{} needs Valve's model compiler, studiomdl.exe. {}", game.name, game.compiler_help))
    }

    /// Fails early when something is missing.
    pub fn check(&self, game: &Game) -> Result<()> {
        self.game(game)?;
        self.compiler(game).map(|_| ())
    }
}

/// The places that `gameinfo.txt` lists, below the folder of the game.
fn search_paths(info: &str, content: &str) -> Vec<String> {
    let lines = info.lines().map(|line| line.split("//").next().unwrap_or_default());
    // Words in quotes can have spaces. Every other piece between quotes is one of them.
    let words = |line: &str| -> Vec<String> {
        let pieces = line.split('"').enumerate();
        pieces
            .flat_map(|(i, piece)| if i % 2 == 1 { vec![piece] } else { piece.split_whitespace().collect() })
            .map(str::to_owned)
            .collect()
    };
    let listed = lines.skip_while(|line| !line.to_lowercase().contains("searchpaths")).skip(1);
    let paths = listed.map(words).take_while(|words| words.first().is_none_or(|word| word != "}")).filter_map(|words| {
        let [kinds, path] = words.as_slice() else { return None };
        let is_content = kinds.to_lowercase().split('+').any(|kind| kind == "game");
        let path = path.replace("|gameinfo_path|", &format!("{content}/")).replace("|all_source_engine_paths|", "");
        // A star stands for folders that players fill.
        (is_content && !path.contains('*')).then_some(path)
    });
    paths.collect()
}

/// The archives that a place stands for. The game leaves out the end of their names, and looks for `pak01` in every folder.
fn archives(place: &Path) -> Option<PathBuf> {
    let is_archive = place.extension().is_some_and(|end| end.eq_ignore_ascii_case("vpk"));
    let named = if is_archive { place.with_extension("") } else { place.join("pak01") };
    let mut directory = named.into_os_string();
    directory.push("_dir.vpk");
    [PathBuf::from(directory), place.to_owned()].into_iter().find(|path| path.exists() && (is_archive || path != place))
}

/// The folder of an installed Steam program.
fn program(app: u32) -> Option<PathBuf> {
    let (app, library) = SteamDir::locate().ok()?.find_app(app).ok()??;
    Some(library.resolve_app_dir(&app))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_games_say_where_their_files_are() {
        let left4dead2 = "\"GameInfo\"\n{\n\tFileSystem\n\t{\n\t\tSearchPaths\n\t\t{\n\t\t\tGame\t\t\t\tupdate\n\t\t\tGame |gameinfo_path|.\n\t\t\tGame hl2 // old\n\t\t}\n\t}\n}";
        assert_eq!(search_paths(left4dead2, "left4dead2"), ["update", "left4dead2/.", "hl2"]);
        let half_life2 = "FileSystem\n{\n\"SearchPaths\"\n{\n// comment\n\ngame+mod+custom_mod hl2/custom/*\ngame+mod \"hl2/hl2_misc.vpk\"\nplatform platform/platform.vpk\ngame |all_source_engine_paths|hl2\ngame \"C:/Old Games/more.vpk\"\n}\nGame other\n}";
        assert_eq!(search_paths(half_life2, "hl2"), ["hl2/hl2_misc.vpk", "hl2", "C:/Old Games/more.vpk"]);

        let folder = tempfile::tempdir().unwrap();
        let place = |name: &str| folder.path().join(name);
        fs::create_dir(place("hl2")).unwrap();
        assert_eq!(archives(&place("hl2")), None);
        for name in ["hl2/pak01_dir.vpk", "hl2/hl2_misc_dir.vpk"] {
            fs::write(place(name), "").unwrap();
        }
        assert_eq!(archives(&place("hl2")), Some(place("hl2/pak01_dir.vpk")));
        assert_eq!(archives(&place("hl2/hl2_misc.vpk")), Some(place("hl2/hl2_misc_dir.vpk")));
    }
}
