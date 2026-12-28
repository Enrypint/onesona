//! Installs, updates and removes. An installation either happens completely or not at all.

use std::fs;
use std::path::{Path, PathBuf};

use indexmap::IndexMap;
use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};

use crate::archive::unpack;
use crate::change::{Change, Wanted, merge, shorten};
use crate::computer::{Computer, Store, is, within};
use crate::download::fetch;
use crate::game::{Game, Line, Loader, Pack, Text, loaders};
use crate::permission;
use crate::record::{Part, Placed, Record, hash, hash_of, remove, remove_empty, write};
use crate::version;
use crate::{At, Result, Trouble, text};

/// The settings of the player in a Windows of Proton, and the part of them about libraries.
const REGISTRY: &str = "user.reg";
const RULES: &str = r"[Software\\Wine\\DllOverrides]";

/// The version of this program.
pub const VERSION: &str = env!("CARGO_PKG_VERSION");

#[derive(Clone)]
pub struct Installer {
    pub pack: Pack,
    pub computer: Computer,
    /// Folders that the player named, by game.
    pub named: IndexMap<String, PathBuf>,
    pub loaders: IndexMap<String, Loader>,
}

/// What the window shows about one game.
#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Status {
    pub id: String,
    pub name: String,
    pub folder: Option<PathBuf>,
    pub store: Option<Store>,
    pub state: State,
    /// What the player has to do before the mod can go in.
    pub need: Option<Need>,
    pub loaders: Vec<LoaderStatus>,
    pub is_running: bool,
    pub is_writable: bool,
    /// Whether this program got the player the right to write into the folder.
    pub was_allowed: bool,
    /// Files of somebody else that an installation would replace.
    pub foreign: Vec<String>,
    /// The version of the game, when it is older than the one the mod was made for, and that one.
    pub too_old: Option<(String, String)>,
    /// Settings that the mod wrote, which the player can keep.
    pub leaves: Vec<String>,
    pub builds: bool,
    /// Nothing has to be installed here. Avatars that were built for the game are all there is.
    pub only_builds: bool,
    /// The player switched these avatars off.
    pub is_off: bool,
    /// See [`Game::options`].
    pub options: Map<String, Value>,
    pub open: Text,
    pub note: Option<Text>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum State {
    /// The game is not on this computer, or nobody knows where.
    NotFound,
    /// The game has no Sona.
    Without,
    Ready,
    /// There is a newer version in this program.
    Old,
    /// Something is missing or was changed since, often by an update of the game.
    Broken,
}

/// Why a mod cannot go into a game on Linux.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum Need {
    /// The avatars are built by programs for Windows.
    Windows,
    /// The version for Linux is there, and the mod is for the one for Windows.
    Proton,
    /// The version for Windows is there, and the mod is for the one for Linux.
    NoProton,
    /// The game has never run, so Proton has no Windows for it yet.
    Start,
    /// Nobody knows where the game has its Windows, because Steam does not run it, or a Steam in a sandbox does.
    Steam,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct LoaderStatus {
    pub name: String,
    pub version: String,
    pub page: String,
    pub state: LoaderState,
    /// The version that is there.
    pub found: Option<String>,
    /// How many bytes an installation downloads.
    pub size: u64,
    /// Other mods that need the loader, so that it stays on removal.
    pub shared_with: Vec<String>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum LoaderState {
    Missing,
    Ready,
    /// The files are there, but the game does not start them.
    Unplugged,
    TooOld,
}

/// What the player said yes to.
#[derive(Clone, Copy, Debug, Default, Deserialize)]
pub struct Consent {
    /// Replace files of somebody else. They are kept and come back on removal.
    pub replace: bool,
}

#[derive(Clone, Debug, Serialize)]
#[serde(tag = "kind", rename_all = "camelCase")]
pub enum Step {
    Download { name: String, done: u64, size: u64 },
    Unpack { name: String, done: u64, size: u64 },
    Write,
}

/// What stayed behind after removing.
#[derive(Debug, Default, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Takeout {
    /// Files that somebody changed since.
    pub changed: Vec<String>,
    /// Mods for which the loader stays.
    pub shared_with: Vec<String>,
}

