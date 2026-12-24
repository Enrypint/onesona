//! The module that Garry's Mod loads with `require("sona")`. It knows the player's avatars and turns them into models.
//!
//! All functions take and return text, mostly JSON. They run on the game's thread and never wait.
//!
//! The game has its model compiler only on Windows, so this crate is empty everywhere else.
#![cfg(windows)]

pub mod addon;
pub mod compiler;
pub mod job;
pub mod looks;
mod lua;
pub mod ragdoll;
pub mod skeleton;
pub mod source;

use std::ffi::{CStr, c_int};
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::path::PathBuf;
use std::sync::{Mutex, PoisonError};
use std::time::Instant;

use serde_json::json;
use sona_native::library::{Library, Lookup, RESCAN, Stamp, stamp};
use sona_native::settings::Settings;

use job::{Job, Options, Plan, build_id};
use lua::State;

/// The name of this game in avatars and settings.
const GAME: &str = "garrysmod";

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
}

impl Sona {
    fn start() -> Option<Self> {
        let home = sona_native::default_home()?;
        std::fs::create_dir_all(home.join("avatars")).ok()?;
        let file = home.join("settings.json");
        let (saved, settings) = (stamp(&file), Settings::load(&file));
        let library = Library::open(&home, GAME, settings.max_texture);
        let game = compiler::game_folder()?;
        Some(Self { game, home, settings, saved, looked: Instant::now(), library, revision: 1, job: None })
    }

    fn options(&self) -> Options {
        let options = self.settings.games.get(GAME).and_then(|options| serde_json::from_value(options.clone()).ok());
        Options { height: self.settings.height, ..options.unwrap_or_default() }
    }

    /// Call often. Returns the revision of [`Sona::state`].
    fn tick(&mut self) -> String {
        self.follow_file();
        if self.library.poll() {
            self.revision += 1;
        }
        let plan = Plan { game: self.game.clone(), options: self.options(), max_texture: self.settings.max_texture };
        if let Some(job) = self.job.as_mut().filter(|job| job.is_waiting) {
            match self.library.get(&job.avatar) {
                Lookup::Ready(loaded) => job.start(loaded.clone(), plan),
                Lookup::Loading => {}
                Lookup::Failed(reason) => job.fail(reason),
                Lookup::Missing => job.fail("This avatar is no longer in the avatars folder."),
            }
        }
        self.revision.to_string()
    }

    /// `wanted` is the build that the worn avatar should have. It is null while the avatar loads.
    fn state(&mut self) -> String {
        let options = self.options();
        let worn = Some(&self.settings.avatar).filter(|avatar| !avatar.is_empty()).map(|avatar| self.library.get(avatar));
        let wanted = match worn {
            Some(Lookup::Ready(loaded)) => Some(build_id(loaded, &options, self.settings.max_texture)),
            _ => None,
        };
        json!({
            "folder": self.home.join("avatars"),
            "avatars": self.library.entries,
            "settings": self.settings,
            "options": options,
            "wanted": wanted,
        })
        .to_string()
    }

    /// Changes settings with a JSON merge patch and returns why that failed, or nothing.
    fn set(&mut self, patch: &str) -> String {
        let patch = match serde_json::from_str(patch) {
            Ok(patch) => patch,
            Err(error) => return error.to_string(),
        };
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

    /// Converts an avatar, or finds the finished model, and uploads it to `relay` unless that is empty.
    fn build(&mut self, avatar: &str, relay: &str) -> String {
        self.job = Some(Job::new(avatar, relay, &self.options()));
        String::new()
    }

    fn progress(&mut self) -> String {
        self.job.as_ref().map_or_else(String::new, Job::progress)
    }

    fn cancel(&mut self) -> String {
        self.job.iter_mut().for_each(Job::cancel);
        String::new()
    }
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
    let functions = functions![tick(), state(), set(1), build(1, 2), progress(), cancel()]
        .map(|(name, function)| (CStr::from_bytes_with_nul(name.as_bytes()).expect("ends with zero"), function));
    unsafe { lua::publish(state, c"sona", &functions) };
    0
}

#[unsafe(no_mangle)]
pub extern "C-unwind" fn gmod13_close(_: State) -> c_int {
    SONA.lock().unwrap_or_else(PoisonError::into_inner).take();
    0
}
