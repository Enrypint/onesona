//! Converts one avatar on a thread of its own, step by step, and offers the result to other players.

use std::collections::BTreeMap;
use std::fs;
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, PoisonError};

use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use sona::HumanBone;
use sona::model::Alpha;
use sona::protocol::MAX_PACKAGE_BYTES;
use sona_native::library::Loaded;
use sona_native::settings::Height;
use sona_source::body::{Arms, Body, Slim};
use sona_source::skeleton::fit;
use sona_source::{smd, textures};

use crate::ragdoll::Solid;
use crate::source::{Kind, script, write_body};
use crate::{addon, compiler, looks, skeleton};

/// The engine keeps one of its 256 bones for itself.
const MAX_BONES: usize = 255;
/// Part of every build's id. Raise it when the converter changes what it writes.
const REVISION: u32 = 1;
/// Room for paths and sizes in the archive.
const ARCHIVE_HEADER: usize = 64 << 10;

/// What the player can choose for this game. Every combination is a build of its own.
#[derive(Clone, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct Options {
    /// Comes from the settings that all games share.
    pub height: Height,
    /// Keeps the avatar's own proportions instead of stretching it onto the game's skeleton.
    pub own_proportions: bool,
    pub springs: bool,
    pub hands: bool,
    pub npcs: bool,
    /// Lets blood and bullet marks stick to the avatar.
    pub decals: bool,
}

impl Default for Options {
    fn default() -> Self {
        Self { height: Height::Own, own_proportions: true, springs: true, hands: true, npcs: true, decals: true }
    }
}

/// Everything about a build but the avatar.
#[derive(Clone)]
pub struct Plan {
    /// The folder with `bin` and `garrysmod`.
    pub game: PathBuf,
    pub options: Options,
    pub max_texture: u32,
}

/// Why a conversion ended early.
#[derive(Debug)]
pub enum Stop {
    Cancelled,
    Failed(String),
}

impl<E: std::fmt::Display> From<E> for Stop {
    fn from(error: E) -> Self {
        Stop::Failed(error.to_string())
    }
}

/// A conversion that the player watches. It begins with [`Job::start`], once the avatar is loaded.
pub struct Job {
    pub avatar: String,
    relay: String,
    pub is_waiting: bool,
    watch: Arc<Watch>,
}

/// What the thread and the player tell each other.
pub struct Watch {
    /// Steps in order. The addon has a text for each.
    steps: Vec<&'static str>,
    progress: Mutex<Value>,
    cancelled: AtomicBool,
}

impl Job {
    pub fn new(avatar: &str, relay: &str, options: &Options) -> Self {
        let steps = [
            ("read", true),
            ("fit", true),
            (Kind::Player.name(), true),
            (Kind::Arms.name(), options.hands),
            (Kind::Friend.name(), options.npcs),
            (Kind::Foe.name(), options.npcs),
            ("textures", true),
            ("pack", true),
            ("share", !relay.is_empty()),
        ];
        let steps = steps.into_iter().filter(|(_, is_needed)| *is_needed).map(|(step, _)| step).collect();
        let watch = Arc::new(Watch { steps, progress: Mutex::default(), cancelled: AtomicBool::new(false) });
        watch.show("read");
        Self { avatar: avatar.to_owned(), relay: relay.to_owned(), is_waiting: true, watch }
    }

    /// JSON with a `state`: working, done, failed or cancelled.
    pub fn progress(&self) -> String {
        self.watch.progress.lock().unwrap_or_else(PoisonError::into_inner).to_string()
    }

    pub fn fail(&mut self, error: &str) {
        self.is_waiting = false;
        self.watch.set(json!({ "state": "failed", "error": error }));
    }

    pub fn cancel(&mut self) {
        self.watch.cancelled.store(true, Ordering::Relaxed);
        if std::mem::take(&mut self.is_waiting) {
            self.watch.set(json!({ "state": "cancelled" }));
        }
    }

    pub fn start(&mut self, loaded: Arc<Loaded>, plan: Plan) {
        self.is_waiting = false;
        let (watch, relay) = (self.watch.clone(), self.relay.clone());
        let work = move || {
            // The game must survive a bug in here.
            let result = catch_unwind(AssertUnwindSafe(|| run(&loaded, &plan, &relay, &watch)));
            watch.set(match result.unwrap_or_else(|_| Err("The converter crashed on this avatar.".into())) {
                Ok(done) => done,
                Err(Stop::Cancelled) => json!({ "state": "cancelled" }),
                Err(Stop::Failed(error)) => json!({ "state": "failed", "error": error }),
            });
        };
        if let Err(error) = std::thread::Builder::new().name("sona-converter".into()).spawn(work) {
            self.fail(&error.to_string());
        }
    }
}

impl Drop for Job {
    fn drop(&mut self) {
        self.cancel();
    }
}

impl Watch {
    fn set(&self, progress: Value) {
        *self.progress.lock().unwrap_or_else(PoisonError::into_inner) = progress;
    }

    fn show(&self, step: &str) {
        let number = self.steps.iter().position(|known| *known == step).map_or(1, |position| position + 1);
        self.set(json!({ "state": "working", "step": step, "number": number, "steps": self.steps.len() }));
    }

    pub fn check(&self) -> Result<(), Stop> {
        if self.cancelled.load(Ordering::Relaxed) { Err(Stop::Cancelled) } else { Ok(()) }
    }

    fn enter(&self, step: &str) -> Result<(), Stop> {
        self.show(step);
        self.check()
    }
}