impl Installer {
    pub fn new(pack: Pack, computer: Computer, named: IndexMap<String, PathBuf>) -> Self {
        Self { pack, computer, named, loaders: loaders() }
    }

    fn records(&self) -> PathBuf {
        self.computer.sona.join("installed")
    }

    fn record_file(&self, game: &Game) -> PathBuf {
        self.records().join(format!("{}.json", game.id))
    }

    fn downloads(&self) -> PathBuf {
        self.computer.sona.join("downloads")
    }

    fn loaders(&self, game: &Game) -> impl Iterator<Item = &Loader> {
        game.loaders.iter().map(|id| self.loaders.get(id).expect("install.json is tested"))
    }

    /// The game's folder. A game that has a record stays where it is.
    fn folder(&self, game: &Game, record: Option<&Record>) -> Option<(PathBuf, Store)> {
        let recorded = record.and_then(|record| within(game, &record.folder)).map(|folder| (folder, Store::Named));
        let found = self.computer.find(game, self.named.get(&game.id).map(PathBuf::as_path));
        match (recorded, found) {
            (Some((folder, _)), Some((same, store))) if folder == same => Some((folder, store)),
            (Some(recorded), _) => Some(recorded),
            (None, found) => found,
        }
    }

    /// Checks a folder that the player names and remembers it.
    pub fn name(&mut self, id: &str, folder: &Path) -> Result<()> {
        let folder = within(self.pack.game(id)?, folder).ok_or(Trouble::WrongFolder)?;
        self.named.insert(id.to_owned(), folder);
        Ok(())
    }

    /// Undoes installations that were cut off, for example because the computer went off. If that fails, because the game
    /// has its files open, it happens before the next change to the game.
    pub fn recover(&self) {
        for game in &self.pack.games {
            let _ = self.record(game);
        }
        // What was downloaded for the last installations is not needed any more.
        let _ = fs::remove_dir_all(self.downloads());
    }

    /// The record of a game, after an installation that was cut off is undone.
    fn record(&self, game: &Game) -> Result<Option<Record>> {
        let file = self.record_file(game);
        match Record::load(&file)? {
            Some(record) if !record.finished => {
                let before = record.undo()?;
                self.settle(&file, before.clone())?;
                Ok(before)
            }
            record => Ok(record),
        }
    }

    /// Saves what is true now and forgets the copies that no record needs.
    fn settle(&self, file: &Path, record: Option<Record>) -> Result<()> {
        match &record {
            Some(record) => record.save(file)?,
            None => remove(file)?,
        }
        let copies = file.with_extension("");
        let files = record.iter().flat_map(|record| &record.files);
        let needed: Vec<&PathBuf> = files.filter_map(|file| file.lent.as_ref()).collect();
        for copy in fs::read_dir(&copies).into_iter().flatten().flatten().map(|entry| entry.path()) {
            if !needed.contains(&&copy) {
                remove(&copy)?;
            }
        }
        remove_empty(&[copies]);
        Ok(())
    }

    pub fn status(&self) -> Result<Vec<Status>> {
        let statuses = self.pack.games.iter().map(|game| self.status_of(game));
        // Nobody has to look for a game in which nothing works.
        let is_of_use = |status: &Status| status.folder.is_some() || status.need.is_none();
        statuses.filter(|status| status.as_ref().map_or(true, is_of_use)).collect()
    }

    fn need(&self, game: &Game, folder: Option<&Path>) -> Option<Need> {
        if !self.computer.is_linux {
            return None;
        }
        if game.only_windows {
            return Some(Need::Windows);
        }
        let folder = folder?;
        if !is(game, folder) {
            return Some(if game.is_for_windows() { Need::Proton } else { Need::NoProton });
        }
        if self.loaders(game).all(|loader| loader.poses_as.is_none()) {
            return None;
        }
        match self.computer.windows_of(folder) {
            None => Some(Need::Steam),
            Some(windows) => (!windows.join(REGISTRY).is_file()).then_some(Need::Start),
        }
    }

