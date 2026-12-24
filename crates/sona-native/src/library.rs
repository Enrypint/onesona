//! The avatars on this computer. A worker thread watches the folder and loads packages, so games never wait.

use std::collections::{BTreeMap, HashMap, HashSet};
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::mpsc::{Receiver, RecvTimeoutError, Sender, channel};
use std::time::{Duration, SystemTime};

use serde::Serialize;
use sona::{Avatar, Error, Package, Result};

static LOADS: AtomicU64 = AtomicU64::new(1);

pub const RESCAN: Duration = Duration::from_secs(1);
/// Packages of other players are kept this long after they were last downloaded.
const KEEP_SHARED: Duration = Duration::from_secs(30 * 24 * 3600);

#[derive(Clone, Serialize)]
pub struct Entry {
    pub id: String,
    pub name: String,
    pub version: String,
    pub authors: Vec<String>,
    /// Why the avatar cannot be used.
    pub error: Option<String>,
}

pub struct Loaded {
    /// Different for every load, so that a mod can tell a rebuilt avatar from the old one.
    pub number: u64,
    pub avatar: Arc<Avatar>,
    pub package: Arc<[u8]>,
    pub hash: String,
}

pub enum Lookup {
    Ready(Arc<Loaded>),
    Loading,
    Failed(String),
    /// A shared package that has to be downloaded first.
    Missing,
}

/// Avatars are looked up by id when they are the player's own, and by package hash when another player wears them.
pub struct Library {
    pub entries: Vec<Entry>,
    known: HashMap<String, Lookup>,
    requests: Sender<Request>,
    updates: Receiver<Update>,
}

enum Request {
    Load(String),
    Receive { hash: String, bytes: Vec<u8> },
}

enum Update {
    Listed { entries: Vec<Entry>, changed: HashSet<String> },
    Loaded { key: String, result: Lookup },
}

impl Library {
    pub fn open(home: &Path, game: &str, max_texture: u32) -> Self {
        let (requests, inbox) = channel();
        let (outbox, updates) = channel();
        let worker = Worker {
            avatars: home.join("avatars"),
            shared: home.join("shared"),
            game: game.to_owned(),
            max_texture,
            found: BTreeMap::new(),
            outbox,
        };
        std::thread::Builder::new().name("sona-library".into()).spawn(|| worker.run(inbox)).expect("threads are available");
        Self { entries: Vec::new(), known: HashMap::new(), requests, updates }
    }

    /// Takes in what the worker finished. Returns whether anything changed.
    pub fn poll(&mut self) -> bool {
        let mut changed_any = false;
        while let Ok(update) = self.updates.try_recv() {
            changed_any = true;
            match update {
                Update::Listed { entries, changed } => {
                    self.entries = entries;
                    // A rebuilt avatar stays in use until its new version is ready.
                    for id in changed.into_iter().filter(|id| self.known.contains_key(id)) {
                        self.request(Request::Load(id));
                    }
                }
                Update::Loaded { key, result } => {
                    self.known.insert(key, result);
                }
            }
        }
        changed_any
    }

    /// Finds an avatar and starts loading it on first use.
    pub fn get(&mut self, key: &str) -> &Lookup {
        if !self.known.contains_key(key) {
            self.request(Request::Load(key.to_owned()));
            self.known.insert(key.to_owned(), Lookup::Loading);
        }
        &self.known[key]
    }

    /// Stores a downloaded package and loads it.
    pub fn receive(&mut self, hash: String, bytes: Vec<u8>) {
        self.known.insert(hash.clone(), Lookup::Loading);
        self.request(Request::Receive { hash, bytes });
    }

    pub fn expect_download(&mut self, hash: String) {
        self.known.insert(hash, Lookup::Loading);
    }

    pub fn fail(&mut self, hash: String, reason: String) {
        self.known.insert(hash, Lookup::Failed(reason));
    }

    fn request(&self, request: Request) {
        // The worker only stops when the library is dropped.
        let _ = self.requests.send(request);
    }
}

struct Worker {
    avatars: PathBuf,
    shared: PathBuf,
    game: String,
    max_texture: u32,
    found: BTreeMap<PathBuf, (Stamp, Entry)>,
    outbox: Sender<Update>,
}

/// Newest change and total size of a package; either one differs after a rebuild.
pub type Stamp = (SystemTime, u64);

