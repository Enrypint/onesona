//! What all games with Valve's Source engine have in common: their skeleton, their model and texture files, and their compiler.
//! Games that load mods as they are get an avatar in the place of a character, as one `.vpk`. Garry's Mod does more by itself.
//!
//! Each of those games has a crate with a constant `GAME`, and all of them are used in the same way, by their own command line
//! and by other programs:
//!
//! ```no_run
//! # fn build(game: &sona_source::game::Game, home: &std::path::Path, folder: std::path::PathBuf) -> anyhow::Result<()> {
//! use sona_source::{Step, game::Tools, read};
//!
//! // `home` is Sona's folder for application data. A game that Steam does not know has to be named.
//! let tools = Tools { game: Some(folder), ..Tools::load(home, game) };
//! // Says what to install when Valve's compiler is missing.
//! tools.compiler(game)?;
//! let character = game.character("nick")?;
//! let file = home.join("nick.vpk");
//! game.build(&tools, &read("pip.sona".as_ref())?, &character, None, &file, &mut |step: Step| println!("{}", step.describe()))?;
//! println!("{}", game.install(&tools, &file)?.file.display());
//! # Ok(())
//! # }
//! ```

pub mod body;
pub mod compiler;
mod file;
pub mod game;
mod gloves;
mod human;
pub mod install;
pub mod mdl;
mod mesh;
pub mod outfit;
pub mod program;
pub mod replace;
pub mod skeleton;
pub mod smd;
pub mod textures;
pub mod vpk;

use std::collections::BTreeMap;
use std::fs;
use std::path::Path;
use std::sync::Arc;
use std::sync::atomic::{AtomicU32, Ordering};

use anyhow::{Context, Result, ensure};
use sona::{Avatar, Package};

use compiler::Compiler;
use game::{Character, Game, Tools};
use replace::{Dressed, Original};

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
            Self::Extract => "reading the character out of the game",
            Self::Fit => "putting the avatar on the character's bones",
            Self::Compile => "compiling",
            Self::Pack => "converting textures and packing",
        }
    }
}

pub fn read(path: &Path) -> Result<Package> {
    let package = if path.is_dir() {
        Package::read_folder(path)
    } else {
        fs::read(path).map_err(Into::into).and_then(|bytes| Package::unzip(&bytes))
    };
    package.with_context(|| format!("cannot read the avatar {}", path.display()))
}

/// Counts builds, so that each works in a folder of its own.
static BUILDS: AtomicU32 = AtomicU32::new(0);

