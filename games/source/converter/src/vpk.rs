//! Reads files out of a game's `.vpk` archives and writes new ones.

use std::collections::{BTreeMap, HashMap};
use std::fs::{self, File};
use std::io::{Read, Seek, SeekFrom};
use std::path::{Path, PathBuf};

use anyhow::{Context, Result, ensure};

const SIGNATURE: u32 = 0x55AA_1234;
/// Marks content that lies behind the directory instead of in a numbered archive.
const HERE: u16 = 0x7FFF;
/// Ends the entry of a file.
const END: u16 = 0xFFFF;

/// The files of a game: folders and archives, the most important first.
pub struct Files {
    places: Vec<Place>,
}

enum Place {
    Folder(PathBuf),
    Archive(Archive),
}

impl Files {
    /// Places that the player's copy of the game does not have are left out.
    pub fn open(places: impl IntoIterator<Item = PathBuf>) -> Result<Self> {
        let mut found = Vec::new();
        for place in places {
            if place.is_dir() {
                found.push(Place::Folder(place));
            } else if place.is_file() {
                found.push(Place::Archive(Archive::open(&place).with_context(|| format!("cannot read {}", place.display()))?));
            }
        }
        Ok(Self { places: found })
    }

    /// The paths of all files that begin and end like this, sorted.
    pub fn list(&self, start: &str, end: &str) -> Vec<String> {
        let mut found: Vec<String> = Vec::new();
        for place in &self.places {
            match place {
                Place::Archive(archive) => found.extend(archive.names().map(str::to_owned)),
                Place::Folder(folder) => {
                    let inside = start.rsplit_once('/').map_or("", |(inside, _)| inside);
                    let files = fs::read_dir(folder.join(inside)).into_iter().flatten().flatten();
                    found.extend(files.map(|file| format!("{inside}/{}", file.file_name().to_string_lossy().to_lowercase())));
                }
            }
        }
        found.retain(|path| path.starts_with(start) && path.ends_with(end));
        found.sort();
        found.dedup();
        found
    }

    /// The content of a file. Case does not matter.
    pub fn read(&self, path: &str) -> Result<Option<Vec<u8>>> {
        for place in &self.places {
            let content = match place {
                Place::Folder(folder) => fs::read(folder.join(path)).ok(),
                Place::Archive(archive) => archive.read(path)?,
            };
            if content.is_some() {
                return Ok(content);
            }
        }
        Ok(None)
    }
}

pub struct Archive {
    path: PathBuf,
    /// Where the content behind the directory begins.
    behind: u64,
    entries: HashMap<String, Entry>,
}

struct Entry {
    start: Vec<u8>,
    archive: u16,
    offset: u32,
    length: u32,
}

impl Archive {
    pub fn open(path: &Path) -> Result<Self> {
        let mut file = File::open(path)?;
        let mut header = [0; 12];
        file.read_exact(&mut header)?;
        let [signature, version, size] = [0, 4, 8].map(|i| u32::from_le_bytes(header[i..i + 4].try_into().expect("four bytes")));
        ensure!(signature == SIGNATURE && (1..=2).contains(&version), "this is not a .vpk file");
        // Version 2 has the sizes of four more sections here.
        let skipped = if version == 2 { 16 } else { 0 };
        file.seek(SeekFrom::Current(skipped))?;
        let mut directory = Vec::new();
        file.take(size.into()).read_to_end(&mut directory)?;

        let mut rest = Rest(&directory);
        let mut entries = HashMap::new();
        // Names are sorted by extension, then by folder. An empty one ends each level.
        while let Some(extension) = rest.name()? {
            while let Some(folder) = rest.name()? {
                while let Some(name) = rest.name()? {
                    let _checksum = rest.take(4)?;
                    let [start, archive] = [rest.short()?, rest.short()?];
                    let [offset, length] = [rest.long()?, rest.long()?];
                    ensure!(rest.short()? == END, "the archive is damaged");
                    let start = rest.take(start.into())?.to_vec();
                    let folder = if folder == " " { String::new() } else { format!("{folder}/") };
                    entries
                        .insert(format!("{folder}{name}.{extension}").to_lowercase(), Entry { start, archive, offset, length });
                }
            }
        }
        Ok(Self { path: path.into(), behind: 12 + skipped as u64 + u64::from(size), entries })
    }

    pub fn names(&self) -> impl Iterator<Item = &str> {
        self.entries.keys().map(String::as_str)
    }