    /// The line that lets a loader into the Windows of Proton. A game starts the loader because it has the name of a library of
    /// Windows, and Proton prefers its own library to the one in the game's folder.
    fn rule(&self, loader: &Loader, folder: &Path) -> Option<Line> {
        let library = loader.poses_as.as_ref().filter(|_| self.computer.is_linux)?;
        let registry = self.computer.windows_of(folder)?.join(REGISTRY);
        let text = text::letters(&fs::read(&registry).ok()?);
        // A number follows the name of the section.
        let section = text.lines().find(|line| line.split(' ').next() == Some(RULES)).unwrap_or(RULES);
        Some(Line {
            file: registry.to_string_lossy().into_owned(),
            text: format!("\"{library}\"=\"native,builtin\""),
            below: Some(section.to_owned()),
            ..Line::default()
        })
    }

    pub fn status_of(&self, game: &Game) -> Result<Status> {
        let record = Record::load(&self.record_file(game))?;
        let place = self.folder(game, record.as_ref());
        let mut status = Status {
            id: game.id.clone(),
            name: game.name.clone(),
            folder: None,
            store: None,
            state: State::NotFound,
            need: self.need(game, place.as_ref().map(|(folder, _)| folder.as_path())),
            loaders: Vec::new(),
            is_running: self.computer.runs(game),
            is_writable: true,
            was_allowed: record.as_ref().is_some_and(|record| record.permission),
            foreign: Vec::new(),
            too_old: None,
            leaves: Vec::new(),
            builds: game.builds,
            only_builds: false,
            is_off: record.as_ref().is_some_and(|record| record.off),
            options: game.options.clone(),
            open: game.open.clone(),
            note: game.note.clone(),
        };
        let Some((folder, store)) = place else { return Ok(status) };
        if status.need.is_some() {
            (status.folder, status.store, status.state) = (Some(folder), Some(store), State::Without);
            return Ok(status);
        }

        let base = self.base(game, &folder);
        status.leaves = game.leaves.iter().flat_map(|leaf| matches(&base, leaf)).map(|path| shorten(&path, &base)).collect();
        let loaders = self.loaders(game).map(|loader| self.status_of_loader(game, loader, &folder, record.as_ref()));
        status.loaders = loaders.collect::<Result<_>>()?;
        status.is_writable = permission::may_write(&folder);
        status.too_old = game.version.as_ref().and_then(|wanted| {
            let found = version::of_unity(&folder.join(&wanted.file))?;
            (!version::is_at_least(&found, &wanted.made_for)).then(|| (found, wanted.made_for.clone()))
        });

        let files = self.mod_files(game, &base)?;
        status.only_builds = game.builds && files.is_empty() && game.loaders.is_empty();
        let mut counts = Counts::default();
        for wanted in files {
            let now = hash_of(&wanted.path)?;
            let ours = record.as_ref().and_then(|record| record.file(&wanted.path));
            match now {
                Some(now) if now == hash(&wanted.bytes) => counts.right += 1,
                Some(now) if ours.is_some_and(|ours| ours.hash == now) => counts.old += 1,
                Some(_) => {
                    counts.old += 1;
                    status.foreign.push(shorten(&wanted.path, &base));
                }
                None if ours.is_some() => counts.lost += 1,
                None => counts.missing += 1,
            }
        }
        if let Some(line) = &game.line {
            let is_there = has_line(&folder, line);
            let was_there = record.as_ref().is_some_and(|record| record.lines.iter().any(|placed| placed.part == Part::Mod));
            *match (is_there, was_there) {
                (true, _) => &mut counts.right,
                (false, true) => &mut counts.lost,
                (false, false) => &mut counts.missing,
            } += 1;
        }
        let is_by_newer = record.as_ref().is_some_and(|record| version::is_newer(&record.version, VERSION));
        status.state = match counts {
            // An older program leaves the mod alone.
            Counts { old: 1.., lost: 0, .. } if is_by_newer && status.foreign.is_empty() => State::Ready,
            Counts { right: 0, old: 0, lost: 0, .. } => State::Without,
            Counts { lost: 1.., .. } => State::Broken,
            Counts { old: 1.., .. } => State::Old,
            // A new version can bring files that the last one did not have.
            Counts { missing: 1.., .. } => {
                if record.is_some() {
                    State::Old
                } else {
                    State::Broken
                }
            }
            _ => State::Ready,
        };
        if status.only_builds {
            let noted = || record.iter().flat_map(|record| &record.files).any(|file| file.path.exists());
            let made = || game.made.iter().any(|pattern| !matches(&base, pattern).is_empty());
            let is_there = if game.made.is_empty() { noted() } else { made() };
            // An update of the game takes our line out.
            let is_seen = game.line.is_none() || counts.right > 0 || status.is_off;
            status.state = match (is_there, is_seen) {
                (false, _) => State::Without,
                (true, false) => State::Broken,
                (true, true) => State::Ready,
            };
        }
        let is_cut_off = record.is_some_and(|record| !record.finished);
        let lacks_loader = status.loaders.iter().any(|loader| loader.state != LoaderState::Ready);
        if is_cut_off || status.state == State::Ready && lacks_loader {
            status.state = State::Broken;
        }
        (status.folder, status.store) = (Some(folder), Some(store));
        Ok(status)
    }

