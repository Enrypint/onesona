//! Puts finished files into a folder of Sona's own. The game searches it before the folder that other mods share, so an avatar
//! wins over every skin of its hero, and no file of another mod has to move.

use std::fs;
use std::path::{Path, PathBuf};

use anyhow::{Context, Result, bail, ensure};

use crate::archive::files;
use crate::hero::Hero;
use crate::tools::{Tools, is_game_running};

/// Sona's folder, next to the `addons` of other mods. `gameinfo.gi` has to name it.
const OWN: &str = "onesona";
/// What `gameinfo.gi` has to say about it.
const LINE: [&str; 2] = ["game", "citadel/onesona"];
/// Every archive of Sona has this folder. The file in it is called like the hero in the game's files.
pub const MARK: &str = "sona";

/// An archive that Sona made.
pub struct Build {
    pub file: PathBuf,
    /// Whether it is in Sona's folder. Somebody put the others among other mods.
    pub is_placed: bool,
    /// The hero's name in the game's files.
    pub hero: String,
}

/// Puts an archive into the game, in the place of the older one for the same hero.
pub fn install(tools: &Tools, file: &Path) -> Result<PathBuf> {
    ensure!(!is_game_running(), "Deadlock is running; close it and try again");
    put(tools, file)
}

fn put(tools: &Tools, file: &Path) -> Result<PathBuf> {
    let hero = hero_of(file)?.context("this file has no avatar for a hero")?;
    let folder = tools.citadel()?.join(OWN);
    fs::create_dir_all(&folder).with_context(|| format!("cannot write to {}", folder.display()))?;
    let known = builds(tools)?.into_iter().find(|build| build.is_placed && build.hero == hero);
    let free = || (1..100).map(|number| folder.join(format!("pak{number:02}_dir.vpk"))).find(|place| !place.exists());
    let Some(place) = known.map(|build| build.file).or_else(free) else {
        bail!("all 99 places in {} are taken", folder.display());
    };
    let draft = place.with_extension("tmp");
    fs::copy(file, &draft)
        .and_then(|_| fs::rename(&draft, &place))
        .with_context(|| format!("cannot write {}", place.display()))?;
    Ok(place)
}

/// Whether the game is told to look into Sona's folder.
pub fn is_searched(tools: &Tools) -> Result<bool> {
    let text = fs::read(tools.citadel()?.join("gameinfo.gi")).unwrap_or_default();
    let words =
        |line: &str| line.split_whitespace().take(2).map(|word| word.trim_matches('"').to_lowercase()).collect::<Vec<_>>();
    Ok(String::from_utf8_lossy(&text).lines().any(|line| words(line) == LINE))
}

/// Takes the avatars of these heroes out of the game. Answers whether others are left.
pub fn take_out(tools: &Tools, heroes: &[String]) -> Result<bool> {
    let (gone, left): (Vec<_>, Vec<_>) =
        builds(tools)?.into_iter().filter(|build| build.is_placed).partition(|build| heroes.contains(&build.hero));
    for Build { file, .. } in gone {
        fs::remove_file(&file).with_context(|| format!("cannot delete {}", file.display()))?;
    }
    if left.is_empty() {
        let _ = fs::remove_dir(tools.citadel()?.join(OWN));
    }
    Ok(!left.is_empty())
}

/// Every archive in the game that Sona made. The content tells, so a file that got another name, another number or another folder
/// is found, too.
pub fn builds(tools: &Tools) -> Result<Vec<Build>> {
    let citadel = tools.citadel()?;
    let own = citadel.join(OWN);
    let mut builds = Vec::new();
    let folders = fs::read_dir(&citadel)?.flatten().map(|entry| entry.path());
    // Mod managers and players keep some in `addons2` or `disabled_addons`.
    let is_shelf =
        |folder: &PathBuf| *folder == own || folder.file_name().is_some_and(|name| name.to_string_lossy().contains("addons"));
    let mut folders: Vec<PathBuf> = folders.filter(is_shelf).collect();
    while let Some(folder) = folders.pop() {
        for entry in fs::read_dir(&folder).into_iter().flatten().flatten() {
            let file = entry.path();
            if entry.file_type().is_ok_and(|kind| kind.is_dir()) {
                folders.push(file);
            } else if let Ok(Some(hero)) = hero_of(&file) {
                builds.push(Build { is_placed: folder == own && file.extension().is_some_and(|end| end == "vpk"), file, hero });
            }
        }
    }
    builds.sort_by(|a, b| a.file.cmp(&b.file));
    Ok(builds)
}

