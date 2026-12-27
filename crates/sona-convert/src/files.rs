//! The files that somebody gave us, out of folders, archives and Unity packages.

use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::fs;
use std::io::{Cursor, Read, Seek, Write};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

use flate2::read::GzDecoder;
use rars::ArchiveReadOptions;
use rars::error::ErrorKind;
use sevenz_rust2::{ArchiveReader, EntryDecision, Password};
use zip::ZipArchive;
use zip::result::ZipError;

use crate::{Error, Result};

pub const PICTURES: [&str; 9] = ["png", "tga", "jpg", "jpeg", "psd", "tif", "tiff", "bmp", "webp"];
pub const MODELS: [&str; 7] = ["sona", "prefab", "unity", "vrm", "glb", "fbx", "blend"];
/// Models with everything inside.
pub const WHOLE: [&str; 4] = ["sona", "vrm", "glb", "blend"];
/// What a Unity project says about models, materials, menus and animations.
const NOTES: [&str; 5] = ["mat", "meta", "controller", "anim", "asset"];
const ARCHIVES: [&str; 3] = ["zip", "7z", "rar"];
/// Bytes of everything that is unpacked. Files of strangers can claim any size.
const UNPACKED: u64 = 4 << 30;
/// Bytes of an archive inside of another one that wait in memory. More goes to the disk.
const SPOOL: usize = 64 << 20;
/// Bytes of files that are read at once with others.
const SMALL: u64 = 1 << 20;
/// Bytes that unpacking may look back at. Archives of strangers can ask for any amount of memory.
const DICTIONARY: u64 = 2 << 30;
/// How many files are looked at around a model. A folder with more is somebody's whole disk.
const AROUND: usize = 20_000;

#[derive(Clone, Default)]
pub struct Files {
    entries: BTreeMap<String, Content>,
    /// Unity packages and whole projects that are still closed. Several of them are often versions of the same thing.
    bundles: BTreeMap<String, Bundle>,
    /// Paths by the ids that Unity gives to files.
    guids: HashMap<String, String>,
    unpacked: u64,
}

#[derive(Clone)]
enum Bundle {
    Package(Content),
    Project(BTreeMap<String, Content>),
}

#[derive(Clone)]
enum Content {
    Disk(PathBuf),
    Memory(Arc<[u8]>),
    Zipped(Arc<Mutex<Archive>>, usize),
    Packed(Arc<rars::Archive>, usize),
}

impl Content {
    fn size(&self) -> Option<u64> {
        match self {
            Content::Disk(place) => fs::metadata(place).ok().map(|file| file.len()),
            Content::Memory(bytes) => Some(bytes.len() as u64),
            Content::Zipped(archive, i) => opened(archive).by_index_raw(*i).ok().map(|file| file.size()),
            Content::Packed(archive, i) => archive.member_refs().nth(*i).map(|file| file.to_owned().meta.unpacked_size),
        }
    }
}

type Archive = ZipArchive<Box<dyn Source>>;
trait Source: Read + Seek + Send {}
impl<T: Read + Seek + Send> Source for T {}

/// What a file is, by its name. The cloud of Google adds a second ending to packages.
pub fn ending(path: &str) -> String {
    let path = without_gz(path);
    path.rsplit('/').next().and_then(|name| name.rsplit_once('.')).map_or(String::new(), |(_, ending)| ending.to_lowercase())
}

fn without_gz(path: &str) -> &str {
    let end = path.len().saturating_sub(3);
    if path.to_lowercase().ends_with(".unitypackage.gz") { &path[..end] } else { path }
}

/// The name of a file without its folder and ending.
pub fn stem(path: &str) -> &str {
    let name = path.rsplit('/').next().unwrap_or(path);
    name.rsplit_once('.').map_or(name, |(stem, _)| stem)
}

impl Files {
    pub fn gather(paths: &[PathBuf]) -> Result<Self> {
        let mut files = Self::default();
        for path in paths {
            let name = path.file_name().unwrap_or_default().to_string_lossy().into_owned();
            if path.is_dir() {
                files.folder(path, &name, usize::MAX)?;
            } else {
                files.add(name.clone(), Content::Disk(path.clone()))?;
                if let ([_], "fbx" | "blend") = (paths, &*ending(&name)) {
                    files.around(path);
                }
            }
        }
        files.find_projects();
        files.read_guids();
        Ok(files)
    }

