//! Builds avatars for games that only load their own formats. In Deadlock and in Valve's older games an avatar takes the
//! place of a character, and for POSTAL 2 all avatars become packages.

use std::collections::BTreeMap;
use std::fs;
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::path::{Path, PathBuf};
use std::sync::atomic::Ordering::Relaxed;
use std::sync::{MutexGuard, PoisonError};
use std::time::{Duration, Instant};

use anyhow::{Context, anyhow};
use onesona_installer::game::Loader;
use onesona_installer::{Result, Step, Trouble};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use sona_deadlock::hero::Hero;
use sona_deadlock::tools::{Tools, find};
use sona_deadlock::{Options, install};
use sona_native::settings::Settings;
use sona_source::game::Game;
use tauri::ipc::{Channel, Response};
use tauri::{AppHandle, State};
use tauri_plugin_dialog::DialogExt;
use tauri_plugin_opener::OpenerExt;

use crate::App;

const DEADLOCK: &str = "deadlock";
const POSTAL: &str = "postal2";
const SOURCE: [&Game; 4] = [&sona_left4dead2::GAME, &sona_half_life2::GAME, &sona_portal2::GAME, &sona_black_mesa::GAME];

/// The programs that builds for Deadlock need, by their names in `loaders.json`. This program puts them into the folder
/// `tools` of Sona's.
const VIEWER: &str = "source-2-viewer";
const CSDK: &str = "csdk";

const PORTRAITS: &str = "deadlock/portraits";
const SKELETONS: &str = "deadlock/skeletons";
/// Which avatar stands in for whom, in the folder of each game, and which ones are built and wait until the game is closed.
const WORN: &str = "worn.json";
const WAITING: &str = "waiting.json";