/// The name in the game's files of the hero in an archive of Sona's. Other archives have none.
pub fn hero_of(archive: &Path) -> Result<Option<String>> {
    let files = files(archive).with_context(|| format!("cannot read {}", archive.display()))?;
    let marked =
        files.iter().find_map(|(name, _)| Some(name.strip_prefix(MARK)?.strip_prefix('/')?.strip_suffix(".txt")?.to_owned()));
    if marked.is_some() || !files.iter().any(|(name, _)| name.contains("/materials/sona/")) {
        return Ok(marked);
    }
    // The first builds had no mark.
    let hero = Hero::all()?.into_iter().find(|hero| files.iter().any(|(name, _)| *name == hero.compiled()));
    Ok(hero.map(|hero| hero.code))
}

#[cfg(test)]
mod tests {
    use std::fs;

    use super::{builds, put, take_out};
    use crate::archive::tests::archive;
    use crate::tools::Tools;

    const MODEL: [&str; 3] = ["vmdl_c", "models/heroes_wip/familiar", "familiar_wip"];

    #[test]
    fn knows_its_own_files_and_leaves_others_alone() {
        let folder = tempfile::tempdir().unwrap();
        let citadel = folder.path().join("game/citadel");
        let addons = citadel.join("addons");
        fs::create_dir_all(addons.join("old")).unwrap();
        fs::write(citadel.join("pak01_dir.vpk"), "").unwrap();
        let skin = archive(&[MODEL]);
        fs::write(addons.join("pak01_dir.vpk"), &skin).unwrap();
        fs::write(addons.join("notes.txt"), "mine").unwrap();
        let tools = Tools { game: Some(folder.path().into()), ..Tools::default() };
        assert!(builds(&tools).unwrap().is_empty());

        // Every hero has one place, and a new build takes that of the old one.
        let new = folder.path().join("new.vpk");
        for (hero, name, place) in [("familiar", "a", 1), ("haze", "b", 2), ("familiar", "c", 1)] {
            fs::write(&new, archive(&[MODEL, ["txt", "sona", hero], ["txt", "other", name]])).unwrap();
            let file = put(&tools, &new).unwrap();
            assert_eq!(file, citadel.join(format!("onesona/pak{place:02}_dir.vpk")));
            assert_eq!(fs::read(file).unwrap(), fs::read(&new).unwrap());
        }
        fs::write(&new, &skin).unwrap();
        assert!(put(&tools, &new).is_err());

        // Renamed, switched off by hand, and from before there was a mark.
        fs::write(addons.join("pak77_dir.vpk_"), archive(&[["txt", "sona", "viper"]])).unwrap();
        fs::write(addons.join("old/ears.vpk"), archive(&[MODEL, ["vmat_c", "models/heroes_wip/familiar/materials/sona", "0"]]))
            .unwrap();
        let found: Vec<_> = builds(&tools).unwrap().into_iter().map(|build| (build.hero, build.is_placed)).collect();
        let found: Vec<_> = found.iter().map(|(hero, is_placed)| (hero.as_str(), *is_placed)).collect();
        assert_eq!(found, [("familiar", false), ("viper", false), ("familiar", true), ("haze", true)]);

        assert!(take_out(&tools, &["familiar".into()]).unwrap());
        assert!(!take_out(&tools, &["haze".into()]).unwrap());
        assert!(!citadel.join("onesona").exists());
        assert_eq!(fs::read(addons.join("pak01_dir.vpk")).unwrap(), skin);
        assert_eq!(builds(&tools).unwrap().len(), 2);
    }
}