    /// Pictures near a lone model: beside it, in folders below, and in the folders beside its own that sound like textures.
    fn around(&mut self, model: &Path) {
        let Some(folder) = model.parent() else { return };
        let mut pictures = Files::default();
        let _ = pictures.folder(folder, "", AROUND);
        let is_named = |path: &Path| {
            let name = path.file_name().unwrap_or_default().to_string_lossy().to_lowercase();
            ["tex", "tga", "mat", "image", "png", "picture"].iter().any(|word| name.contains(word))
        };
        for beside in folder.parent().and_then(|above| above.read_dir().ok()).into_iter().flatten().flatten() {
            if beside.path() != folder && beside.path().is_dir() && is_named(&beside.path()) {
                let _ = pictures.folder(&beside.path(), &format!("../{}", beside.file_name().to_string_lossy()), AROUND);
            }
        }
        let is_picture = |path: &str| PICTURES.contains(&&*ending(path));
        self.entries.extend(pictures.entries.into_iter().filter(|(path, _)| is_picture(path)));
    }

    fn folder(&mut self, folder: &Path, prefix: &str, most: usize) -> Result<()> {
        let mut pending = vec![(folder.to_owned(), prefix.to_owned())];
        let mut seen = 0;
        while let Some((folder, prefix)) = pending.pop() {
            for entry in fs::read_dir(folder)?.flatten() {
                seen += 1;
                let name = entry.file_name().to_string_lossy().into_owned();
                if name.starts_with('.') || seen > most {
                    continue;
                }
                let path = if prefix.is_empty() { name } else { format!("{prefix}/{name}") };
                match entry.file_type() {
                    Ok(kind) if kind.is_dir() => pending.push((entry.path(), path)),
                    Ok(kind) if kind.is_file() && most == usize::MAX => self.add(path, Content::Disk(entry.path()))?,
                    Ok(kind) if kind.is_file() => _ = self.entries.insert(path, Content::Disk(entry.path())),
                    _ => {}
                }
            }
        }
        Ok(())
    }

    /// Keeps what can be of use and opens archives.
    fn add(&mut self, path: String, content: Content) -> Result<()> {
        let ending = ending(&path);
        match &*ending {
            // An archive in an archive in an archive is a trap and not an avatar.
            archive if ARCHIVES.contains(&archive) && is_deep(&path) => Ok(()),
            "zip" => self.zip(&path, content),
            "7z" => self.seven_zip(&path, content),
            "rar" => self.rar(&path, content),
            "unitypackage" => {
                self.bundles.insert(without_gz(&path).to_owned(), Bundle::Package(content));
                Ok(())
            }
            wanted if MODELS.contains(&wanted) || PICTURES.contains(&wanted) || NOTES.contains(&wanted) => {
                self.entries.insert(path, content);
                Ok(())
            }
            _ => Ok(()),
        }
    }

    fn zip(&mut self, path: &str, content: Content) -> Result<()> {
        let damaged = |error: ZipError| Error::Damaged(path.to_owned(), error.to_string());
        let mut archive = ZipArchive::new(self.open(path, content)?).map_err(damaged)?;
        let mut names = Vec::new();
        for i in 0..archive.len() {
            let entry = archive.by_index_raw(i).map_err(damaged)?;
            let name = entry.name().map_err(damaged)?.replace('\\', "/");
            if entry.is_file() && is_opened(&name) {
                if entry.encrypted() {
                    return Err(Error::Locked(path.to_owned()));
                }
                names.push((i, name));
            }
        }
        let archive = Arc::new(Mutex::new(archive));
        for (i, name) in names {
            self.add(format!("{path}/{name}"), Content::Zipped(archive.clone(), i))?;
        }
        Ok(())
    }

    /// All files share one stream in it, so whatever can be of use is unpacked at once.
    fn seven_zip(&mut self, path: &str, content: Content) -> Result<()> {
        let damaged = |error: sevenz_rust2::Error| match error {
            sevenz_rust2::Error::UnsupportedCompressionMethod(name) if name.starts_with("AES") => Error::Locked(path.to_owned()),
            error => Error::Damaged(path.to_owned(), error.to_string()),
        };
        let limit = (DICTIONARY >> 10) as usize;
        let mut archive =
            ArchiveReader::new_with_memory_limit(self.open(path, content)?, Password::empty(), limit).map_err(damaged)?;
        let mut added = Ok(());
        let read = archive.for_each_entries_with_decision(|entry, source| {
            let path = format!("{path}/{}", entry.name().replace('\\', "/"));
            if !entry.is_directory() && is_opened(&path) {
                added = self.limited(&path, source).and_then(|bytes| self.add(path, Content::Memory(bytes.into())));
            }
            Ok(if added.is_ok() { EntryDecision::Continue } else { EntryDecision::Stop })
        });
        added.and(read.map_err(damaged))
    }

