//! Puts a Sona avatar on a Deadlock hero. The result is one `.vpk` for the game's addons folder.

mod dmx;
mod fit;
pub mod hero;
pub mod install;
mod kv3;
mod material;
mod mesh;
pub mod page;
mod patch;
pub mod tools;

use std::fs;
use std::path::{Path, PathBuf};
use std::sync::Arc;

use anyhow::{Context, Result, ensure};
use sona::manifest::Manifest;
use sona::{Avatar, HumanBone, Package};

use dmx::Dmx;
use hero::{Hero, Model, Role};
use mesh::{Mesh, Outfit};
use tools::Tools;

/// What this game is called in an avatar's `games` folder.
const GAME: &str = "deadlock";
const MAX_TEXTURE: u32 = 2048;

/// The steps of a build, in order.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Step {
    Extract,
    Fit,
    Compile,
    Pack,
}

impl Step {
    pub const ALL: [Self; 4] = [Self::Extract, Self::Fit, Self::Compile, Self::Pack];

    pub fn describe(self) -> &'static str {
        match self {
            Self::Extract => "taking the hero out of the game",
            Self::Fit => "putting the avatar on the hero's bones",
            Self::Compile => "compiling, which takes a minute or two",
            Self::Pack => "packing",
        }
    }
}

/// An avatar on this computer: what a player can choose about it, or why it cannot be read.
pub struct Found {
    pub path: PathBuf,
    pub manifest: Result<Manifest>,
}

/// The avatars in a folder, files and folders alike.
pub fn avatars(folder: &Path) -> Vec<Found> {
    let paths = fs::read_dir(folder).into_iter().flatten().flatten().map(|file| file.path());
    let is_avatar = |path: &PathBuf| path.extension().is_some_and(|end| end == "sona") || path.join("sona.json").is_file();
    let manifest = |path: &Path| Ok(read(path)?.manifest(GAME)?);
    let mut found: Vec<Found> = paths.filter(is_avatar).map(|path| Found { manifest: manifest(&path), path }).collect();
    // Broken ones come last.
    found.sort_by_key(|found| {
        found.manifest.as_ref().map(|manifest| manifest.name.to_lowercase()).map_err(|_| found.path.clone())
    });
    found
}

pub fn read(path: &Path) -> Result<Package> {
    let package = if path.is_dir() {
        Package::read_folder(path)
    } else {
        fs::read(path).map_err(Into::into).and_then(|b| Package::unzip(&b))
    };
    package.with_context(|| format!("cannot read the avatar {}", path.display()))
}

/// Takes the game's own pictures of all heroes into `folder`, where [`Hero::picture`] finds them.
pub fn take_portraits(tools: &Tools, folder: &Path) -> Result<()> {
    let paths: Vec<String> = Hero::all()?.iter().map(|hero| format!("{}.vtex_c", hero.picture())).collect();
    tools.extract(&paths.join(","), folder)
}

/// Builds the avatar on the hero into `output`. `toggles` names the ones that are on; None takes the avatar's own choice.
pub fn build(
    tools: &Tools,
    package: &Package,
    hero: &Hero,
    toggles: Option<&[String]>,
    output: &Path,
    progress: &mut dyn FnMut(Step),
) -> Result<()> {
    let avatar = Arc::new(Avatar::load(package, GAME, MAX_TEXTURE)?);
    let toggles = choose(&avatar.manifest, toggles)?;
    tools.check()?;

    progress(Step::Extract);
    let addon = format!("sona_{}", hero.id);
    let [content, compiled] = tools.workshop(&addon)?;
    tools.extract(&hero.compiled(), &content)?;
    let source = content.join(&hero.model);
    ensure!(source.is_file(), "the game has no {}; an update may have moved the hero, so look for a newer Sona", hero.model);
    // Animations stay in the game. The model only refers to them.
    let _ = fs::remove_dir_all(source.with_file_name("clips"));

    progress(Step::Fit);
    dress(&avatar, &toggles, hero, &content)?;

    progress(Step::Compile);
    tools.compile(&source, &content.join("compiler.log"))?;

    progress(Step::Pack);
    // The compiler's own notes do not belong into the archive.
    for note in fs::read_dir(&compiled)?.flatten().filter(|entry| entry.path().is_file()) {
        fs::remove_file(note.path())?;
    }
    // Neither do copies of plain textures that the game has under the same names.
    let _ = fs::remove_dir_all(compiled.join("materials"));
    ensure!(compiled.join(hero.compiled()).is_file(), "the compiler wrote no model; its report is in {}", content.display());
    tools.pack(&compiled, output)?;
    let names = install::names(output)?;
    ensure!(names.contains(&hero.compiled()), "the archive lacks the hero's model");
    // Pieces of the game do not lie around longer than needed.
    let _ = fs::remove_dir_all(content);
    let _ = fs::remove_dir_all(compiled);
    Ok(())
}

