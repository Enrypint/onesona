//! Builds avatars for games that only load their own formats. In Deadlock and in Valve's older games an avatar takes the
//! place of a character, and for POSTAL 2 all avatars become packages.

use std::fs;
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::path::{Path, PathBuf};

use anyhow::{Context, anyhow};
use onesona_installer::{Result, Trouble};
use serde::Serialize;
use serde_json::{Value, json};
use sona_deadlock::hero::Hero;
use sona_native::settings::Settings;
use sona_source::game::Game;
use tauri::ipc::{Channel, Response};
use tauri::{AppHandle, State};
use tauri_plugin_dialog::DialogExt;

use crate::App;

const DEADLOCK: &str = "deadlock";
const POSTAL: &str = "postal2";
const SOURCE: [&Game; 4] = [&sona_left4dead2::GAME, &sona_half_life2::GAME, &sona_portal2::GAME, &sona_black_mesa::GAME];

const PORTRAITS: &str = "deadlock/portraits";
const RUSSIAN_NAMES: &str = "game/citadel/resource/localization/citadel_gc_hero_names/citadel_gc_hero_names_russian.txt";

/// A game where an avatar takes the place of a character.
#[derive(Clone, Copy)]
enum Maker {
    Deadlock,
    Source(&'static Game),
}

/// What a build in one of these games needs, and whom an avatar can replace there.
#[derive(Serialize)]
pub struct Cast {
    characters: Vec<Value>,
    /// Programs of Deadlock's builds that are missing.
    tools: Vec<&'static str>,
    /// How to get Valve's compiler when it is missing.
    help: Option<String>,
}

/// What the player should know about an avatar that is in the game now.
#[derive(Serialize)]
pub struct Installed {
    /// Other mods for the same character, and whether they win over this one, if that is known.
    rivals: Vec<(String, Option<bool>)>,
}

#[derive(Serialize)]
pub struct Converted {
    name: String,
    error: Option<String>,
}

fn failed(what: &str) -> impl Fn(anyhow::Error) -> Trouble + '_ {
    move |error| Trouble::failed(what, format!("{error:#}"))
}

/// Runs a converter. Avatars come from anywhere, and a crash on one must not leave the player waiting forever.
fn convert<T>(what: &str, work: impl FnOnce() -> anyhow::Result<T>) -> Result<T> {
    let result = catch_unwind(AssertUnwindSafe(work));
    result.unwrap_or_else(|_| Err(anyhow!("the converter crashed, which is a mistake in Onesona"))).map_err(failed(what))
}

fn folder(app: &App, id: &str) -> Result<PathBuf> {
    let installer = app.installer();
    installer.status_of(installer.pack.game(id)?)?.folder.ok_or(Trouble::Missing)
}

/// The tools that the player named, with the game where this program found it.
fn deadlock(app: &App) -> sona_deadlock::tools::Tools {
    sona_deadlock::tools::Tools { game: folder(app, DEADLOCK).ok(), ..sona_deadlock::tools::Tools::load(&app.sona) }
}

fn source(app: &App, game: &Game) -> sona_source::game::Tools {
    sona_source::game::Tools { game: folder(app, game.id).ok(), ..sona_source::game::Tools::load(&app.sona, game) }
}

impl Maker {
    fn of(id: &str) -> Result<Self> {
        let game = SOURCE.into_iter().find(|game| game.id == id).map(Self::Source);
        game.or((id == DEADLOCK).then_some(Self::Deadlock)).ok_or_else(|| Trouble::failed(id, "it has no characters"))
    }