    fn rar(&mut self, path: &str, content: Content) -> Result<()> {
        let damaged = |error: rars::Error| Error::Damaged(path.to_owned(), error.to_string());
        let archive = rars::ArchiveReader::read_reader(self.open(path, content)?).map_err(|error| match error.kind() {
            // Even the names of the files are locked.
            ErrorKind::UnsupportedFeature => Error::Locked(path.to_owned()),
            _ => damaged(error),
        })?;
        let files: Vec<_> = archive.members().map(|member| (member.meta.name_lossy().replace('\\', "/"), member.meta)).collect();
        let is_opened = |i: &usize| files[*i].1.has_payload() && is_opened(&files[*i].0);
        let wanted: Vec<usize> = (0..files.len()).filter(is_opened).collect();
        if wanted.iter().any(|i| files[*i].1.is_encrypted) {
            return Err(Error::Locked(path.to_owned()));
        }
        if archive.is_volume() {
            return Err(Error::Packed(path.to_owned()));
        }
        // Large files wait until somebody asks for them, unless all share one stream. Finding every small one takes too long.
        let is_early = |i: &usize| archive.has_solid_flag() || files[*i].1.unpacked_size < SMALL;
        let (early, late): (Vec<usize>, Vec<usize>) = wanted.into_iter().partition(is_early);
        if early.iter().fold(self.unpacked, |sum, i| sum.saturating_add(files[*i].1.unpacked_size)) > UNPACKED {
            return Err(Error::TooLarge);
        }
        for file in archive.read_members_iter(&early, options()).map_err(damaged)? {
            let (i, bytes) = file.map_err(damaged)?;
            self.unpacked += bytes.len() as u64;
            self.add(format!("{path}/{}", files[i].0), Content::Memory(bytes.into()))?;
        }
        let archive = Arc::new(archive);
        late.into_iter().try_for_each(|i| self.add(format!("{path}/{}", files[i].0), Content::Packed(archive.clone(), i)))
    }

    /// Closes the folders of whole Unity projects.
    fn find_projects(&mut self) {
        let root = |path: &str| path.split_once("/Assets/").map(|(root, _)| root.to_owned());
        let roots: BTreeSet<String> = self.paths().filter(|path| path.ends_with(".meta")).filter_map(root).collect();
        for root in roots {
            let is_inside = |path: &str| path.strip_prefix(&root).is_some_and(|rest| rest.starts_with('/'));
            // Packages in a project are parts of it that nobody has opened.
            self.bundles.retain(|path, _| !is_inside(path));
            let inside = self
                .entries
                .extract_if(.., |path, _| is_inside(path))
                .filter(|(path, _)| !path[root.len()..].starts_with("/Library/"));
            let inside: BTreeMap<String, Content> = inside.collect();
            // Packages have projects of their own, which went away with the one around them.
            if inside.is_empty() {
                continue;
            }
            let name = if ARCHIVES.contains(&&*ending(&root)) { root } else { root + ".project" };
            self.bundles.insert(name, Bundle::Project(inside));
        }
    }

    /// Packages, projects and whole models, with the bytes that they take where that is known.
    pub fn bundles(&self) -> Vec<(&str, Option<u64>)> {
        let closed = self.bundles.iter().map(|(path, bundle)| match bundle {
            Bundle::Package(content) => (path.as_str(), content.size()),
            Bundle::Project(_) => (path.as_str(), None),
        });
        let whole = self.entries.iter().filter(|(path, _)| WHOLE.contains(&&*ending(path)));
        closed.chain(whole.map(|(path, content)| (path.as_str(), content.size()))).collect()
    }

    /// How many packages and projects are still closed.
    pub fn closed(&self) -> usize {
        self.bundles.len()
    }

    /// Whether there is any model in a package.
    pub fn peek(&self, path: &str) -> Result<bool> {
        let Some(Bundle::Package(content)) = self.bundles.get(path) else { return Ok(true) };
        let mut inside = Files::default();
        read(path, content, |source| inside.unity_package(path, source))?;
        Ok(inside.paths().any(|path| MODELS.contains(&&*ending(path))))
    }