    pub fn read(&self, path: &str) -> Result<Option<Vec<u8>>> {
        let Some(entry) = self.entries.get(&path.to_lowercase()) else { return Ok(None) };
        let (path, base) = if entry.archive == HERE {
            (self.path.clone(), self.behind)
        } else {
            let name = self.path.file_name().unwrap_or_default().to_string_lossy();
            let name = name.replace("_dir.vpk", &format!("_{:03}.vpk", entry.archive));
            (self.path.with_file_name(name), 0)
        };
        let mut content = entry.start.clone();
        if entry.length > 0 {
            let mut file = File::open(&path).with_context(|| format!("cannot read {}", path.display()))?;
            file.seek(SeekFrom::Start(base + u64::from(entry.offset)))?;
            file.take(entry.length.into()).read_to_end(&mut content)?;
        }
        ensure!(content.len() == entry.start.len() + entry.length as usize, "{} is cut off", path.display());
        Ok(Some(content))
    }
}

/// What is left to read of a directory.
struct Rest<'a>(&'a [u8]);

impl<'a> Rest<'a> {
    fn take(&mut self, length: usize) -> Result<&'a [u8]> {
        let (taken, rest) = self.0.split_at_checked(length).context("the archive is cut off")?;
        self.0 = rest;
        Ok(taken)
    }

    fn name(&mut self) -> Result<Option<String>> {
        let length = self.0.iter().position(|byte| *byte == 0).context("the archive is cut off")?;
        let name = String::from_utf8_lossy(self.take(length)?).into_owned();
        self.take(1)?;
        Ok(Some(name).filter(|name| !name.is_empty()))
    }

    fn short(&mut self) -> Result<u16> {
        Ok(u16::from_le_bytes(self.take(2)?.try_into().expect("two bytes")))
    }

    fn long(&mut self) -> Result<u32> {
        Ok(u32::from_le_bytes(self.take(4)?.try_into().expect("four bytes")))
    }
}

/// One archive with everything in it. All games of the family read version 1.
pub fn pack(files: &BTreeMap<String, Vec<u8>>) -> Vec<u8> {
    let mut sorted = BTreeMap::<&str, BTreeMap<&str, Vec<_>>>::new();
    for (path, content) in files {
        let (folder, name) = path.rsplit_once('/').unwrap_or((" ", path));
        // Some extensions have two parts, but only the last one counts here.
        let (name, extension) = name.rsplit_once('.').unwrap_or((name, " "));
        sorted.entry(extension).or_default().entry(folder).or_default().push((name, content));
    }
    let (mut directory, mut contents) = (Vec::new(), Vec::<u8>::new());
    let text = |directory: &mut Vec<u8>, text: &str| {
        directory.extend(text.to_lowercase().bytes());
        directory.push(0);
    };
    for (extension, folders) in sorted {
        text(&mut directory, extension);
        for (folder, names) in folders {
            text(&mut directory, folder);
            for (name, content) in names {
                text(&mut directory, name);
                directory.extend(crc32fast::hash(content).to_le_bytes());
                directory.extend([0u16, HERE].iter().flat_map(|number| number.to_le_bytes()));
                directory.extend([contents.len() as u32, content.len() as u32].iter().flat_map(|number| number.to_le_bytes()));
                directory.extend(END.to_le_bytes());
                contents.extend(content);
            }
            directory.push(0);
        }
        directory.push(0);
    }
    directory.push(0);
    let header = [SIGNATURE, 1, directory.len() as u32].map(u32::to_le_bytes).concat();
    [header, directory, contents].concat()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn what_is_packed_can_be_read_again() {
        let files = [
            ("models/a/B.dx90.vtx", &b"one"[..]),
            ("models/a/b.mdl", b"two"),
            ("addoninfo.txt", b"three"),
            ("models/c.mdl", b""),
        ];
        let files: BTreeMap<String, Vec<u8>> = files.map(|(path, content)| (path.to_owned(), content.to_vec())).into();
        let folder = tempfile::tempdir().unwrap();
        let path = folder.path().join("test_dir.vpk");
        fs::write(&path, pack(&files)).unwrap();
        fs::create_dir_all(folder.path().join("loose/models")).unwrap();
        fs::write(folder.path().join("loose/models/c.mdl"), "newer").unwrap();
        let found = Files::open([folder.path().join("missing"), folder.path().join("loose"), path]).unwrap();
        assert_eq!(found.read("MODELS/a/b.dx90.vtx").unwrap().unwrap(), b"one");
        assert_eq!(found.read("addoninfo.txt").unwrap().unwrap(), b"three");
        assert_eq!(found.read("models/c.mdl").unwrap().unwrap(), b"newer");
        assert!(found.read("models/d.mdl").unwrap().is_none());
    }
}