    fn id(self) -> &'static str {
        match self {
            Self::Deadlock => DEADLOCK,
            Self::Source(game) => game.id,
        }
    }

    fn name(self) -> &'static str {
        match self {
            Self::Deadlock => "Deadlock",
            Self::Source(game) => game.name,
        }
    }

    /// Where an avatar waits until it is in the game.
    fn built(self, app: &App, character: &str) -> anyhow::Result<PathBuf> {
        // Only names from the lists of characters get into a path.
        let character = match self {
            Self::Deadlock => Hero::find(character)?.id,
            Self::Source(game) => game.character(character)?.id,
        };
        Ok(app.sona.join(self.id()).join(format!("{character}_dir.vpk")))
    }

    fn build(
        self,
        app: &App,
        avatar: &Path,
        character: &str,
        toggles: &[String],
        tell: &mut dyn FnMut(usize),
    ) -> anyhow::Result<()> {
        let output = self.built(app, character)?;
        match self {
            Self::Deadlock => {
                let (hero, avatar) = (Hero::find(character)?, sona_deadlock::read(avatar)?);
                sona_deadlock::build(&deadlock(app), &avatar, &hero, Some(toggles), &output, &mut |step| tell(step as usize))
            }
            Self::Source(game) => {
                let (character, avatar) = (game.character(character)?, sona_source::read(avatar)?);
                game.build(&source(app, game), &avatar, &character, Some(toggles), &output, &mut |step| tell(step as usize))
            }
        }
    }

    /// Puts a finished archive into the game. Returns where it is now, and its rivals.
    fn install(self, app: &App, file: &Path) -> anyhow::Result<(PathBuf, Installed)> {
        match self {
            Self::Deadlock => {
                let done = sona_deadlock::install::install(&deadlock(app), file)?;
                let name = |path: &Path| path.file_name().unwrap_or_default().to_string_lossy().into_owned();
                let rivals = done.rivals.iter().map(|rival| (name(rival), Some(!done.wins(rival)))).collect();
                Ok((done.file, Installed { rivals }))
            }
            Self::Source(game) => {
                let tools = source(app, game);
                let (done, folder) = (game.install(&tools, file)?, tools.game(game)?);
                let name = |path: &Path| path.strip_prefix(&folder).unwrap_or(path).display().to_string();
                let rivals = done.rivals.iter().map(|rival| (name(rival), None)).collect();
                Ok((done.file, Installed { rivals }))
            }
        }
    }

    /// Where the game looks for archives.
    fn shelf(self, app: &App) -> Result<PathBuf> {
        let shelf = match self {
            Self::Deadlock => "game/citadel/addons",
            Self::Source(game) => game.shelf,
        };
        Ok(folder(app, self.id())?.join(shelf))
    }

    /// Archives in the game that Sona made, by this program or without it.
    fn own(self, app: &App) -> Result<Vec<PathBuf>> {
        // Every archive of Sona has such a folder, and no other mod does.
        let is_own = |path: &PathBuf| match self {
            Self::Deadlock => {
                sona_deadlock::install::names(path).is_ok_and(|names| names.iter().any(|name| name.contains("/materials/sona/")))
            }
            Self::Source(_) => sona_source::vpk::Archive::open(path)
                .is_ok_and(|archive| archive.names().any(|name| name.starts_with("materials/models/sona/"))),
        };
        let files = fs::read_dir(self.shelf(app)?).into_iter().flatten().flatten().map(|entry| entry.path());
        Ok(files.filter(|path| path.extension().is_some_and(|end| end == "vpk")).filter(is_own).collect())
    }
}

/// Whom an avatar can replace in a game, and what is missing for a build.
#[tauri::command(async)]
pub fn cast(app: State<App>, game: String) -> Result<Cast> {
    let maker = Maker::of(&game)?;
    let failed = failed(maker.name());
    match maker {
        Maker::Deadlock => {
            let tools = deadlock(&app);
            let missing = [("viewer", tools.viewer().is_err()), ("csdk", tools.csdk().is_err())];
            let tools = missing.into_iter().filter(|(_, is_missing)| *is_missing).map(|(tool, _)| tool).collect();
            Ok(Cast { characters: heroes(&app).map_err(failed)?, tools, help: None })
        }
        Maker::Source(game) => {
            let help = source(&app, game).compiler(game).err().map(|error| format!("{error:#}"));
            let characters = game.characters().map_err(failed)?;
            let characters = characters.iter().map(|character| json!({ "id": character.id, "name": character.name })).collect();
            Ok(Cast { characters, tools: Vec::new(), help })
        }
    }
}

/// Deadlock's heroes, with the names that the game has for them in Russian.
fn heroes(app: &App) -> anyhow::Result<Vec<Value>> {
    let names = folder(app, DEADLOCK).ok().and_then(|folder| fs::read_to_string(folder.join(RUSSIAN_NAMES)).ok());
    let find = |key: &str| {
        let names = names.as_deref()?;
        let line = names.lines().find(|line| line.trim_start().starts_with(&format!("\"hero_{key}:n\"")))?;
        // `#|f|#` before a name tells its gender.
        line.split('"').nth(3)?.rsplit("|#").next()
    };
    let describe = |hero: Hero| json!({ "id": hero.id, "name": hero.name, "russian": find(&hero.code) });
    Ok(Hero::all()?.into_iter().map(describe).collect())
}