    /// Opens one of the bundles and forgets the others.
    pub fn unpack(&mut self, path: &str) -> Result<()> {
        let is_model = |path: &str| MODELS.contains(&&*ending(path));
        let mut bundles = std::mem::take(&mut self.bundles);
        let is_choice = bundles.len() > 1;
        let bundle = bundles.remove(path);
        // Models that lie around are not what was asked for, unless there are no others.
        let beside: BTreeSet<String> =
            self.paths().filter(|beside| is_model(beside) && *beside != path).map(str::to_owned).collect();
        let is_new = match bundle {
            Some(Bundle::Package(content)) => {
                read(path, &content, |source| self.unity_package(path, source))?;
                self.paths().any(|path| is_model(path) && !beside.contains(path))
            }
            Some(Bundle::Project(files)) => {
                let is_new = files.keys().any(|path| is_model(path));
                self.entries.extend(files);
                is_new
            }
            None => true,
        };
        if is_new && is_choice {
            self.entries.retain(|path, _| !beside.contains(path));
        }
        self.read_guids();
        Ok(())
    }

    /// A folder for every file, with the file, what Unity notes about it, and its path in the project.
    fn unity_package(&mut self, path: &str, source: &mut dyn Read) -> Result<()> {
        let damaged = |error: std::io::Error| Error::Damaged(path.to_owned(), error.to_string());
        let mut archive = tar::Archive::new(GzDecoder::new(source));
        let mut found: HashMap<String, [Option<Vec<u8>>; 3]> = HashMap::new();
        for entry in archive.entries().map_err(damaged)? {
            let mut entry = entry.map_err(damaged)?;
            let name = entry.path().map_err(damaged)?.to_string_lossy().replace('\\', "/");
            let name = name.trim_start_matches("./");
            let Some((guid, kind)) = name.split_once('/') else { continue };
            let Some(kind) = ["pathname", "asset", "asset.meta"].iter().position(|known| *known == kind) else { continue };
            let guid = guid.to_owned();
            let content = self.limited(path, &mut entry)?;
            let parts = found.entry(guid).or_default();
            parts[kind] = Some(content);
            // What nobody needs does not have to wait in memory for the rest.
            let place = parts[0].as_ref().map(|place| String::from_utf8_lossy(place).into_owned());
            if place.is_some_and(|place| !is_wanted(place.lines().next().unwrap_or_default())) {
                parts[1] = None;
            }
        }
        for (guid, [place, asset, meta]) in found {
            let place = String::from_utf8_lossy(&place.unwrap_or_default()).lines().next().unwrap_or_default().to_owned();
            if let Some(asset) = asset.filter(|_| is_wanted(&place)) {
                if let Some(meta) = meta {
                    self.keep(&format!("{place}.meta"), meta);
                }
                self.keep(&place, asset);
                self.guids.insert(guid, place);
            }
        }
        Ok(())
    }

    /// An archive, as something to jump around in.
    fn open(&mut self, path: &str, content: Content) -> Result<Box<dyn Source>> {
        Ok(match content {
            Content::Disk(place) => Box::new(fs::File::open(place)?),
            Content::Memory(bytes) => Box::new(Cursor::new(bytes)),
            content => {
                let mut spool = tempfile::spooled_tempfile(SPOOL);
                read(path, &content, |source| self.copy(path, source, &mut spool))?;
                spool.rewind()?;
                Box::new(spool)
            }
        })
    }

    fn limited(&mut self, path: &str, source: &mut dyn Read) -> Result<Vec<u8>> {
        let mut bytes = Vec::new();
        self.copy(path, source, &mut bytes)?;
        Ok(bytes)
    }

    fn copy(&mut self, path: &str, source: &mut dyn Read, target: &mut dyn Write) -> Result<()> {
        let copied = std::io::copy(&mut source.take(UNPACKED - self.unpacked + 1), target);
        self.unpacked += copied.map_err(|error| Error::Damaged(path.to_owned(), error.to_string()))?;
        if self.unpacked > UNPACKED { Err(Error::TooLarge) } else { Ok(()) }
    }

    pub fn read(&mut self, path: &str) -> Result<Arc<[u8]>> {
        let content = self.entries.get(path).cloned().ok_or_else(|| Error::Missing(path.to_owned()))?;
        match content {
            Content::Disk(place) => Ok(fs::read(place)?.into()),
            Content::Memory(bytes) => Ok(bytes),
            packed => read(path, &packed, |source| self.limited(path, source)).map(Into::into),
        }
    }