    fn status_of_loader(&self, game: &Game, loader: &Loader, folder: &Path, record: Option<&Record>) -> Result<LoaderStatus> {
        let places = self.places(game, folder, &loader.proof);
        let (proof, found) = places
            .iter()
            .map(|place| proof_in(loader, place))
            .find(|(proof, _)| proof.is_none())
            .unwrap_or_else(|| proof_in(loader, folder));
        let is_old = || is_too_old(loader, found.as_deref());
        let is_plugged = || loader.line.iter().chain(&self.rule(loader, folder)).all(|line| has_line(folder, line));
        // Files that the loader itself rewrites do not count.
        let rewritten: Vec<PathBuf> = loader.leaves.iter().flat_map(|leaf| matches(folder, leaf)).collect();
        let ours = record.iter().flat_map(|record| &record.files).filter(|file| file.part == Part::Loader);
        let is_whole = ours.filter(|file| !rewritten.contains(&file.path)).all(|file| file.path.exists());
        let state = match proof {
            None => LoaderState::Missing,
            Some(_) if !is_whole => LoaderState::Missing,
            Some(_) if is_old() => LoaderState::TooOld,
            Some(_) if !is_plugged() => LoaderState::Unplugged,
            Some(_) => LoaderState::Ready,
        };
        let size = match state {
            LoaderState::Missing | LoaderState::TooOld => loader.files.iter().map(|file| file.size).sum(),
            LoaderState::Ready | LoaderState::Unplugged => 0,
        };
        Ok(LoaderStatus {
            name: loader.name.clone(),
            version: loader.version.clone(),
            page: loader.page.clone(),
            state,
            found,
            size,
            shared_with: self.other_mods(game, loader, folder, record)?,
        })
    }

    /// The names of mods other than ours in the loader's folders.
    fn other_mods(&self, game: &Game, loader: &Loader, folder: &Path, record: Option<&Record>) -> Result<Vec<String>> {
        let mut ours: Vec<PathBuf> = self.mod_files(game, &self.base(game, folder))?.into_iter().map(|file| file.path).collect();
        ours.extend(record.iter().flat_map(|record| &record.files).map(|file| file.path.clone()));
        let folders =
            loader.mods.iter().flat_map(|mods| self.places(game, folder, mods).into_iter().map(move |place| place.join(mods)));
        let entries = folders.flat_map(|mods| fs::read_dir(mods).into_iter().flatten().flatten());
        let others = entries.map(|entry| entry.path()).filter(|path| !ours.iter().any(|own| own.starts_with(path)));
        Ok(others.filter(|path| path.is_file() || !is_bare(path)).map(|path| shorten(&path, folder)).collect())
    }