impl Worker {
    fn run(mut self, inbox: Receiver<Request>) {
        let _ = std::fs::create_dir_all(&self.shared);
        self.forget_old_packages();
        self.scan();
        loop {
            let sent = match inbox.recv_timeout(RESCAN) {
                Ok(Request::Load(key)) => {
                    let result = self.load(&key);
                    self.outbox.send(Update::Loaded { key, result })
                }
                Ok(Request::Receive { hash, bytes }) => {
                    let result = self.prepare(bytes.clone()).map_or_else(|e| Lookup::Failed(e.to_string()), Lookup::Ready);
                    if matches!(result, Lookup::Ready(_)) {
                        let _ = std::fs::write(self.shared_file(&hash), bytes);
                    }
                    self.outbox.send(Update::Loaded { key: hash, result })
                }
                Err(RecvTimeoutError::Timeout) => {
                    self.scan();
                    continue;
                }
                Err(RecvTimeoutError::Disconnected) => return,
            };
            if sent.is_err() {
                return;
            }
        }
    }

    fn scan(&mut self) {
        let mut found = BTreeMap::new();
        let mut changed = HashSet::new();
        for file in std::fs::read_dir(&self.avatars).into_iter().flatten().flatten() {
            let path = file.path();
            let is_package = path.extension().is_some_and(|extension| extension == "sona") || path.join("sona.json").is_file();
            let Some(stamp) = is_package.then(|| stamp(&path)).flatten() else { continue };
            let entry = match self.found.get(&path) {
                Some((known, entry)) if *known == stamp => entry.clone(),
                _ => {
                    let entry = self.describe(&path);
                    changed.insert(entry.id.clone());
                    entry
                }
            };
            found.insert(path, (stamp, entry));
        }
        if !changed.is_empty() || found.len() != self.found.len() {
            let entries = found.values().map(|(_, entry)| entry.clone()).collect();
            let _ = self.outbox.send(Update::Listed { entries, changed });
        }
        self.found = found;
    }

    fn describe(&self, path: &Path) -> Entry {
        match safely(|| read(path)?.manifest(&self.game)) {
            Ok(manifest) => {
                Entry { id: manifest.id, name: manifest.name, version: manifest.version, authors: manifest.authors, error: None }
            }
            Err(error) => {
                let name = path.file_stem().unwrap_or_default().to_string_lossy().into_owned();
                Entry { id: name.clone(), name, version: String::new(), authors: Vec::new(), error: Some(error.to_string()) }
            }
        }
    }

    fn load(&self, key: &str) -> Lookup {
        let own = self.found.iter().find(|(_, (_, entry))| entry.id == key).map(|(path, _)| path);
        let shared = self.shared_file(key);
        let bytes = match own {
            Some(path) if path.is_dir() => read(path).and_then(|package| package.zip()),
            Some(path) => std::fs::read(path).map_err(Into::into),
            None if shared.is_file() => std::fs::read(&shared).map_err(Into::into),
            None => return Lookup::Missing,
        };
        bytes.and_then(|bytes| self.prepare(bytes)).map_or_else(|error| Lookup::Failed(error.to_string()), Lookup::Ready)
    }

    fn prepare(&self, bytes: Vec<u8>) -> Result<Arc<Loaded>> {
        let avatar = safely(|| Avatar::load(&Package::unzip(&bytes)?, &self.game, self.max_texture))?;
        let hash = blake3::hash(&bytes).to_hex().to_string();
        let number = LOADS.fetch_add(1, Ordering::Relaxed);
        Ok(Arc::new(Loaded { number, avatar: Arc::new(avatar), package: bytes.into(), hash }))
    }

    fn shared_file(&self, hash: &str) -> PathBuf {
        self.shared.join(format!("{hash}.sona"))
    }

    fn forget_old_packages(&self) {
        for file in std::fs::read_dir(&self.shared).into_iter().flatten().flatten() {
            let age = file.metadata().and_then(|metadata| metadata.modified()).ok().and_then(|time| time.elapsed().ok());
            if age.is_some_and(|age| age > KEEP_SHARED) {
                let _ = std::fs::remove_file(file.path());
            }
        }
    }
}

/// Avatars come from strangers. One that finds a bug in the engine must not keep all others from loading.
fn safely<T>(load: impl FnOnce() -> Result<T>) -> Result<T> {
    catch_unwind(AssertUnwindSafe(load)).unwrap_or(Err(Error::Model("this avatar cannot be read")))
}

fn read(path: &Path) -> Result<Package> {
    if path.is_dir() { Package::read_folder(path) } else { Package::unzip(&std::fs::read(path)?) }
}

pub fn stamp(path: &Path) -> Option<Stamp> {
    let metadata = path.metadata().ok()?;
    let own = (metadata.modified().ok()?, if metadata.is_file() { metadata.len() } else { 0 });
    let inside = metadata.is_dir().then(|| std::fs::read_dir(path)).and_then(std::io::Result::ok).into_iter().flatten().flatten();
    Some(inside.filter_map(|file| stamp(&file.path())).fold(own, |all, file| (all.0.max(file.0), all.1 + file.1)))
}
