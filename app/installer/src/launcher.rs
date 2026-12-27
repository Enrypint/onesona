//! Launchers that run a game in other folders than its own. The mods have to be there as well, or the game does not see them.

use std::fs;
use std::path::{Path, PathBuf};

use indexmap::IndexMap;
use serde::Deserialize;

use crate::computer::Computer;

/// Some launchers can give every version of a game a folder of its own, with its own mods. Their settings tell.
#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Apart {
    /// The folder that is there once more for every version, such as `mods`.
    pub what: String,
    /// Files with lines of `key=value`, relative to the game's folder or below `{appdata}`.
    pub settings: Vec<String>,
    /// The key of the game's folder. Settings for another folder do not count.
    pub folder: String,
    /// The key of the way in which versions are kept apart.
    pub key: String,
    /// Where they run, by the value of `key`. `{version}` stands for each folder that `versions` finds.
    pub to: IndexMap<String, String>,
    pub versions: String,
}

impl Apart {
    /// The folders inside `folder` in which the launcher runs the game. `versions` has the names of those that the mod is for.
    pub fn folders(&self, computer: &Computer, folder: &Path, versions: &[String]) -> Vec<PathBuf> {
        let same = |named: &str| fs::canonicalize(named).ok().is_some_and(|named| fs::canonicalize(folder).ok() == Some(named));
        let way = self.settings.iter().find_map(|file| {
            let text = fs::read(folder.join(computer.expand(file))).ok()?;
            let text = String::from_utf8_lossy(&text);
            property(&text, &self.folder).filter(|named| same(named))?;
            self.to.get(&property(&text, &self.key)?.to_lowercase())
        });
        match way {
            Some(way) if way.contains("{version}") => {
                versions.iter().map(|version| folder.join(way.replace("{version}", version))).collect()
            }
            Some(way) => vec![folder.join(way)],
            None => Vec::new(),
        }
    }

    /// Whether a path of the game is one that every version has for itself.
    pub fn has(&self, path: &str) -> bool {
        path.split('/').next() == Some(&self.what)
    }
}

/// A value from Java's settings. They write `C:\Games` as `C\:\\Games`, and may write letters as `\u0430`.
fn property(text: &str, key: &str) -> Option<String> {
    let value = text.lines().find_map(|line| line.trim_start().strip_prefix(key)?.trim_start().strip_prefix('='))?;
    let (mut found, mut letters) = (String::new(), value.trim_start().chars());
    while let Some(letter) = letters.next() {
        found.push(match letter {
            '\\' => match letters.next()? {
                'u' => char::from_u32(u32::from_str_radix(&letters.by_ref().take(4).collect::<String>(), 16).ok()?)?,
                plain => plain,
            },
            plain => plain,
        });
    }
    Some(found)
}

#[test]
fn reads_what_java_writes() {
    let text = "#Sat Dec 26\r\ngame.dir.separate=version\r\ngame.dir=C\\:\\\\Users\\\\\\u041b\\u0438\\u0441\\u0430\\\\game\r\n";
    assert_eq!(property(text, "game.dir").as_deref(), Some("C:\\Users\\Лиса\\game"));
    assert_eq!(property(text, "game.dir.separate").as_deref(), Some("version"));
    assert_eq!(property(text, "game"), None);
}