/// A game where an avatar takes the place of a character.
#[derive(Clone, Copy)]
enum Maker {
    Deadlock,
    Source(&'static Game),
}

/// What a build in one of these games needs, and whom an avatar can replace there.
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Cast {
    characters: Vec<Value>,
    /// The characters that are avatars now, with which one it was if this program built it.
    worn: BTreeMap<String, Option<Wish>>,
    /// Characters whom an update of the game changed since.
    outdated: Vec<String>,
    /// Characters whose avatars are built and wait until the game is closed.
    waiting: Vec<String>,
    /// Archives of Sona's that somebody put among other mods.
    strays: Vec<Stray>,
    /// Whether the game's own pictures of the characters can be shown.
    has_pictures: bool,
    /// What has to be downloaded before the first build.
    programs: Vec<Program>,
    /// How to get Valve's compiler when it is missing, and whether Steam brings it when asked.
    help: Option<String>,
    is_in_steam: bool,
}

#[derive(Serialize)]
struct Program {
    name: String,
    version: String,
    page: String,
    /// Bytes that are still to come.
    size: u64,
}

#[derive(Serialize)]
pub struct Stray {
    /// From the game's folder.
    file: String,
    character: Option<String>,
    size: u64,
}

/// What a player wants a character to be. Which avatar it was is kept, but not how it was dressed: that is up to its own page.
#[derive(Clone, Serialize, Deserialize)]
pub struct Wish {
    /// The avatar's file and name, and the state of the file.
    file: String,
    name: String,
    stamp: String,
    /// The toggles that are on.
    #[serde(default, skip_serializing)]
    toggles: Vec<String>,
    /// Only builds for Deadlock ask for these.
    #[serde(default, skip_serializing)]
    options: Options,
    /// Which model the character had in the game.
    #[serde(default)]
    checksum: Option<u32>,
}

/// Other mods for the same characters.
type Rivals = BTreeMap<String, Vec<String>>;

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
fn deadlock(app: &App) -> Tools {
    Tools { game: folder(app, DEADLOCK).ok(), ..Tools::load(&app.sona) }
}

/// The programs that builds for Deadlock still need, and where each of them goes.
fn missing(app: &App) -> Vec<(&'static str, Loader, PathBuf)> {
    let (tools, own) = (deadlock(app), app.sona.join("tools"));
    let known = [(VIEWER, &tools.viewer, tools.can_pack().unwrap_or(false)), (CSDK, &tools.csdk, tools.csdk().is_ok())];
    let loaders = &app.installer().loaders;
    let missing = known.into_iter().filter_map(|(id, named, is_good)| {
        let program = loaders[id].clone();
        let place = own.join(format!("{id}-{}", program.version));
        // One that came from here before and has a newer version now is as good as missing.
        let is_old = named.as_ref().is_some_and(|named| named.starts_with(&own) && *named != place);
        (!is_good || is_old).then_some((id, program, place))
    });
    missing.collect()
}

fn remember(app: &App, id: &str, folder: PathBuf) -> Result<()> {
    let named = match id {
        VIEWER => Tools { viewer: Some(folder), ..Tools::default() },
        _ => Tools { csdk: Some(folder), ..Tools::default() },
    };
    Tools::load(&app.sona).renamed(named).save(&app.sona).map_err(failed("the folder"))
}

/// Deadlock's heroes, as the game on this computer has them.
fn heroes(app: &App) -> anyhow::Result<Vec<Hero>> {
    let folder = app.sona.join(SKELETONS);
    fs::create_dir_all(&folder)?;
    let _one_at_a_time = app.portraits.lock();
    Hero::here(&deadlock(app), &folder)
}

fn hero(app: &App, id: &str) -> anyhow::Result<Hero> {
    Hero::find(heroes(app)?, id)
}

/// While somebody has this, nobody else changes the avatars in a game. Games without builds do not need it.
pub fn turn<'a>(app: &'a App, id: &str) -> Option<MutexGuard<'a, ()>> {
    Maker::of(id).is_ok().then(|| app.builds.lock().unwrap_or_else(PoisonError::into_inner))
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
            Self::Deadlock => hero(app, character)?.id,
            Self::Source(game) => game.character(character)?.id,
        };
        Ok(app.sona.join(self.id()).join(format!("{character}_dir.vpk")))
    }

    fn build(
        self,
        app: &App,
        avatar: &Path,
        character: &str,
        wish: &mut Wish,
        tell: &mut dyn FnMut(usize),
    ) -> anyhow::Result<()> {
        let output = self.built(app, character)?;
        let Wish { toggles, options, checksum, .. } = wish;
        match self {
            Self::Deadlock => {
                let (hero, avatar) = (hero(app, character)?, sona_deadlock::read(avatar)?);
                *checksum = hero.checksum;
                let tell = &mut |step| tell(step as usize);
                sona_deadlock::build(&deadlock(app), &avatar, &hero, Some(toggles), options, &output, tell)
            }
            Self::Source(game) => {
                let (character, avatar) = (game.character(character)?, sona_source::read(avatar)?);
                game.build(&source(app, game), &avatar, &character, Some(toggles), &output, &mut |step| tell(step as usize))
            }
        }
    }

    /// Puts a finished archive into the game. Returns other mods for the same character.
    fn install(self, app: &App, file: &Path) -> Result<Vec<String>> {
        let failed = failed(self.name());
        match self {
            Self::Deadlock => install::install(&deadlock(app), file).map(|_| Vec::new()).map_err(failed),
            Self::Source(game) => {
                let shelf = folder(app, game.id)?.join(game.shelf);
                let is_new = !shelf.exists();
                let tools = source(app, game);
                let (done, folder) = (game.install(&tools, file).map_err(&failed)?, tools.game(game).map_err(&failed)?);
                app.installer().note_avatar(game.id, &done.file, is_new.then_some(shelf))?;
                let name = |path: &PathBuf| path.strip_prefix(&folder).unwrap_or(path).display().to_string();
                Ok(done.rivals.iter().map(name).collect())
            }
        }
    }

    /// The archives in the game that Sona made, by this program or without it, with the character that each of them replaces.
    fn worn(self, app: &App) -> Result<Vec<(String, PathBuf)>> {
        match self {
            Self::Deadlock => {
                let heroes = heroes(app).map_err(failed(self.name()))?;
                let id = |code: String| heroes.iter().find(|hero| hero.code == code).map_or(code, |hero| hero.id.clone());
                let builds = install::builds(&deadlock(app)).map_err(failed(self.name()))?.into_iter();
                Ok(builds.filter(|build| build.is_placed).map(|build| (id(build.hero), build.file)).collect())
            }
            Self::Source(game) => {
                let character = |path: PathBuf| Some((game.character_of(&path).ok()?.id, path));
                Ok(own(app, game)?.into_iter().filter_map(character).collect())
            }
        }
    }

    /// What this program keeps about a game: `WORN` or `WAITING`, by character.
    fn notes(self, app: &App, list: &str) -> BTreeMap<String, Wish> {
        let kept = fs::read(app.sona.join(self.id()).join(list)).ok();
        let kept: BTreeMap<String, Value> = kept.and_then(|bytes| serde_json::from_slice(&bytes).ok()).unwrap_or_default();
        kept.into_iter().filter_map(|(character, wish)| Some((character, serde_json::from_value(wish).ok()?))).collect()
    }

    /// Notes what a character is now. Without a wish it is nobody whom this program knows.
    fn note(self, app: &App, list: &str, character: &str, wish: Option<Wish>) -> Result<()> {
        let mut notes = self.notes(app, list);
        match wish {
            Some(wish) => _ = notes.insert(character.to_owned(), wish),
            None => _ = notes.remove(character),
        }
        let file = app.sona.join(self.id()).join(list);
        let written = file.parent().map_or(Ok(()), fs::create_dir_all);
        let written = written.and_then(|()| fs::write(&file, serde_json::to_vec_pretty(&notes)?));
        written.map_err(|error| Trouble::failed(file.display(), error))
    }
}