/// Names a build after everything that goes into it. Builds of one avatar share the first six letters.
pub fn build_id(loaded: &Loaded, options: &Options, max_texture: u32) -> String {
    let avatar = blake3::hash(loaded.avatar.manifest.id.as_bytes()).to_hex();
    let options = serde_json::to_string(options).expect("options serialise");
    let content = blake3::hash(format!("{} {options} {max_texture} {REVISION}", loaded.hash).as_bytes()).to_hex();
    format!("{}{}", &avatar[..6], &content[..10])
}

fn run(loaded: &Loaded, plan: &Plan, relay: &str, watch: &Watch) -> Result<Value, Stop> {
    let id = build_id(loaded, &plan.options, plan.max_texture);
    let builds = plan.game.join("garrysmod/data/sona/built");
    let file = builds.join(&id).with_extension("gma");
    if !file.is_file() {
        let archive = convert(loaded, plan, &id, watch)?;
        fs::create_dir_all(&builds)?;
        // Older builds of this avatar. The game keeps those it has mounted open until it closes.
        for old in fs::read_dir(&builds)?.flatten().filter(|old| old.file_name().to_string_lossy().starts_with(&id[..6])) {
            let _ = fs::remove_file(old.path());
        }
        let draft = file.with_extension("tmp");
        fs::write(&draft, &archive)?;
        fs::rename(draft, &file)?;
    }
    let archive = fs::read(&file)?;
    let mut done = json!({ "state": "done", "build": id, "size": archive.len() });
    if !relay.is_empty() {
        watch.enter("share")?;
        match sona_net::upload(relay, &archive) {
            Ok(hash) => done["hash"] = hash.into(),
            Err(error) => done["shareError"] = error.into(),
        }
    }
    Ok(done)
}

/// Writes the sources of all models, compiles them and packs everything into one archive.
fn convert(loaded: &Loaded, plan: &Plan, id: &str, watch: &Watch) -> Result<Vec<u8>, Stop> {
    watch.enter("fit")?;
    let folder = plan.game.join("garrysmod/data/sona/work");
    let (body, kinds) = write_sources(loaded, &plan.options, id, &folder)?;
    let mut files = BTreeMap::new();
    for &kind in &kinds {
        watch.enter(kind.name())?;
        files.extend(compiler::compile(&plan.game, &folder, id, kind, watch)?);
    }
    watch.enter("textures")?;
    let models = files.values().map(Vec::len).sum();
    files.extend(write_assets(loaded, plan, id, &body, &kinds, models));
    watch.enter("pack")?;
    let _ = fs::remove_dir_all(&folder);
    Ok(addon::pack(&loaded.avatar.manifest.name, &files))
}

/// Writes what the compiler reads into `folder` and returns the models to compile.
pub fn write_sources(loaded: &Loaded, options: &Options, id: &str, folder: &Path) -> Result<(Body, Vec<Kind>), Stop> {
    let avatar = &*loaded.avatar;
    let game = skeleton::reference();
    let fitted = fit(&loaded.avatar, &game, options.height, options.own_proportions);
    let body = Body::new(avatar, &fitted, if options.springs { MAX_BONES } else { 0 })?;
    let solids = Solid::all(avatar, &body);
    let blends = avatar.model.materials.iter().any(|material| material.alpha == Alpha::Blend);
    let arms = Arms::new(&body, &game, &skeleton::arms(&game), game.find(HumanBone::UpperChest), &Slim::SLEEVES);

    let mut kinds = vec![Kind::Player];
    kinds.extend((options.hands && !arms.pieces.is_empty()).then_some(Kind::Arms));
    kinds.extend(options.npcs.then_some([Kind::Friend, Kind::Foe]).into_iter().flatten());
    let _ = fs::remove_dir_all(folder);
    fs::create_dir_all(folder)?;
    write_body(folder, &body, &solids)?;
    smd::write_arms(folder, &body, &arms)?;
    for &kind in &kinds {
        fs::write(folder.join(kind.name()).with_extension("qc"), script(kind, id, &body, &solids, &arms, blends))?;
    }
    Ok((body, kinds))
}

/// Materials, textures, sounds and the description of all looks, small enough to share next to `models` bytes of models.
pub fn write_assets(
    loaded: &Loaded,
    plan: &Plan,
    id: &str,
    body: &Body,
    kinds: &[Kind],
    models: usize,
) -> BTreeMap<String, Vec<u8>> {
    let avatar = &loaded.avatar;
    let sounds =
        avatar.sounds.iter().map(|(path, sound)| (format!("sound/sona/{id}/{}", looks::sound_name(path)), sound.to_vec()));
    let mut files: BTreeMap<String, Vec<u8>> = sounds.collect();
    let description = looks::describe(avatar, body, kinds.contains(&Kind::Arms), kinds.contains(&Kind::Friend));
    files.insert(format!("data_static/sona/{id}.json"), description.to_string().into_bytes());

    let mut slots: Vec<(String, usize)> = body.slots.iter().map(|slot| (slot.name(), slot.material)).collect();
    // A look can put on materials that no part starts with.
    slots.extend((0..avatar.model.materials.len()).map(|material| (format!("m{material}"), material)));
    let used = models + ARCHIVE_HEADER + files.values().map(Vec::len).sum::<usize>();
    let budget = MAX_PACKAGE_BYTES.saturating_sub(used);
    let folder = format!("models/sona/{id}");
    files.extend(textures::write(&avatar.model, &folder, &slots, plan.options.decals, plan.max_texture, budget));
    files
}
