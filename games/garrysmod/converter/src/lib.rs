//! The module that Garry's Mod loads with `require("sona")`. It knows the player's avatars and turns them into models.
//!
//! All functions take and return text, mostly JSON. They run on the game's thread and never wait.
//!
//! Every server runs Lua in the games of its players and can call these functions too. So they tell and do only what a server
//! may know and do: no code, no name of the player in a path, and no upload that the player does not want.
//!
//! The game has its model compiler only on Windows, so this crate is empty everywhere else.
#![cfg(windows)]

pub mod addon;
pub mod compiler;
pub mod job;
pub mod looks;
mod lua;
pub mod ragdoll;
pub mod share;
pub mod skeleton;
pub mod source;

use std::ffi::{CStr, c_int};
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::path::{Path, PathBuf};
use std::sync::{Mutex, PoisonError};
use std::time::Instant;

use serde_json::{Value, json};
use sona_native::library::{Entry, Library, Lookup, RESCAN, Stamp, stamp};
use sona_native::settings::Settings;

use job::{Job, Options, Plan, tidy};
use lua::State;
use share::Share;

/// The name of this game in avatars and settings.
const GAME: &str = "garrysmod";
const GONE: &str = "This avatar is no longer in the avatars folder.";
/// The settings that Lua may read and change.
const OPEN: [&str; 8] = ["avatar", "height", "volume", "maxTexture", "showOthers", "online", "toggles", "games"];

static SONA: Mutex<Option<Sona>> = Mutex::new(None);

struct Sona {
    home: PathBuf,
    game: PathBuf,
    settings: Settings,
    /// What the file of the settings was like when they were read, and when that was checked last.
    saved: Option<Stamp>,
    looked: Instant,
    library: Library,
    /// Grows whenever [`Sona::state`] changes.
    revision: u32,
    job: Option<Job>,
    share: Option<Share>,
    is_tidy: bool,
}

impl Sona {
    fn start() -> Option<Self> {
        let home = sona_native::default_home()?;
        std::fs::create_dir_all(home.join("avatars")).ok()?;
        let file = home.join("settings.json");
        let (saved, settings) = (stamp(&file), Settings::load(&file));
        let library = Library::open(&home, GAME, settings.max_texture);
        let game = compiler::game_folder()?;
        let looked = Instant::now();
        Some(Self { game, home, settings, saved, looked, library, revision: 1, job: None, share: None, is_tidy: false })
    }

    fn plan(&self) -> Plan {
        let options = self.settings.games.get(GAME).and_then(|options| serde_json::from_value(options.clone()).ok());
        let options = Options { height: self.settings.height, ..options.unwrap_or_default() };
        Plan { game: self.game.clone(), options, max_texture: self.settings.max_texture }
    }

    /// The id of every avatar and of the build that it should have, or nothing when it cannot be used.
    fn builds(&self) -> Vec<(String, Option<String>)> {
        let plan = self.plan();
        let build = |entry: &Entry| Some(plan.build_id(&entry.id, entry.hash.as_ref()?));
        self.library.entries.iter().map(|entry| (entry.id.clone(), build(entry))).collect()
    }

    /// Call often. Returns the revision of [`Sona::state`].
    fn tick(&mut self) -> String {
        self.follow_file();
        if self.library.poll() {
            self.revision += 1;
            self.tidy();
        }
        if let Some(job) = self.job.as_mut().filter(|job| job.is_waiting()) {
            match self.library.get(&job.avatar) {
                Lookup::Ready(loaded) => job.start(loaded.clone()),
                Lookup::Loading => {}
                Lookup::Failed(reason) => job.fail(reason),
                Lookup::Missing => job.fail(GONE),
            }
            // Avatars are large, and the finished build is all that the game needs.
            if !job.is_waiting() {
                self.library.forget(&job.avatar);
            }
        }
        self.revision.to_string()
    }

    /// Once a session, as soon as the avatars are known. An avatar that cannot be read now may be fine again tomorrow.
    fn tidy(&mut self) {
        let builds: Option<Vec<_>> = self.builds().into_iter().map(|(avatar, build)| Some((avatar, build?))).collect();
        if let Some(mut builds) = builds.filter(|builds| !self.is_tidy && !builds.is_empty()) {
            self.is_tidy = true;
            // Servers can read all builds.
            builds.retain(|(avatar, _)| !self.settings.is_private(avatar) || *avatar == self.settings.avatar);
            tidy(&self.game, &builds);
        }
    }

    /// The relay to use. A server shows a player's model to everybody or to nobody, so what is only for friends goes nowhere.
    fn relay(&self) -> Option<&str> {
        self.settings.relay().filter(|_| !self.settings.friends_only)
    }

    /// Every avatar comes with the `build` that it should have now. `relay` is the one to use, or empty.
    fn state(&mut self) -> String {
        let describe = |(entry, (_, build)): (&Entry, _)| {
            let mut avatar = serde_json::to_value(entry).expect("entries serialise");
            avatar["build"] = json!(build);
            avatar["isPrivate"] = json!(self.settings.is_private(&entry.id));
            avatar
        };
        let avatars: Vec<Value> = self.library.entries.iter().zip(self.builds()).map(describe).collect();
        let mut settings = serde_json::to_value(&self.settings).expect("settings serialise");
        keep_open(&mut settings);
        json!({
            "folder": without_name(&self.home.join("avatars")),
            "avatars": avatars,
            "settings": settings,
            "options": self.plan().options,
            "relay": self.relay().unwrap_or_default().trim_end_matches('/'),
        })
        .to_string()
    }

