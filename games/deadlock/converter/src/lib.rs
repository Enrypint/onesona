//! Puts a Sona avatar on a Deadlock hero. The result is one `.vpk` for the game's addons folder.

mod archive;
mod dmx;
mod fit;
pub mod hero;
pub mod install;
mod kv3;
mod material;
mod mesh;
mod patch;
pub mod tools;

use std::fs;
use std::path::Path;
use std::sync::Arc;

use anyhow::{Context, Result, ensure};
use glam::Mat4;
use serde::{Deserialize, Serialize};
use sona::manifest::Manifest;
use sona::{Avatar, HUMAN_BONES, HumanBone, Package};

use dmx::Dmx;
use hero::{Hero, Model, Role};
use mesh::{Mesh, Outfit};
use tools::Tools;

/// What this game is called in an avatar's `games` folder.
const GAME: &str = "deadlock";

/// What the player decides about a build besides the clothes.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct Options {
    /// Size of the avatar's head with everything on it. The rest is as large as the hero.
    pub head: f32,
    /// Whether ears, tails and cloth swing.
    pub swing: bool,
    /// Larger textures are scaled down.
    pub max_texture: u32,
}

impl Default for Options {
    fn default() -> Self {
        Self { head: 1.0, swing: true, max_texture: 2048 }
    }
}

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
            Self::Compile => "compiling, which can take a few minutes",
            Self::Pack => "packing",
        }
    }
}

pub fn read(path: &Path) -> Result<Package> {
    let package = if path.is_dir() {
        Package::read_folder(path)
    } else {
        fs::read(path).map_err(Into::into).and_then(|b| Package::unzip(&b))
    };
    package.with_context(|| format!("cannot read the avatar {}", path.display()))
}

/// Takes the game's own pictures of the heroes into `folder`, where [`Hero::picture`] finds them.
pub fn take_portraits(tools: &Tools, heroes: &[Hero], folder: &Path) -> Result<()> {
    let paths: Vec<String> = heroes.iter().map(|hero| format!("{}.vtex_c", hero.picture())).collect();
    tools.extract(&paths.join(","), folder)
}

/// Where the hero's human bones rest, as the engine measures it. Taking a hero out of the game takes a while, so the answer is
/// kept in `folder` until the hero changes.
pub fn rest(tools: &Tools, hero: &Hero, folder: &Path) -> Result<[Option<Mat4>; HUMAN_BONES]> {
    let kept = folder.join(format!("{}.json", hero.id));
    let version = hero.checksum.map_or_else(|| tools.version(), |checksum| Ok(checksum.into()))?;
    let known = fs::read(&kept).ok().and_then(|bytes| serde_json::from_slice::<Rest>(&bytes).ok());
    if let Some(known) = known.filter(|known| known.version == version && known.bones.len() == HUMAN_BONES) {
        return Ok(std::array::from_fn(|i| known.bones[i].map(|bone| Mat4::from_cols_array(&bone))));
    }
    let content = folder.join(&hero.id);
    tools.extract(&hero.compiled(), &content)?;
    let source = content.join(&hero.model);
    let text = fs::read_to_string(&source).with_context(|| format!("the game has no {}", hero.model))?;
    let rest = fit::rest(&hero::skeleton(&kv3::Document::parse(text)?.root)?);
    let _ = fs::remove_dir_all(content);
    let bones = rest.iter().map(|bone| bone.map(|bone| bone.to_cols_array())).collect();
    fs::write(kept, serde_json::to_vec(&Rest { version, bones })?)?;
    Ok(rest)
}

#[derive(Serialize, Deserialize)]
struct Rest {
    /// The checksum of the hero's model, or else [`Tools::version`].
    version: u64,
    bones: Vec<Option<[f32; 16]>>,
}

/// Builds the avatar on the hero into `output`. `toggles` names the ones that are on; None takes the avatar's own choice.
pub fn build(
    tools: &Tools,
    package: &Package,
    hero: &Hero,
    toggles: Option<&[String]>,
    options: &Options,
    output: &Path,
    progress: &mut dyn FnMut(Step),
) -> Result<()> {
    let avatar = Arc::new(Avatar::load(package, GAME, options.max_texture)?);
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
    dress(&avatar, &toggles, options, hero, &content)?;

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
    let mark = compiled.join(install::MARK);
    fs::create_dir_all(&mark)?;
    fs::write(mark.join(format!("{}.txt", hero.code)), "An avatar by Onesona")?;
    tools.pack(&compiled, output)?;
    ensure!(install::hero_of(output)?.is_some_and(|code| code == hero.code), "the archive lacks its mark");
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
fn dress(avatar: &Arc<Avatar>, toggles: &[bool], options: &Options, hero: &Hero, content: &Path) -> Result<()> {
    let source = content.join(&hero.model);
    let mesh = |path: &str| {
        let bytes = fs::read(content.join(path)).with_context(|| format!("cannot read {path}"))?;
        Dmx::read(&bytes).with_context(|| format!("cannot read {path}"))
    };
    let model = Model::read(fs::read_to_string(&source)?, hero, mesh)?;
    let fitted = fit::stand(avatar, &model.bones, options);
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