/// Archives in one of Valve's older games that Sona made.
fn own(app: &App, game: &Game) -> Result<Vec<PathBuf>> {
    // Every archive of Sona has such a folder, and no other mod does.
    let is_own = |path: &PathBuf| {
        let archive = sona_source::vpk::Archive::open(path);
        archive.is_ok_and(|archive| archive.names().any(|name| name.starts_with("materials/models/sona/")))
    };
    let shelf = folder(app, game.id)?.join(game.shelf);
    let files = fs::read_dir(shelf).into_iter().flatten().flatten().map(|entry| entry.path());
    Ok(files.filter(|path| path.extension().is_some_and(|end| end == "vpk")).filter(is_own).collect())
}

/// Archives for Deadlock that somebody put among other mods, with their full paths.
fn strays(app: &App) -> Result<Vec<(Stray, PathBuf)>> {
    let folder = folder(app, DEADLOCK)?;
    let failed = failed(Maker::Deadlock.name());
    let heroes = heroes(app).map_err(&failed)?;
    let describe = |install::Build { file, hero, .. }: install::Build| {
        let character = heroes.iter().find(|known| known.code == hero).map(|hero| hero.id.clone());
        let name = file.strip_prefix(&folder).unwrap_or(&file).display().to_string().replace('\\', "/");
        (Stray { file: name, character, size: file.metadata().map_or(0, |about| about.len()) }, file)
    };
    let builds = install::builds(&deadlock(app)).map_err(&failed)?;
    Ok(builds.into_iter().filter(|build| !build.is_placed).map(describe).collect())
}