    /// The first bytes of a file.
    pub fn begin(&mut self, path: &str, count: u64) -> Result<Vec<u8>> {
        let content = self.entries.get(path).cloned().ok_or_else(|| Error::Missing(path.to_owned()))?;
        read(path, &content, |source| self.limited(path, &mut source.take(count)))
    }

    pub fn text(&mut self, path: &str) -> Result<String> {
        Ok(String::from_utf8_lossy(&self.read(path)?).into_owned())
    }

    /// Adds a file that was inside of another one.
    pub fn keep(&mut self, path: &str, bytes: Vec<u8>) {
        self.entries.insert(path.to_owned(), Content::Memory(bytes.into()));
    }

    pub fn contains(&self, path: &str) -> bool {
        self.entries.contains_key(path)
    }

    pub fn paths(&self) -> impl Iterator<Item = &str> {
        self.entries.keys().map(String::as_str)
    }

    /// Where a file lies on the disk, if it is not packed.
    pub fn place(&self, path: &str) -> Option<&Path> {
        match self.entries.get(path) {
            Some(Content::Disk(place)) => Some(place),
            _ => None,
        }
    }

    pub fn by_guid(&self, guid: &str) -> Option<String> {
        self.guids.get(guid).cloned()
    }

    /// Finds a picture by its name. Models are often saved with other endings than the textures that come with them.
    pub fn picture(&self, name: &str, near: &str) -> Option<String> {
        let (name, wanted) = (name.to_lowercase(), stem(name).to_lowercase());
        let rank = |path: &str| {
            let place = PICTURES.iter().position(|ending| **ending == self::ending(path))?;
            let is_same = path.rsplit('/').next().unwrap_or(path).to_lowercase() == name;
            (stem(path).to_lowercase() == wanted).then_some((!is_same, !path.starts_with(near), path.matches('/').count(), place))
        };
        self.paths().filter_map(|path| Some((rank(path)?, path))).min().map(|(_, path)| path.to_owned())
    }

    /// Unity keeps a note with an id beside every file of a project.
    fn read_guids(&mut self) {
        let known: Vec<String> = self.guids.values().map(|path| format!("{path}.meta")).collect();
        let notes: Vec<String> = self.paths().filter(|path| path.ends_with(".meta")).map(str::to_owned).collect();
        for note in notes.into_iter().filter(|note| !known.contains(note)) {
            let text = self.text(&note).unwrap_or_default();
            if let Some(guid) = text.lines().find_map(|line| line.strip_prefix("guid: ")) {
                self.guids.entry(guid.trim().to_owned()).or_insert_with(|| note.trim_end_matches(".meta").to_owned());
            }
        }
    }
}

fn is_wanted(path: &str) -> bool {
    let ending = &*ending(path);
    MODELS.contains(&ending) || PICTURES.contains(&ending) || NOTES.contains(&ending)
}

/// Whether a file is worth unpacking.
fn is_opened(path: &str) -> bool {
    is_wanted(path) || ending(path) == "unitypackage" || ARCHIVES.contains(&&*ending(path))
}

fn is_deep(path: &str) -> bool {
    path.split('/').filter(|name| ARCHIVES.contains(&&*ending(name))).count() > 4
}

fn opened(archive: &Mutex<Archive>) -> MutexGuard<'_, Archive> {
    archive.lock().unwrap_or_else(PoisonError::into_inner)
}

/// Unpacks a file while somebody reads it.
fn read<T>(path: &str, content: &Content, reader: impl FnOnce(&mut dyn Read) -> Result<T>) -> Result<T> {
    let damaged = |reason: String| Error::Damaged(path.to_owned(), reason);
    match content {
        Content::Disk(place) => reader(&mut fs::File::open(place)?),
        Content::Memory(bytes) => reader(&mut &bytes[..]),
        Content::Zipped(archive, i) => reader(&mut opened(archive).by_index(*i).map_err(|error| damaged(error.to_string()))?),
        Content::Packed(archive, i) => {
            reader(&mut archive.open_member(*i, options()).map_err(|error| damaged(error.to_string()))?)
        }
    }
}

fn options() -> ArchiveReadOptions<'static> {
    ArchiveReadOptions::new().with_max_rar50_dictionary_bytes(DICTIONARY).with_max_member_output_bytes(UNPACKED)
}