    /// Where the mod goes: the game's folder, or one in the player's files.
    fn base(&self, game: &Game, folder: &Path) -> PathBuf {
        game.to.as_ref().map_or_else(|| folder.to_owned(), |to| self.computer.expand(to))
    }

    /// The folder to which a path of the game is relative, and those in which a launcher runs the game, if they have it too.
    fn places(&self, game: &Game, folder: &Path, path: &str) -> Vec<PathBuf> {
        let mut places = vec![folder.to_owned()];
        if let Some(apart) = game.apart.as_ref().filter(|apart| apart.has(path)) {
            let name = |path: &Path| path.file_name().map(|name| name.to_string_lossy().into_owned());
            let mut versions: Vec<String> = matches(folder, &apart.versions).iter().filter_map(|version| name(version)).collect();
            if versions.is_empty() {
                let writes = self.loaders(game).flat_map(|loader| &loader.writes);
                versions.extend(writes.filter_map(|written| name(Path::new(&written.path).parent()?)));
            }
            places.extend(apart.folders(&self.computer, folder, &versions));
        }
        places
    }

    pub(crate) fn mod_files(&self, game: &Game, base: &Path) -> Result<Vec<Wanted>> {
        let mut files = Vec::new();
        for (path, bytes) in self.pack.files(game)? {
            if let Some(copies) = game.copies.as_ref().filter(|copies| copies.files.contains(&path)) {
                let name = path.rsplit('/').next().unwrap_or(&path);
                let places = matches(base, &copies.beside).into_iter().map(|file| file.with_file_name(name));
                let more = places.filter(|place| *place != base.join(&path));
                files.extend(more.map(|path| Wanted { path, bytes: bytes.clone(), part: Part::Mod }));
            }
            let places = self.places(game, base, &path);
            files.extend(places.iter().map(|place| Wanted { path: place.join(&path), bytes: bytes.clone(), part: Part::Mod }));
        }
        Ok(files)
    }

    pub fn install(&self, id: &str, consent: Consent, tell: &mut dyn FnMut(Step) -> bool) -> Result<()> {
        let game = self.pack.game(id)?;
        if self.computer.runs(game) {
            return Err(Trouble::Running);
        }
        let file = self.record_file(game);
        let old = self.record(game)?;
        let (folder, _) = self.folder(game, old.as_ref()).ok_or(Trouble::Missing)?;
        if let Some(need) = self.need(game, Some(&folder)) {
            return Err(Trouble::Needs { need });
        }

        // Everything that is needed is here before anything changes.
        let mut wanted = Vec::new();
        for loader in self.loaders(game) {
            let state = self.status_of_loader(game, loader, &folder, old.as_ref())?.state;
            if matches!(state, LoaderState::Missing | LoaderState::TooOld) {
                let places = self.places(game, &folder, &loader.proof);
                for place in places.iter().filter(|place| places.len() == 1 || proof_in(loader, place).0.is_none()) {
                    wanted.extend(self.loader_files(loader, place, tell)?);
                }
            }
        }
        let base = self.base(game, &folder);
        wanted.extend(self.mod_files(game, &base)?);
        if !tell(Step::Write) {
            return Err(Trouble::Cancelled);
        }

        let mut lines: Vec<(Line, Part)> = game.line.iter().map(|line| (line.clone(), Part::Mod)).collect();
        let of_loaders = self.loaders(game).flat_map(|loader| loader.line.clone().into_iter().chain(self.rule(loader, &folder)));
        lines.extend(of_loaders.map(|line| (line, Part::Loader)));

        let mut change = Change::plan(&file, &folder, old, wanted, consent)?;
        for (line, part) in lines {
            change.plan_line(&line, part)?;
        }
        for json in self.loaders(game).filter_map(|loader| loader.json.as_ref()) {
            change.plan_merge(&folder.join(&json.file), &json.add)?;
        }
        let record = change.carry_out()?;
        self.settle(&file, Some(record))
    }

