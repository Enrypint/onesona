//! Installs, updates and removes. An installation either happens completely or not at all.

use std::fs;
use std::path::{Path, PathBuf};

use indexmap::IndexMap;
use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::archive::unpack;
use crate::change::{Change, Wanted, merge, shorten};
use crate::computer::{Computer, Store, within};
use crate::download::fetch;
use crate::game::{Game, Line, Loader, Pack, Text, loaders};
use crate::permission;
use crate::record::{Part, Placed, Record, hash, hash_of, remove, remove_empty, write};
use crate::version;
use crate::{At, Result, Trouble};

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
    /// Nothing has to be installed here. An avatar that was built for the game is all there is.
    pub only_builds: bool,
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
        self.pack.games.iter().map(|game| self.status_of(game)).collect()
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
            loaders: Vec::new(),
            is_running: self.computer.runs(game),
            is_writable: true,
            was_allowed: record.as_ref().is_some_and(|record| record.permission),
            foreign: Vec::new(),
            too_old: None,
            leaves: Vec::new(),
            builds: game.builds,
            only_builds: false,
            open: game.open.clone(),
            note: game.note.clone(),
        };
        let Some((folder, store)) = place else { return Ok(status) };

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
        status.only_builds = game.builds && files.is_empty() && game.line.is_none() && game.loaders.is_empty();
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
            let is_there = fs::read_to_string(folder.join(&line.file)).is_ok_and(|text| line.is_in(&text));
            let was_there = record.as_ref().is_some_and(|record| record.lines.iter().any(|placed| placed.part == Part::Mod));
            *match (is_there, was_there) {
                (true, _) => &mut counts.right,
                (false, true) => &mut counts.lost,
                (false, false) => &mut counts.missing,
            } += 1;
        }
        status.state = match counts {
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
            let noted = record.iter().flat_map(|record| &record.files).any(|file| file.path.exists());
            let is_there = noted || game.made.iter().any(|pattern| !matches(&base, pattern).is_empty());
            status.state = if is_there { State::Ready } else { State::Without };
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
        let proof = matches(folder, &loader.proof).into_iter().next();
        let found = proof.as_deref().and_then(version::of_file);
        let is_old =
            || loader.least.as_deref().zip(found.as_deref()).is_some_and(|(least, found)| !version::is_at_least(found, least));
        let is_plugged = || match &loader.line {
            Some(line) => fs::read_to_string(folder.join(&line.file)).is_ok_and(|text| line.is_in(&text)),
            None => true,
        };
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
        let entries = loader.mods.iter().flat_map(|mods| fs::read_dir(folder.join(mods)).into_iter().flatten().flatten());
        let others = entries.map(|entry| entry.path()).filter(|path| !ours.iter().any(|own| own.starts_with(path)));
        Ok(others.filter(|path| path.is_file() || !is_bare(path)).map(|path| shorten(&path, folder)).collect())
    }

    /// Where the mod goes: the game's folder, or one in the player's files.
    fn base(&self, game: &Game, folder: &Path) -> PathBuf {
        game.to.as_ref().map_or_else(|| folder.to_owned(), |to| self.computer.expand(to))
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
            files.push(Wanted { path: base.join(path), bytes, part: Part::Mod });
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

        // Everything that is needed is here before anything changes.
        let mut wanted = Vec::new();
        for loader in self.loaders(game) {
            let state = self.status_of_loader(game, loader, &folder, old.as_ref())?.state;
            if matches!(state, LoaderState::Missing | LoaderState::TooOld) {
                wanted.extend(self.loader_files(loader, &folder, tell)?);
            }
        }
        let base = self.base(game, &folder);
        wanted.extend(self.mod_files(game, &base)?);
        if !tell(Step::Write) {
            return Err(Trouble::Cancelled);
        }

        let mut lines: Vec<(&Line, Part)> = game.line.iter().map(|line| (line, Part::Mod)).collect();
        lines.extend(self.loaders(game).filter_map(|loader| loader.line.as_ref()).map(|line| (line, Part::Loader)));

        let mut change = Change::plan(&file, &folder, old, wanted, consent)?;
        for (line, part) in lines {
            change.plan_line(line, part)?;
        }
        for json in self.loaders(game).filter_map(|loader| loader.json.as_ref()) {
            change.plan_merge(&folder.join(&json.file), &json.add)?;
        }
        let record = change.carry_out()?;
        self.settle(&file, Some(record))?;
        self.welcome()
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

    /// Puts the sample avatars into an empty library, so that there is something to wear.
    pub fn welcome(&self) -> Result<()> {
        let folder = self.computer.sona.join("avatars");
        fs::create_dir_all(&folder).at(&folder)?;
        if is_bare(&folder) {
            for (name, bytes) in self.pack.avatars()? {
                write(&folder.join(name), &bytes)?;
            }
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
                Some(_) => takeout.changed.push(shorten(&file.path, &base)),
                None => {}
            }
        }
        for placed in record.lines.iter().filter(|line| goes(line.part)) {
            if let Ok(text) = fs::read_to_string(&placed.path) {
                write(&placed.path, placed.line.take_from(&text).as_bytes())?;
            }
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
            forget_leaves(loader, &folder, &record);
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

    /// Asks Windows to let the player write into the game's folder.
    #[cfg(windows)]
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
    #[cfg(windows)]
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