impl Game {
    /// Builds the avatar in the place of the character into `output`. `toggles` names the ones that are on; None takes the
    /// avatar's own choice.
    pub fn build(
        &self,
        tools: &Tools,
        package: &Package,
        character: &Character,
        toggles: Option<&[String]>,
        output: &Path,
        progress: &mut dyn FnMut(Step),
    ) -> Result<()> {
        let avatar = Avatar::load(package, self.id, MAX_TEXTURE)?;
        let toggles = outfit::choose(&avatar.manifest, toggles)?;
        let avatar = Arc::new(outfit::wear(avatar, &toggles));
        tools.check(self)?;

        progress(Step::Extract);
        let files = tools.files(self)?;
        let find = |paths: &[String]| -> Result<Vec<Original>> {
            let found = paths.iter().map(|path| Original::read(&files, path, &character.bones));
            Ok(found.collect::<Result<Vec<_>>>()?.into_iter().flatten().collect())
        };
        let all = |path: &String| match path.strip_suffix('*') {
            Some(start) => files
                .list(&format!("models/{start}"), ".mdl")
                .iter()
                .map(|path| path["models/".len()..path.len() - 4].to_owned())
                .collect(),
            None => vec![path.clone()],
        };
        let weapons: Vec<String> = character.weapons.iter().flat_map(all).collect();
        let (bodies, arms, weapons) = (find(&character.bodies)?, find(&character.arms)?, find(&weapons)?);
        let stand_in = find(character.stands_on.as_slice())?;
        let first = bodies.first().or(stand_in.first());
        let first = first.with_context(|| format!("the game has no model for {}; look for a newer Sona", character.name))?;
        let mut gloves = None;
        if let Some(original) = find(character.gloves.as_slice())?.pop() {
            let meshes = original.meshes(&files)?;
            gloves = Some((original, meshes));
        }

        progress(Step::Fit);
        // Every build has materials of its own, so that two avatars never share one.
        let materials = format!(
            "models/sona/{}",
            &blake3::hash(format!("{} {}", avatar.manifest.id, character.id).as_bytes()).to_hex()[..12]
        );
        let dressed = Dressed::new(&avatar, first, self.max_bones, &materials)?;
        ensure!(!dressed.body.pieces.is_empty(), "nothing of the avatar is visible with these toggles");

        progress(Step::Compile);
        // The compiler works in a folder of ours, so it writes nothing into the game.
        let folder = std::env::temp_dir().join(format!(
            "sona-{}-{}-{}",
            self.id,
            std::process::id(),
            BUILDS.fetch_add(1, Ordering::Relaxed)
        ));
        let _ = fs::remove_dir_all(&folder);
        fs::create_dir_all(&folder)?;
        fs::write(folder.join("gameinfo.txt"), game_info(self, &tools.game(self)?))?;
        let program = tools.compiler(self)?;
        let compiler = Compiler { program: &program, game: &folder, options: &["-nop4"] };
        let mut built: BTreeMap<String, Vec<u8>> = BTreeMap::new();
        for (i, original) in bodies.iter().enumerate() {
            // The same person can have a second model with other bones.
            let other = if i == 0 { None } else { Some(Dressed::new(&avatar, original, self.max_bones, &materials)?) };
            built.extend(other.as_ref().unwrap_or(&dressed).body(original, &compiler, &folder.join(format!("body{i}")))?);
        }
        for (i, original) in arms.iter().enumerate() {
            built.extend(dressed.arms(original, &compiler, &folder.join(format!("arms{i}")))?);
        }
        for (i, original) in weapons.iter().enumerate() {
            let folder = folder.join(format!("weapon{i}"));
            let files = dressed.weapon(original, gloves.as_ref(), &original.meshes(&files)?, &compiler, &folder)?;
            built.extend(files.unwrap_or_default());
        }
        ensure!(!built.is_empty(), "nothing in the game shows {}; look for a newer Sona", character.name);

        progress(Step::Pack);
        built.extend(textures::write(&avatar.model, &materials, &dressed.slots(), true, MAX_TEXTURE, usize::MAX));
        built.insert("addoninfo.txt".into(), addon_info(self, &avatar, character).into_bytes());
        if let Some(parent) = output.parent() {
            fs::create_dir_all(parent)?;
        }
        fs::write(output, vpk::pack(&built)).with_context(|| format!("cannot write {}", output.display()))?;
        let _ = fs::remove_dir_all(folder);
        Ok(())
    }
}

/// What the compiler has to know: it writes here and finds the game's own files there.
fn game_info(game: &Game, folder: &Path) -> String {
    let content = folder.join(game.content).to_string_lossy().replace('\\', "/");
    let id = game.app;
    format!(
        "\"GameInfo\"
{{
	game \"Sona\"
	FileSystem
	{{
		SteamAppId {id}
		ToolsAppId 211
		SearchPaths
		{{
			game+mod+mod_write+default_write_path |gameinfo_path|.
			game \"{content}\"
		}}
	}}
}}
"
    )
}

/// What Left 4 Dead 2 shows in its list of add-ons. Other games ignore it.
fn addon_info(game: &Game, avatar: &Avatar, character: &Character) -> String {
    let plain = |text: &str| text.replace(['"', '\\', '\n'], " ");
    let (name, authors) = (plain(&avatar.manifest.name), plain(&avatar.manifest.authors.join(", ")));
    format!(
        "\"AddonInfo\"
{{
	addonSteamAppID {}
	addontitle \"{name} as {}\"
	addonversion 1
	addonauthor \"{authors}\"
	addonContent_Skin 1
	addonContent_Survivor \"{}\"
}}
",
        game.app, character.name, character.name
    )
}