    fn loader_files(&self, loader: &Loader, folder: &Path, tell: &mut dyn FnMut(Step) -> bool) -> Result<Vec<Wanted>> {
        let mut wanted = Vec::new();
        for download in &loader.files {
            let mut tell = |done| tell(Step::Download { name: loader.name.clone(), done, size: download.size });
            let bytes = fetch(download, &self.downloads(), &mut tell)?;
            let files = match &download.unpack {
                Some(inner) => unpack(&bytes, inner)?,
                None => vec![(download.file_name(), bytes)],
            };
            let to = folder.join(&download.to);
            wanted.extend(files.into_iter().map(|(path, bytes)| Wanted { path: to.join(path), bytes, part: Part::Loader }));
        }
        let writes = loader.writes.iter().map(|written| Wanted {
            path: folder.join(&written.path),
            bytes: serde_json::to_vec_pretty(&written.json).expect("JSON serialises"),
            part: Part::Loader,
        });
        wanted.extend(writes);
        Ok(wanted)
    }

    /// Lets a game that only has builds show them or not, by the line that leads to them.
    pub fn show_builds(&self, id: &str, on: bool) -> Result<()> {
        if on {
            return self.install(id, Consent::default(), &mut |_| true);
        }
        let game = self.pack.game(id)?;
        if self.computer.runs(game) {
            return Err(Trouble::Running);
        }
        let old = self.record(game)?;
        let (folder, _) = self.folder(game, old.as_ref()).ok_or(Trouble::Missing)?;
        let mut record = old.unwrap_or_else(|| Record { finished: true, ..Record::new(&folder) });
        if let Some(line) = &game.line {
            // Somebody may have written it by hand.
            take_line(&folder.join(&line.file), &Line { with: Vec::new(), ..line.clone() })?;
        }
        record.off = true;
        fs::create_dir_all(self.records()).at(&self.records())?;
        record.save(&self.record_file(game))
    }

    /// Puts the sample avatars into a new library, so that there is something to wear, and keeps them as new as this program. What
    /// the player changed or deleted stays like that. `known` has the SHA-256 of those that came from here, by file.
    pub fn welcome(&self, known: &mut IndexMap<String, String>) -> Result<()> {
        let folder = self.computer.sona.join("avatars");
        let is_new = !folder.exists();
        fs::create_dir_all(&folder).at(&folder)?;
        for (name, bytes) in self.pack.avatars()? {
            let (path, sample) = (folder.join(&name), hash(&bytes));
            let now = hash_of(&path)?;
            let is_ours = now.is_some() && now.as_ref() == known.get(&name);
            if now.as_ref() != Some(&sample) {
                if !is_new && !is_ours {
                    continue;
                }
                write(&path, &bytes)?;
            }
            known.insert(name, sample);
        }
        Ok(())
    }

