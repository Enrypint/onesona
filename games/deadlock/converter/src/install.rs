//! Puts a finished file into the game's addons folder, next to other mods and never over them. Only what Sona itself put there
//! for the same hero is replaced.

use std::fs;
use std::io::{Read, Write};
use std::path::{Path, PathBuf};

use anyhow::{Context, Result, bail, ensure};

use crate::hero::Hero;
use crate::tools::{Tools, is_game_running};

/// Every archive of Sona has this folder, and no other mod does.
const OWN: &str = "/materials/sona/";

/// What the player should know after an installation.
pub struct Installed {
    pub file: PathBuf,
    pub hero: Hero,
    /// Other files for the same hero. The game takes the one with the lowest number.
    pub rivals: Vec<PathBuf>,
    /// Whether the game is set up to look into the addons folder at all.
    pub is_searched: bool,
}

impl Installed {
    pub fn wins(&self, rival: &Path) -> bool {
        *self.file < *rival
    }
}

pub fn install(tools: &Tools, file: &Path) -> Result<Installed> {
    ensure!(!is_game_running(), "Deadlock is running; close it and try again");
    put(tools, file)
}

fn put(tools: &Tools, file: &Path) -> Result<Installed> {
    let models = names(file).with_context(|| format!("cannot read {}", file.display()))?;
    let hero = Hero::all()?.into_iter().find(|hero| models.contains(&hero.compiled()));
    let hero = hero.context("this file has no model of a hero that Sona knows")?;
    let citadel = tools.citadel()?;
    let addons = citadel.join("addons");
    fs::create_dir_all(&addons)?;

    let (mut own, mut rivals) = (None, Vec::new());
    for other in fs::read_dir(&addons)?.flatten().map(|entry| entry.path()) {
        let is_archive = other.to_string_lossy().ends_with("_dir.vpk");
        let Some(names) = is_archive.then(|| names(&other).ok()).flatten() else { continue };
        if names.contains(&hero.compiled()) {
            let is_own = own.is_none() && names.iter().any(|name| name.contains(OWN));
            if is_own { own = Some(other) } else { rivals.push(other) }
        }
    }
    rivals.sort();
    let settings = fs::read_to_string(citadel.join("gameinfo.gi"))?;
    let is_searched = settings.lines().any(|line| {
        let words: Vec<&str> = line.split_whitespace().map(|word| word.trim_matches('"')).collect();
        words.first().is_some_and(|word| word.eq_ignore_ascii_case("game")) && words.get(1) == Some(&"citadel/addons")
    });

    let bytes = fs::read(file)?;
    if let Some(place) = own {
        let new = place.with_extension("tmp");
        fs::write(&new, &bytes).with_context(|| format!("cannot write to {}", addons.display()))?;
        fs::rename(&new, &place)?;
        return Ok(Installed { file: place, hero, rivals, is_searched });
    }
    for number in 1..100 {
        let place = addons.join(format!("pak{number:02}_dir.vpk"));
        // `create_new` never replaces a file, even one that appeared this moment.
        match fs::File::create_new(&place) {
            Ok(mut new) => {
                new.write_all(&bytes).with_context(|| format!("cannot write {}", place.display()))?;
                return Ok(Installed { file: place, hero, rivals, is_searched });
            }
            Err(error) if error.kind() == std::io::ErrorKind::AlreadyExists => {}
            Err(error) => return Err(error).with_context(|| format!("cannot write to {}", addons.display())),
        }
    }
    bail!("all 99 places in {} are taken; remove a mod first", addons.display())
}

/// The files in an archive, from the directory at its start.
pub fn names(archive: &Path) -> Result<Vec<String>> {
    const SIGNATURE: u32 = 0x55AA_1234;
    let mut file = fs::File::open(archive)?;
    let mut number = || -> Result<u32> {
        let mut bytes = [0; 4];
        file.read_exact(&mut bytes)?;
        Ok(u32::from_le_bytes(bytes))
    };
    ensure!(number()? == SIGNATURE, "this is not a .vpk file");
    let (version, size) = (number()?, number()?);
    // Version 2 has the sizes of four more sections here.
    for _ in 0..if version == 2 { 4 } else { 0 } {
        number()?;
    }
    let mut directory = Vec::new();
    file.take(size.into()).read_to_end(&mut directory)?;

    let mut rest = directory.as_slice();
    let mut text = |skip: usize| -> Result<String> {
        let from = rest.get(skip..).context("the archive is cut off")?;
        let length = from.iter().position(|byte| *byte == 0).context("the archive is cut off")?;
        rest = &from[length + 1..];
        Ok(String::from_utf8_lossy(&from[..length]).into_owned())
    };
    // Names are sorted by extension, then by folder. An empty one ends each level.
    let mut names = Vec::new();
    let mut extension = text(0)?;
    while !extension.is_empty() {
        let mut folder = text(0)?;
        while !folder.is_empty() {
            let mut name = text(0)?;
            while !name.is_empty() {
                names.push(format!("{folder}/{name}.{extension}"));
                // After a name come 18 bytes about its content.
                name = text(18)?;
            }
            folder = text(0)?;
        }
        extension = text(0)?;
    }
    Ok(names)
}

#[cfg(test)]
mod tests {
    use std::fs;

    use super::{names, put};
    use crate::tools::Tools;

    const HERO: [&str; 3] = ["vmdl_c", "models/heroes_wip/familiar", "familiar_wip"];
    const MATERIAL: [&str; 3] = ["vmat_c", "models/heroes_wip/familiar/materials/sona", "0"];

    /// An archive with these files: extension, folder and name.
    fn archive(files: &[[&str; 3]]) -> Vec<u8> {
        let mut directory = Vec::new();
        for [extension, folder, name] in files {
            directory.extend(format!("{extension}\0{folder}\0{name}\0").bytes());
            directory.extend([0; 18 + 2]);
        }
        directory.push(0);
        [&0x55AA_1234u32.to_le_bytes()[..], &[2, 0, 0, 0], &(directory.len() as u32).to_le_bytes(), &[0; 16], &directory].concat()
    }

    #[test]
    fn replaces_only_its_own_files() {
        let folder = tempfile::tempdir().unwrap();
        let addons = folder.path().join("game/citadel/addons");
        fs::create_dir_all(&addons).unwrap();
        fs::write(addons.with_file_name("gameinfo.gi"), "SearchPaths\n{\n\tGame\tcitadel/addons\n}").unwrap();
        let others = [("pak01_dir.vpk", archive(&[["vmdl_c", "models", "another"]])), ("pak14_dir.vpk", archive(&[HERO]))];
        others.iter().for_each(|(name, content)| fs::write(addons.join(name), content).unwrap());
        let tools = Tools { game: Some(folder.path().into()), ..Tools::default() };

        let new = folder.path().join("new.vpk");
        for build in [&b"first"[..], b"second"] {
            fs::write(&new, [&archive(&[HERO, MATERIAL]), build].concat()).unwrap();
            assert_eq!(names(&new).unwrap()[0], "models/heroes_wip/familiar/familiar_wip.vmdl_c");
            let installed = put(&tools, &new).unwrap();
            assert_eq!(installed.file, addons.join("pak02_dir.vpk"));
            assert_eq!(installed.rivals, [addons.join("pak14_dir.vpk")]);
            assert!(installed.is_searched);
            assert_eq!(fs::read(installed.file).unwrap(), fs::read(&new).unwrap());
        }
        assert_eq!(fs::read_dir(&addons).unwrap().count(), 3);
        others.iter().for_each(|(name, content)| assert_eq!(&fs::read(addons.join(name)).unwrap(), content));
    }
}