/// Whom an avatar can replace in a game, and what is missing for a build.
#[tauri::command(async)]
pub fn cast(app: State<App>, game: String) -> Result<Cast> {
    let maker = Maker::of(&game)?;
    let failed = failed(maker.name());
    let notes = maker.notes(&app, WORN);
    // A game that is not installed any more has nobody in it.
    let worn = maker.worn(&app).unwrap_or_default().into_iter();
    let worn: BTreeMap<_, _> = worn.map(|(character, _)| (character.clone(), notes.get(&character).cloned())).collect();
    let waiting = maker.notes(&app, WAITING).into_keys().collect();
    match maker {
        Maker::Deadlock => {
            let describe = |(_, program, place): (_, Loader, PathBuf)| Program {
                size: onesona_installer::left(&program, &place),
                name: program.name,
                version: program.version,
                page: program.page,
            };
            let missing = missing(&app);
            let has_pictures = missing.iter().all(|(id, ..)| *id != VIEWER) || app.sona.join(PORTRAITS).is_dir();
            let programs = missing.into_iter().map(describe).collect();
            let heroes = heroes(&app).map_err(failed)?;
            let is_changed = |hero: &&Hero| {
                let built = worn.get(&hero.id).and_then(|wish| wish.as_ref()?.checksum);
                built.zip(hero.checksum).is_some_and(|(built, now)| built != now)
            };
            let outdated = heroes.iter().filter(is_changed).map(|hero| hero.id.clone()).collect();
            let russian = deadlock(&app).names("russian");
            let describe = |hero: &Hero| json!({ "id": hero.id, "name": hero.name, "russian": russian.get(&hero.code) });
            let characters = heroes.iter().map(describe).collect();
            let strays = strays(&app).unwrap_or_default().into_iter().map(|(stray, _)| stray).collect();
            Ok(Cast { characters, worn, outdated, waiting, strays, has_pictures, programs, help: None, is_in_steam: false })
        }
        Maker::Source(game) => {
            let help = source(&app, game).compiler(game).err().map(|error| format!("{error:#}"));
            let characters = game.characters().map_err(failed)?;
            let characters = characters.iter().map(|character| json!({ "id": character.id, "name": character.name })).collect();
            let (outdated, strays, programs) = (Vec::new(), Vec::new(), Vec::new());
            let is_in_steam = game.compiler_app.is_some();
            Ok(Cast { characters, worn, outdated, waiting, strays, has_pictures: false, programs, help, is_in_steam })
        }
    }
}

/// Downloads the programs that builds for Deadlock still need, or only the small one that `pictures` need. `steps` hears how
/// far that is.
#[tauri::command(async)]
pub fn equip(app: State<App>, pictures: bool, steps: Channel<Step>) -> Result<()> {
    app.stopped.store(false, Relaxed);
    for (id, program, folder) in missing(&app).into_iter().filter(|(id, ..)| !pictures || *id == VIEWER) {
        let mut told: Option<Instant> = None;
        let mut tell = |step| {
            // The window has no use for every single piece.
            if told.is_none_or(|told| told.elapsed() > Duration::from_millis(100)) {
                told = Some(Instant::now());
                let _ = steps.send(step);
            }
            !app.stopped.load(Relaxed)
        };
        onesona_installer::equip(&program, &folder, &mut tell)?;
        remember(&app, id, folder.clone())?;
        // Older versions have no use any more.
        let others = fs::read_dir(folder.with_file_name("")).into_iter().flatten().flatten();
        let is_older = |name: &str| name.starts_with(&format!("{id}-")) && !folder.ends_with(name);
        others
            .filter(|other| is_older(&other.file_name().to_string_lossy()))
            .for_each(|other| _ = fs::remove_dir_all(other.path()));
    }
    Ok(())
}

#[tauri::command]
pub fn stop_equipping(app: State<App>) {
    app.stopped.store(true, Relaxed);
}

/// Deletes what [`equip`] brought. Programs from elsewhere stay.
pub fn drop_programs(app: &App, id: &str) {
    if id == DEADLOCK {
        app.stopped.store(true, Relaxed);
        let _ = fs::remove_dir_all(app.sona.join("tools"));
    }
}