    /// Takes the mod out, and the loader too if it came from here and nobody else needs it. `with_settings` also deletes
    /// what the mod saved. Avatars always stay.
    pub fn remove(&self, id: &str, with_settings: bool) -> Result<Takeout> {
        let game = self.pack.game(id)?;
        if self.computer.runs(game) {
            return Err(Trouble::Running);
        }
        let file = self.record_file(game);
        let old = self.record(game)?;
        let (folder, _) = self.folder(game, old.as_ref()).ok_or(Trouble::Missing)?;
        let base = self.base(game, &folder);
        let record = match old {
            Some(record) => record,
            None => self.adopt(game, &folder, &base)?,
        };

        let mut takeout = Takeout::default();
        let loaders: Vec<&Loader> = self.loaders(game).filter(|_| record.has(Part::Loader)).collect();
        for loader in &loaders {
            takeout.shared_with.extend(self.other_mods(game, loader, &folder, Some(&record))?);
        }
        let goes = |part: Part| part != Part::Loader || takeout.shared_with.is_empty();
        let leaves = loaders.iter().flat_map(|loader| &loader.leaves);
        let rewritten: Vec<PathBuf> = leaves.flat_map(|leaf| matches(&folder, leaf)).collect();

        for file in record.files.iter().filter(|file| goes(file.part)) {
            let is_rewritten = file.part == Part::Loader && rewritten.contains(&file.path);
            match hash_of(&file.path)? {
                Some(now) if now == file.hash || is_rewritten => match &file.lent {
                    Some(lent) => write(&file.path, &fs::read(lent).at(lent)?)?,
                    None => remove(&file.path)?,
                },
                // Another mod took the place of an avatar that is gone.
                Some(_) if file.part == Part::Avatar => {}
                Some(_) => takeout.changed.push(shorten(&file.path, &base)),
                None => {}
            }
        }
        for placed in record.lines.iter().filter(|line| goes(line.part)) {
            take_line(&placed.path, &placed.line)?;
        }
        for placed in record.merges.iter().filter(|merge| goes(merge.part)) {
            let now = fs::read(&placed.path).ok().and_then(|bytes| serde_json::from_slice::<Value>(&bytes).ok());
            if let Some(mut now) = now {
                merge(&mut now, &placed.undo);
                write(&placed.path, &serde_json::to_vec_pretty(&now).expect("JSON serialises"))?;
            }
        }
        let settings = game.leaves.iter().filter(|_| with_settings);
        for path in game.made.iter().chain(settings).flat_map(|pattern| matches(&base, pattern)) {
            if path.is_dir() { fs::remove_dir_all(&path).at(&path)? } else { remove(&path)? }
        }
        for loader in loaders.iter().filter(|_| takeout.shared_with.is_empty()) {
            for place in self.places(game, &folder, &loader.proof) {
                forget_leaves(loader, &place, &record);
            }
        }
        remove_empty(&record.folders);

        let mut left = record;
        left.files.retain(|file| file.part == Part::Loader && !takeout.shared_with.is_empty());
        left.lines.retain(|line| line.part == Part::Loader && !takeout.shared_with.is_empty());
        left.merges.retain(|merge| merge.part == Part::Loader && !takeout.shared_with.is_empty());
        let is_empty = left.files.is_empty() && left.lines.is_empty() && !left.permission;
        self.settle(&file, (!is_empty).then_some(left))?;
        Ok(takeout)
    }

    /// A record for a mod that somebody unpacked by hand. Only files that are exactly ours are in it.
    fn adopt(&self, game: &Game, folder: &Path, base: &Path) -> Result<Record> {
        let mut record = Record::new(folder);
        for file in self.mod_files(game, base)? {
            let hash = hash(&file.bytes);
            if hash_of(&file.path)?.as_ref() == Some(&hash) {
                record.folders.extend(inner_folders(&file.path, base));
                record.files.push(Placed { path: file.path, hash, part: Part::Mod, before: None, lent: None, found: true });
            }
        }
        // The line may serve other mods, so it stays.
        Ok(record)
    }

    /// Notes a file that a build put into the game, so that removing finds it. `folder` is one that did not exist before.
    pub fn note_avatar(&self, id: &str, path: &Path, folder: Option<PathBuf>) -> Result<()> {
        let game = self.pack.game(id)?;
        let file = self.record_file(game);
        let new = || self.folder(game, None).map(|(folder, _)| Record { finished: true, ..Record::new(&folder) });
        let mut record = self.record(game)?.or_else(new).ok_or(Trouble::Missing)?;
        let hash = hash_of(path)?.ok_or_else(|| Trouble::failed(path.display(), "it is gone"))?;
        record.folders.extend(folder);
        record.files.retain(|file| file.path != path);
        record.files.push(Placed { path: path.to_owned(), hash, part: Part::Avatar, before: None, lent: None, found: false });
        fs::create_dir_all(self.records()).at(&self.records())?;
        record.save(&file)
    }

    /// Forgets an avatar that is gone from the game.
    pub fn forget_avatar(&self, id: &str, path: &Path) -> Result<()> {
        let game = self.pack.game(id)?;
        let Some(mut record) = self.record(game)? else { return Ok(()) };
        record.files.retain(|file| file.path != path);
        record.save(&self.record_file(game))
    }