    /// Changes settings with a JSON merge patch and returns why that failed, or nothing.
    fn set(&mut self, patch: &str) -> String {
        let mut patch = match serde_json::from_str(patch) {
            Ok(patch) => patch,
            Err(error) => return error.to_string(),
        };
        keep_open(&mut patch);
        match self.settings.change(&self.home.join("settings.json"), &patch) {
            Ok(settings) => self.adopt(settings),
            Err(error) => return error,
        }
        String::new()
    }

    /// Takes over what another game or the app has saved.
    fn follow_file(&mut self) {
        if self.looked.elapsed() < RESCAN {
            return;
        }
        self.looked = Instant::now();
        let file = self.home.join("settings.json");
        let saved = stamp(&file);
        if saved != self.saved {
            self.saved = saved;
            Settings::read(&file).into_iter().for_each(|settings| self.adopt(settings));
        }
    }

    fn adopt(&mut self, settings: Settings) {
        if settings == self.settings {
            return;
        }
        if settings.max_texture != self.settings.max_texture {
            self.library = Library::open(&self.home, GAME, settings.max_texture);
        }
        self.settings = settings;
        self.revision += 1;
    }

    /// Converts an avatar.
    fn build(&mut self, avatar: &str) -> String {
        self.cancel();
        let build = self.builds().into_iter().find_map(|(id, build)| build.filter(|_| id == avatar));
        let mut job = Job::new(avatar, build.as_deref().unwrap_or_default(), self.plan());
        if build.is_none() {
            job.fail(GONE);
        }
        self.job = Some(job);
        String::new()
    }

    fn progress(&mut self) -> String {
        self.job.as_ref().map_or_else(String::new, Job::progress)
    }

    fn cancel(&mut self) -> String {
        if let Some(job) = &mut self.job {
            job.cancel();
            self.library.forget(&job.avatar);
        }
        String::new()
    }

    /// Uploads a finished build to `relay`, which the server names.
    fn share(&mut self, build: &str, relay: &str) -> String {
        let is_build = build.len() == 16 && build.bytes().all(|byte| byte.is_ascii_hexdigit());
        let is_private =
            self.settings.private.iter().any(|(avatar, is_private)| *is_private && build.starts_with(&job::family(avatar)));
        // Without this, a server could make the player's computer talk to devices in the same house.
        let is_public = relay.starts_with("https://") || self.relay().map(|own| own.trim_end_matches('/')) == Some(relay);
        if is_build && !is_private && is_public && self.relay().is_some() {
            self.share = Some(Share::start(job::file(&self.game, build), relay, sona_net::secret(&self.home)));
        } else {
            self.share = Some(Share::refused());
        }
        String::new()
    }

    fn shared(&mut self) -> String {
        self.share.as_ref().map_or_else(String::new, Share::progress)
    }
}

/// Leaves only what Lua may read and change.
fn keep_open(settings: &mut Value) {
    if let Some(settings) = settings.as_object_mut() {
        settings.retain(|name, _| OPEN.contains(&name.as_str()));
    }
}

/// A path as Windows also understands it, but without the player's name in it.
fn without_name(path: &Path) -> String {
    let data = std::env::var_os("APPDATA").map(PathBuf::from);
    if let Some(inner) = data.and_then(|data| path.strip_prefix(data).ok().map(Path::to_owned)) {
        return Path::new("%APPDATA%").join(inner).display().to_string();
    }
    // In Proton it is a folder of the Linux around the game.
    let names: Vec<_> = path.iter().map(|name| name.to_string_lossy()).skip_while(|name| name != ".local").collect();
    if names.is_empty() { path.display().to_string() } else { format!("~/{}", names.join("/")) }
}

/// Offers methods of [`Sona`] to Lua. A bug in one must not take the game down, so panics end in an empty answer.
macro_rules! functions {
    ($($name:ident($($number:literal),*)),*) => { [$({
        unsafe extern "C-unwind" fn $name(state: State) -> c_int {
            let mut sona = SONA.lock().unwrap_or_else(PoisonError::into_inner);
            let answer = sona.as_mut().and_then(|sona| {
                catch_unwind(AssertUnwindSafe(|| sona.$name($(&unsafe { lua::argument(state, $number) }),*))).ok()
            });
            unsafe { lua::answer(state, &answer.unwrap_or_default()) }
        }
        (concat!(stringify!($name), "\0"), $name as lua::Function)
    }),*] };
}

/// # Safety
/// Only for the game, which passes its Lua state.
#[unsafe(no_mangle)]
pub unsafe extern "C-unwind" fn gmod13_open(state: State) -> c_int {
    lua::pin();
    *SONA.lock().unwrap_or_else(PoisonError::into_inner) = Sona::start();
    let functions = functions![tick(), state(), set(1), build(1), progress(), cancel(), share(1, 2), shared()]
        .map(|(name, function)| (CStr::from_bytes_with_nul(name.as_bytes()).expect("ends with zero"), function));
    unsafe { lua::publish(state, c"sona", &functions) };
    0
}

#[unsafe(no_mangle)]
pub extern "C-unwind" fn gmod13_close(_: State) -> c_int {
    SONA.lock().unwrap_or_else(PoisonError::into_inner).take();
    0
}