/// Lets a player who has the missing programs already show where. Answers false when they closed the question.
#[tauri::command(async)]
pub fn name_programs(handle: AppHandle, app: State<App>) -> Result<bool> {
    let Some(folder) = handle.dialog().file().blocking_pick_folder() else { return Ok(false) };
    let folder = folder.into_path().map_err(|error| Trouble::failed("the folder", error))?;
    let missing = missing(&app);
    let found: Vec<_> = missing.iter().filter_map(|(id, program, _)| Some((*id, find(&program.proof, &folder)?))).collect();
    if found.is_empty() {
        let files = missing.into_iter().map(|(_, program, _)| program.proof).collect();
        return Err(Trouble::Lacks { files });
    }
    for (id, folder) in found {
        let is_old = || Tools { viewer: Some(folder.clone()), ..Tools::default() }.can_pack().is_ok_and(|can| !can);
        if id == VIEWER && is_old() {
            return Err(Trouble::Old { name: "Source 2 Viewer".to_owned() });
        }
        remember(&app, id, folder)?;
    }
    Ok(true)
}

/// Asks Steam for the free program that brings Valve's compiler for a game. Steam asks the player.
#[tauri::command(async)]
pub fn ask_steam(handle: AppHandle, game: String) -> Result<()> {
    let Maker::Source(game) = Maker::of(&game)? else { return Err(Trouble::Missing) };
    let program = game.compiler_app.ok_or(Trouble::Missing)?;
    handle.opener().open_url(format!("steam://install/{program}"), None::<&str>).map_err(|error| Trouble::failed("Steam", error))
}

/// Deadlock's own picture of a hero, or nothing if the game has none. The first call takes all of them out of the game.
#[tauri::command(async)]
pub fn portrait(app: State<App>, character: String) -> Result<Response> {
    let kept = app.sona.join(PORTRAITS);
    let heroes = heroes(&app).map_err(failed("the heroes"))?;
    let hero = Hero::find(heroes.clone(), &character).map_err(failed("the hero"))?;
    let file = kept.join(hero.picture()).with_extension("png");
    if !file.is_file() {
        let _one_at_a_time = app.portraits.lock();
        if !file.is_file() {
            sona_deadlock::take_portraits(&deadlock(&app), &heroes, &kept).map_err(failed("the pictures"))?;
        }
    }
    Ok(Response::new(fs::read(&file).unwrap_or_default()))
}

/// The rest pose of a hero, for a preview: 16 numbers for each human bone, and none of them real where the hero lacks it.
#[tauri::command(async)]
pub fn hero_rest(app: State<App>, character: String) -> Result<Response> {
    let failed = failed("the hero");
    let hero = hero(&app, &character).map_err(&failed)?;
    let _one_at_a_time = app.portraits.lock();
    let rest = sona_deadlock::rest(&deadlock(&app), &hero, &app.sona.join(SKELETONS)).map_err(&failed)?;
    let numbers = rest.into_iter().flat_map(|bone| bone.map_or([f32::NAN; 16], |bone| bone.to_cols_array()));
    Ok(Response::new(numbers.flat_map(f32::to_le_bytes).collect::<Vec<u8>>()))
}

/// Gives characters of the game their own looks back.
#[tauri::command(async)]
pub fn take_out(app: State<App>, game: String, characters: Vec<String>) -> Result<()> {
    let maker = Maker::of(&game)?;
    let _turn = turn(&app, &game);
    if app.is_running(&game) {
        return Err(Trouble::Running);
    }
    match maker {
        Maker::Deadlock => {
            let failed = failed(maker.name());
            let heroes = heroes(&app).map_err(&failed)?.into_iter().filter(|hero| characters.contains(&hero.id));
            let codes: Vec<String> = heroes.map(|hero| hero.code).collect();
            if !install::take_out(&deadlock(&app), &codes).map_err(&failed)? {
                app.installer().show_builds(&game, false)?;
            }
        }
        Maker::Source(_) => {
            for (_, path) in maker.worn(&app)?.into_iter().filter(|(worn, _)| characters.contains(worn)) {
                fs::remove_file(&path).map_err(|error| Trouble::failed(path.display(), error))?;
                app.installer().forget_avatar(&game, &path)?;
            }
        }
    }
    characters.iter().try_for_each(|character| maker.note(&app, WORN, character, None))
}