    /// Asks Windows to let the player write into the game's folder.
    pub fn allow_writing(&self, id: &str) -> Result<()> {
        let game = self.pack.game(id)?;
        let file = self.record_file(game);
        let old = self.record(game)?;
        let (folder, _) = self.folder(game, old.as_ref()).ok_or(Trouble::Missing)?;
        permission::give(&folder)?;
        let mut record = old.unwrap_or_else(|| Record { finished: true, ..Record::new(&folder) });
        record.permission = true;
        fs::create_dir_all(self.records()).at(&self.records())?;
        record.save(&file)
    }

    /// Takes back what [`Installer::allow_writing`] gave.
    pub fn forbid_writing(&self, id: &str) -> Result<()> {
        let game = self.pack.game(id)?;
        let file = self.record_file(game);
        let Some(mut record) = self.record(game)?.filter(|record| record.permission) else { return Ok(()) };
        permission::take_back(&record.folder)?;
        record.permission = false;
        let is_empty = record.files.is_empty() && record.lines.is_empty();
        self.settle(&file, (!is_empty).then_some(record))
    }
}

fn has_line(folder: &Path, line: &Line) -> bool {
    fs::read(folder.join(&line.file)).is_ok_and(|bytes| line.is_in(&text::letters(&bytes)))
}

fn take_line(file: &Path, line: &Line) -> Result<()> {
    let Ok(bytes) = fs::read(file) else { return Ok(()) };
    let left = text::bytes(&line.take_from(&text::letters(&bytes)));
    if left == bytes { Ok(()) } else { write(file, &left) }
}

/// The file that shows that the loader is in a folder, and its version if it tells it.
fn proof_in(loader: &Loader, folder: &Path) -> (Option<PathBuf>, Option<String>) {
    let proof = matches(folder, &loader.proof).into_iter().next();
    let found = proof.as_deref().and_then(version::of_file);
    (proof, found)
}

fn is_too_old(loader: &Loader, found: Option<&str>) -> bool {
    loader.least.as_deref().zip(found).is_some_and(|(least, found)| !version::is_at_least(found, least))
}

#[derive(Default)]
struct Counts {
    right: usize,
    /// Another version of the file is there.
    old: usize,
    /// Sona put the file there and it is gone.
    lost: usize,
    missing: usize,
}

/// Deletes what the loader made while the game ran.
fn forget_leaves(loader: &Loader, folder: &Path, record: &Record) {
    for leaf in &loader.leaves {
        match leaf.strip_suffix('/') {
            Some(empty) => _ = fs::remove_dir(folder.join(empty)),
            None => {
                for path in matches(folder, leaf) {
                    // A whole folder goes only when it was not there before the loader.
                    let is_ours = record.folders.iter().any(|own| path.starts_with(own) || *own == path);
                    let _ = if path.is_dir() && is_ours { fs::remove_dir_all(&path) } else { fs::remove_file(&path) };
                }
            }
        }
    }
}

fn inner_folders(file: &Path, base: &Path) -> Vec<PathBuf> {
    let mut folders: Vec<PathBuf> = file.ancestors().skip(1).take_while(|folder| *folder != base).map(Path::to_owned).collect();
    folders.reverse();
    folders
}

fn is_bare(folder: &Path) -> bool {
    fs::read_dir(folder).is_ok_and(|mut entries| entries.next().is_none())
}

/// The files and folders that a pattern means. A `*` stands for any part of one name.
fn matches(base: &Path, pattern: &str) -> Vec<PathBuf> {
    let mut found = vec![base.to_owned()];
    for piece in pattern.trim_end_matches('/').split('/') {
        found = match piece.split_once('*') {
            None => found.into_iter().map(|folder| folder.join(piece)).filter(|path| path.exists()).collect(),
            Some((start, end)) => {
                let entries = found.iter().flat_map(|folder| fs::read_dir(folder).into_iter().flatten().flatten());
                let fits = |name: &str| name.len() >= start.len() + end.len() && name.starts_with(start) && name.ends_with(end);
                entries.filter(|entry| fits(&entry.file_name().to_string_lossy())).map(|entry| entry.path()).collect()
            }
        };
    }
    found.sort();
    found
}
