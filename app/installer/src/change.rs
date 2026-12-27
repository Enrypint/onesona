//! One installation: planned completely before it touches the game, and undone completely when a step of it fails.

use std::fs;
use std::path::{Path, PathBuf};

use indexmap::IndexSet;
use serde_json::{Map, Value};

use crate::game::Line;
use crate::record::{Merge, Part, Placed, PlacedLine, Record, hash, read, remove, write};
use crate::{At, Consent, Result, Trouble, text};

/// A file that has to be in a certain place.
pub struct Wanted {
    pub path: PathBuf,
    pub bytes: Vec<u8>,
    pub part: Part,
}

pub struct Change {
    file: PathBuf,
    record: Record,
    writes: Vec<(PathBuf, Vec<u8>)>,
    copies: Vec<Vec<u8>>,
}

impl Change {
    pub fn plan(file: &Path, folder: &Path, old: Option<Record>, wanted: Vec<Wanted>, consent: Consent) -> Result<Self> {
        let mut change = Self { file: file.to_owned(), record: Record::new(folder), writes: Vec::new(), copies: Vec::new() };
        let mut foreign = Vec::new();
        let mut folders: IndexSet<PathBuf> = old.iter().flat_map(|old| old.folders.clone()).collect();
        for want in wanted {
            let new = hash(&want.bytes);
            let now = read(&want.path)?;
            let known = old.as_ref().and_then(|old| old.file(&want.path));
            let is_same = now.as_deref().is_some_and(|now| hash(now) == new);
            // Somebody else's loader stays theirs, even when it is the same one.
            if is_same && known.is_none() && want.part == Part::Loader {
                continue;
            }
            let as_we_left_it = known.is_some_and(|known| now.as_deref().is_some_and(|now| hash(now) == known.hash));
            let mut placed = Placed {
                path: want.path.clone(),
                hash: new,
                part: want.part,
                before: None,
                lent: known.and_then(|known| known.lent.clone()),
                found: is_same,
            };
            if let Some(now) = now.filter(|_| !is_same) {
                let copy = change.copy(now);
                if !as_we_left_it {
                    foreign.push(shorten(&want.path, folder));
                    // An older Sona that was unpacked by hand does not have to come back.
                    placed.lent = placed.lent.or_else(|| (want.part == Part::Loader).then(|| copy.clone()));
                }
                placed.before = Some(copy);
            }
            folders.extend(missing_folders(&want.path));
            if !is_same {
                change.writes.push((want.path, want.bytes));
            }
            change.record.files.push(placed);
        }
        if !foreign.is_empty() && !consent.replace {
            return Err(Trouble::Foreign { files: foreign });
        }

        if let Some(old) = &old {
            let is_kept = |file: &&Placed| change.record.file(&file.path).is_none();
            let (stays, gone): (Vec<_>, Vec<_>) =
                old.files.iter().filter(is_kept).cloned().partition(|file| file.part != Part::Mod);
            change.record.files.extend(stays.into_iter().map(|file| Placed { found: true, ..file }));
            for mut file in gone {
                if let Some(now) = read(&file.path)?.filter(|now| hash(now) == file.hash) {
                    file.before = Some(change.copy(now));
                    change.record.gone.push(file);
                }
            }
            change.record.lines = old.lines.clone();
            change.record.merges = old.merges.clone();
            change.record.permission = old.permission;
        }
        change.record.folders = folders.into_iter().collect();
        change.record.previous = old.map(Box::new);
        Ok(change)
    }

    /// Remembers what a file looked like, and says where it will be kept.
    fn copy(&mut self, bytes: Vec<u8>) -> PathBuf {
        let path = self.file.with_extension("").join(hash(&bytes));
        self.copies.push(bytes);
        path
    }

    pub fn plan_line(&mut self, line: &Line, part: Part) -> Result<()> {
        let path = self.record.folder.join(&line.file);
        let damaged = || Trouble::Damaged { file: line.file.clone() };
        let old = read(&path)?.ok_or_else(damaged)?;
        let text = text::letters(&old);
        if line.is_in(&text) {
            return Ok(());
        }
        let line = Line { with: line.lacks(&text), ..line.clone() };
        let new = text::bytes(&line.add_to(&text).ok_or_else(damaged)?);
        self.record.lines.retain(|placed| placed.path != path);
        let before = Some(self.copy(old));
        self.record.lines.push(PlacedLine { path: path.clone(), part, line, hash: hash(&new), before });
        self.writes.push((path, new));
        Ok(())
    }