/// Builds an avatar in the place of a character. It waits for [`install_builds`]. `steps` hears the number of each step as it
/// begins.
#[tauri::command(async)]
pub fn build(app: State<App>, game: String, character: String, mut wish: Wish, steps: Channel<usize>) -> Result<()> {
    let maker = Maker::of(&game)?;
    let avatar = crate::library::place(&app, &wish.file)?;
    let note = |wish| {
        let _turn = turn(&app, &game);
        maker.note(&app, WAITING, &character, wish)
    };
    // One that waits is not what the player wants any more.
    note(None)?;
    convert(maker.name(), || maker.build(&app, &avatar, &character, &mut wish, &mut |step| _ = steps.send(step)))?;
    note(Some(wish))
}

/// Puts every avatar that was built into the game. If the game is running, they stay for another try.
#[tauri::command(async)]
pub fn install_builds(app: State<App>, game: String) -> Result<Rivals> {
    let maker = Maker::of(&game)?;
    let _turn = turn(&app, &game);
    let waiting = maker.notes(&app, WAITING);
    if waiting.is_empty() {
        return Ok(Rivals::new());
    }
    if app.is_running(&game) {
        return Err(Trouble::Running);
    }
    let mut rivals = Rivals::new();
    for (character, wish) in waiting {
        let built = maker.built(&app, &character).map_err(failed(maker.name()))?;
        if built.is_file() {
            rivals.insert(character.clone(), maker.install(&app, &built)?);
            let _ = fs::remove_file(&built);
            maker.note(&app, WORN, &character, Some(wish))?;
        }
        maker.note(&app, WAITING, &character, None)?;
    }
    if matches!(maker, Maker::Deadlock) {
        app.installer().show_builds(&game, true)?;
    }
    Ok(rivals)
}

/// Shows all avatars in Deadlock or none of them. They stay built.
#[tauri::command(async)]
pub fn show_builds(app: State<App>, game: String, on: bool) -> Result<()> {
    let _turn = turn(&app, &game);
    app.fresh_installer().show_builds(&game, on)
}

/// Moves an archive of Sona's from among other mods to the recycle bin.
#[tauri::command(async)]
pub fn delete_stray(app: State<App>, file: String) -> Result<()> {
    let _turn = turn(&app, DEADLOCK);
    if app.is_running(DEADLOCK) {
        return Err(Trouble::Running);
    }
    // Only what is certainly ours goes, whatever the page asks for.
    let (_, path) = strays(&app)?.into_iter().find(|(stray, _)| stray.file == file).ok_or(Trouble::Missing)?;
    trash::delete(path).map_err(|error| Trouble::failed(file, error))
}

/// Prepares the removal of Sona from a game: finds the avatars that this program does not know of.
pub fn gather(app: &App, id: &str) -> Result<()> {
    match Maker::of(id) {
        Ok(Maker::Deadlock) => {
            for (stray, path) in strays(app)? {
                trash::delete(path).map_err(|error| Trouble::failed(stray.file, error))?;
            }
            for list in [WORN, WAITING] {
                let _ = fs::remove_file(app.sona.join(id).join(list));
            }
            Ok(())
        }
        Ok(Maker::Source(game)) => own(app, game)?.iter().try_for_each(|file| app.installer().note_avatar(id, file, None)),
        Err(_) => Ok(()),
    }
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