fn choose(manifest: &Manifest, named: Option<&[String]>) -> Result<Vec<bool>> {
    let Some(named) = named else { return Ok(manifest.toggles.values().map(|toggle| toggle.on).collect()) };
    let known: Vec<&str> = manifest.toggles.keys().map(String::as_str).collect();
    for name in named {
        ensure!(known.contains(&name.as_str()), "the avatar has no toggle `{name}`; it has: {}", known.join(", "));
    }
    Ok(known.iter().map(|known| named.iter().any(|name| name == known)).collect())
}

/// Replaces the hero's body in the extracted sources.
fn dress(avatar: &Arc<Avatar>, toggles: &[bool], hero: &Hero, content: &Path) -> Result<()> {
    let source = content.join(&hero.model);
    let mesh = |path: &str| {
        let bytes = fs::read(content.join(path)).with_context(|| format!("cannot read {path}"))?;
        Dmx::read(&bytes).with_context(|| format!("cannot read {path}"))
    };
    let model = Model::read(fs::read_to_string(&source)?, hero, mesh)?;
    let fitted = fit::stand(avatar, &model.bones);
    let outfit = Outfit::new(avatar, toggles);
    ensure!(!outfit.slots.is_empty(), "nothing of the avatar is visible with these toggles");

    let folder = hero.model.rsplit_once('/').map_or("", |(folder, _)| folder);
    let materials = format!("{folder}/materials/sona");
    let materials = material::write(avatar, &outfit, &content.join(&materials), &materials)?;

    let mut files: Vec<(&Role, String)> = Vec::new();
    for mesh in model.meshes.iter().filter(|mesh| mesh.role != Role::Keep) {
        if files.iter().any(|(role, _)| **role == mesh.role) {
            continue;
        }
        let name = match &mesh.role {
            Role::Avatar(None) => "sona_avatar".to_owned(),
            Role::Avatar(Some(face)) => format!("sona_avatar_{face}"),
            _ => "sona_nothing".to_owned(),
        };
        let built = match &mesh.role {
            Role::Avatar(face) => Mesh::new(avatar, &outfit, &fitted, face.as_deref(), &materials),
            _ => {
                let is_pelvis = |bone: &hero::Bone| hero::human_bone(&bone.name) == Some(HumanBone::Hips);
                let pelvis = model.bones.iter().position(is_pelvis).context("the hero has no pelvis")?;
                Mesh::speck(pelvis, &fitted.bones, &materials[0])
            }
        };
        let file = format!("{folder}/{name}.dmx");
        let bytes = built.write(&fs::read(content.join(&mesh.file))?, &fitted.bones, model.bones.len())?;
        fs::write(content.join(&file), bytes)?;
        files.push((&mesh.role, file));
    }
    let file_of = |role: &Role| files.iter().find(|(known, _)| *known == role).map(|(_, file)| file.clone());
    fs::write(&source, patch::patch(&model, &fitted, file_of)?)?;
    Ok(())
}