/// Lets the player choose the folder of a program for Deadlock. Answers false when they closed the question.
#[tauri::command(async)]
pub fn name_tool(handle: AppHandle, app: State<App>, tool: String) -> Result<bool> {
    use sona_deadlock::tools::Tools;
    let Some(folder) = handle.dialog().file().blocking_pick_folder() else { return Ok(false) };
    let folder = folder.into_path().map_err(|error| Trouble::failed("the folder", error))?;
    let named = match tool.as_str() {
        "viewer" => Tools { viewer: Some(folder), ..Tools::default() },
        _ => Tools { csdk: Some(folder), ..Tools::default() },
    };
    let is_right = if tool == "viewer" { named.viewer().is_ok() } else { named.csdk().is_ok() };
    if !is_right {
        return Err(Trouble::WrongFolder);
    }
    Tools::load(&app.sona).renamed(named).save(&app.sona).map_err(failed("the folder"))?;
    Ok(true)
}

/// Deadlock's own picture of a hero. The first call takes all of them out of the game.
#[tauri::command(async)]
pub fn portrait(app: State<App>, hero: String) -> Result<Response> {
    let kept = app.sona.join(PORTRAITS);
    let file = Hero::find(&hero).map(|hero| kept.join(hero.picture()).with_extension("png")).map_err(failed("the hero"))?;
    if !file.is_file() {
        let _one_at_a_time = app.portraits.lock();
        if !file.is_file() {
            sona_deadlock::take_portraits(&deadlock(&app), &kept).map_err(failed("the pictures"))?;
        }
    }
    fs::read(&file).map(Response::new).map_err(|error| Trouble::failed(file.display(), error))
}

/// Builds the avatar in the place of a character and puts it into the game. `steps` hears the number of each step as it
/// begins.
#[tauri::command(async)]
pub fn build(
    app: State<App>,
    game: String,
    file: String,
    character: String,
    toggles: Vec<String>,
    steps: Channel<usize>,
) -> Result<Installed> {
    let maker = Maker::of(&game)?;
    let avatar = crate::library::place(&app, &file)?;
    convert(maker.name(), || maker.build(&app, &avatar, &character, &toggles, &mut |step| _ = steps.send(step)))?;
    install_build(app, game, character)
}

/// Puts an avatar that was built into the game. If the game is running, the build stays for another try.
#[tauri::command(async)]
pub fn install_build(app: State<App>, game: String, character: String) -> Result<Installed> {
    let maker = Maker::of(&game)?;
    let failed = failed(maker.name());
    let built = maker.built(&app, &character).map_err(&failed)?;
    if app.is_running(&game) {
        return Err(Trouble::Running);
    }
    let shelf = maker.shelf(&app)?;
    let is_new = !shelf.exists();
    let (file, installed) = maker.install(&app, &built).map_err(&failed)?;
    let _ = fs::remove_file(&built);
    app.installer().note_avatar(&game, &file, is_new.then_some(shelf))?;
    Ok(installed)
}

/// Notes avatars that were built before this program, or without it, so that removing Sona finds them.
pub fn note_builds(app: &App, id: &str) -> Result<()> {
    let Ok(maker) = Maker::of(id) else { return Ok(()) };
    maker.own(app)?.iter().try_for_each(|file| app.installer().note_avatar(id, file, None))
}

/// Converts every avatar for POSTAL 2. The game may be open. `done` hears about each of them.
#[tauri::command(async)]
pub fn convert_postal(app: State<App>, done: Channel<Converted>) -> Result<()> {
    let folder = folder(&app, POSTAL)?;
    let settings = Settings::load(&app.sona.join("settings.json"));
    convert("POSTAL 2", || {
        let avatars = sona_postal2::find_avatars(&app.sona.join("avatars"))?;
        let avatars = (!avatars.is_empty()).then_some(avatars).context("there are no avatars yet")?;
        sona_postal2::convert_all(&folder, &avatars, &settings, &mut |path, result| {
            let file = path.file_stem().unwrap_or_default().to_string_lossy().into_owned();
            let _ = done.send(match result {
                Ok(avatar) => Converted { name: avatar.name, error: None },
                Err(error) => Converted { name: file, error: Some(format!("{error:#}")) },
            });
        })?;
        Ok(())
    })
}