    pub fn plan_merge(&mut self, path: &Path, add: &Value) -> Result<()> {
        let Ok(bytes) = fs::read(path) else { return Ok(()) };
        let old: Value = serde_json::from_slice(&bytes).map_err(|error| Trouble::failed(path.display(), error))?;
        let mut new = old.clone();
        merge(&mut new, add);
        if new == old {
            return Ok(());
        }
        let new = serde_json::to_vec_pretty(&new).expect("JSON serialises");
        let before = Some(self.copy(bytes));
        self.record.merges.retain(|merge| merge.path != path);
        let undo = undo_of(&old, add);
        self.record.merges.push(Merge { path: path.to_owned(), part: Part::Loader, undo, hash: hash(&new), before });
        self.writes.push((path.to_owned(), new));
        Ok(())
    }

    pub fn carry_out(self) -> Result<Record> {
        self.prepare()?;
        match self.write_all(usize::MAX) {
            Ok(()) => {
                let mut record = self.record;
                (record.finished, record.previous, record.gone) = (true, None, Vec::new());
                record.files.iter_mut().for_each(|file| (file.before, file.found) = (None, false));
                record.lines.iter_mut().for_each(|line| line.before = None);
                record.merges.iter_mut().for_each(|merge| merge.before = None);
                Ok(record)
            }
            Err(error) => {
                let previous = self.record.undo()?;
                match previous {
                    Some(previous) => previous.save(&self.file)?,
                    None => remove(&self.file)?,
                }
                Err(error)
            }
        }
    }

    /// Keeps the old files and the plan, so that everything that follows can be undone.
    pub fn prepare(&self) -> Result<()> {
        let copies = self.file.with_extension("");
        fs::create_dir_all(&copies).at(&copies)?;
        for bytes in &self.copies {
            write(&copies.join(hash(bytes)), bytes)?;
        }
        self.record.save(&self.file)
    }

    /// Does what was planned. Tests stop it after some of the files, as if the computer went off.
    pub fn write_all(&self, most: usize) -> Result<()> {
        for folder in &self.record.folders {
            if !folder.is_dir() {
                fs::create_dir(folder).at(folder)?;
            }
        }
        for (path, bytes) in self.writes.iter().take(most) {
            write(path, bytes)?;
        }
        self.record.gone.iter().try_for_each(|file| remove(&file.path))
    }
}

/// The folders on the way to a file that are not there, outer ones first.
fn missing_folders(file: &Path) -> Vec<PathBuf> {
    let mut folders: Vec<PathBuf> = file.ancestors().skip(1).take_while(|folder| !folder.exists()).map(Path::to_owned).collect();
    folders.reverse();
    folders
}

/// The part of a path below `base`, with `/` between folders.
pub fn shorten(path: &Path, base: &Path) -> String {
    path.strip_prefix(base).unwrap_or(path).to_string_lossy().replace('\\', "/")
}

/// A JSON merge patch, as RFC 7396 describes it.
pub fn merge(target: &mut Value, patch: &Value) {
    let Value::Object(patch) = patch else {
        *target = patch.clone();
        return;
    };
    if !target.is_object() {
        *target = Value::Object(Map::new());
    }
    let target = target.as_object_mut().expect("made an object above");
    for (key, value) in patch {
        if value.is_null() {
            target.shift_remove(key);
        } else {
            merge(target.entry(key).or_insert(Value::Null), value);
        }
    }
}

/// The patch that takes `add` out of a file that was `old` before.
fn undo_of(old: &Value, add: &Value) -> Value {
    let (Value::Object(old), Value::Object(add)) = (old, add) else { return old.clone() };
    let undo = add.iter().map(|(key, value)| (key.clone(), old.get(key).map_or(Value::Null, |old| undo_of(old, value))));
    Value::Object(undo.collect())
}
