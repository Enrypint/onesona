//! Puts a finished archive where the game looks for it, next to other mods and never over them. Only what Sona itself put
//! there for the same character is replaced.

use std::fs;
use std::io::{ErrorKind, Write};
use std::path::{Path, PathBuf};

use anyhow::{Context, Result, bail, ensure};

use crate::game::{Character, Game, Names, Tools};
use crate::vpk::Archive;

/// Every archive of Sona has this folder, and no other mod does.
const OWN: &str = "materials/models/sona/";

/// What the player should know after an installation.
pub struct Installed {
    pub file: PathBuf,
    pub character: Character,
    /// Other files for the same character. Which one shows is up to the game.
    pub rivals: Vec<PathBuf>,
}

fn names(archive: &Path) -> Result<Vec<String>> {
    Archive::open(archive).map(|archive| archive.names().map(str::to_owned).collect())
}

fn replaces(names: &[String], character: &Character) -> bool {
    character.bodies.iter().chain(&character.arms).chain(&character.weapons).any(|model| match model.strip_suffix('*') {
        Some(start) => names.iter().any(|name| name.starts_with(&format!("models/{start}")) && name.ends_with(".mdl")),
        None => names.contains(&format!("models/{model}.mdl")),
    })
}

impl Game {
    /// Whom an archive replaces.
    pub fn character_of(&self, archive: &Path) -> Result<Character> {
        let names = names(archive).with_context(|| format!("cannot read {}", archive.display()))?;
        let character = self.characters()?.into_iter().find(|character| replaces(&names, character));
        character.with_context(|| format!("this file replaces nobody in {}", self.name))
    }

    /// Puts an archive that [`Game::build`] wrote into the game.
    pub fn install(&self, tools: &Tools, file: &Path) -> Result<Installed> {
        ensure!(!self.is_running(), "{} is running; close it and try again", self.name);
        let character = self.character_of(file)?;

        let shelf = tools.game(self)?.join(self.shelf);
        fs::create_dir_all(&shelf)?;
        let (mut own, mut rivals) = (None, Vec::new());
        // Left 4 Dead 2 keeps what comes from its workshop one folder deeper.
        for folder in [shelf.clone(), shelf.join("workshop")] {
            for other in fs::read_dir(folder).into_iter().flatten().flatten().map(|entry| entry.path()) {
                if other.extension().is_none_or(|end| end != "vpk") {
                    continue;
                }
                let Ok(names) = names(&other) else { continue };
                if replaces(&names, &character) {
                    let is_own = own.is_none() && names.iter().any(|name| name.starts_with(OWN));
                    if is_own { own = Some(other) } else { rivals.push(other) }
                }
            }
        }
        rivals.sort();

        let bytes = fs::read(file)?;
        if let Some(place) = own {
            let draft = place.with_extension("tmp");
            fs::write(&draft, &bytes).with_context(|| format!("cannot write to {}", shelf.display()))?;
            fs::rename(&draft, &place)?;
            return Ok(Installed { file: place, character, rivals });
        }
        for number in 1..100 {
            let name = match self.names {
                Names::Numbered => format!("pak{number:02}_dir.vpk"),
                Names::Free if number == 1 => format!("sona_{}.vpk", character.id),
                Names::Free => format!("sona_{}_{number}.vpk", character.id),
            };
            let place = shelf.join(name);
            // `create_new` never replaces a file, even one that appeared this moment.
            match fs::File::create_new(&place) {
                Ok(mut new) => {
                    new.write_all(&bytes).with_context(|| format!("cannot write {}", place.display()))?;
                    return Ok(Installed { file: place, character, rivals });
                }
                Err(error) if error.kind() == ErrorKind::AlreadyExists => {}
                Err(error) => return Err(error).with_context(|| format!("cannot write to {}", shelf.display())),
            }
        }
        bail!("all 99 places in {} are taken; remove a mod first", shelf.display())
    }
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeMap;

    use super::*;
    use crate::vpk::pack;

    const GAME: Game = Game {
        id: "test",
        name: "Test",
        app: 0,
        runs: &["no-such-game.exe"],
        content: "game",
        updates: &[],
        compilers: &[],
        compiler_help: "",
        compiler_app: None,
        max_bones: 127,
        shelf: "game/addons",
        names: Names::Free,
        characters: r#"{ "ann": { "name": "Ann", "bodies": ["people/ann"] }, "bob": { "name": "Bob", "bodies": ["people/bob"] } }"#,
    };

    fn archive(files: &[&str]) -> Vec<u8> {
        pack(&files.iter().map(|path| ((*path).to_owned(), path.bytes().collect())).collect::<BTreeMap<_, _>>())
    }

    #[test]
    fn replaces_only_its_own_files() {
        let folder = tempfile::tempdir().unwrap();
        let shelf = folder.path().join("game/addons");
        fs::create_dir_all(shelf.join("workshop")).unwrap();
        fs::write(folder.path().join("game/gameinfo.txt"), "").unwrap();
        let others =
            [("sona_bob.vpk", archive(&["models/people/ann.mdl"])), ("workshop/1.vpk", archive(&["models/people/bob.mdl"]))];
        others.iter().for_each(|(name, content)| fs::write(shelf.join(name), content).unwrap());
        let tools = Tools { game: Some(folder.path().into()), ..Tools::default() };

        let new = folder.path().join("new.vpk");
        for sound in ["sound/first.wav", "sound/second.wav"] {
            fs::write(&new, archive(&["models/people/bob.mdl", "materials/models/sona/1/m0.vmt", sound])).unwrap();
            let installed = GAME.install(&tools, &new).unwrap();
            assert_eq!((installed.character.name.as_str(), &installed.file), ("Bob", &shelf.join("sona_bob_2.vpk")));
            assert_eq!(installed.rivals, [shelf.join("workshop/1.vpk")]);
            assert_eq!(fs::read(installed.file).unwrap(), fs::read(&new).unwrap());
        }
        others.iter().for_each(|(name, content)| assert_eq!(&fs::read(shelf.join(name)).unwrap(), content));
        fs::write(&new, archive(&["models/people/cat.mdl"])).unwrap();
        assert!(GAME.install(&tools, &new).is_err());
    }
}
