//! Reads archives from strangers. A name that could lead out of the folder makes the whole archive worthless.

use std::fs::{self, File as Handle};
use std::io::{self, Cursor, Read};
use std::path::Path;

use sevenz_rust2::{ArchiveReader, Password};
use zip::ZipArchive;

use crate::game::File;
use crate::{At, Result, Trouble};

/// More than any mod loader needs, and little enough for memory.
const MAX_BYTES: u64 = 512 << 20;

/// The files below `folder`, which ends with `/` or is empty. Their names lose it.
pub fn unpack(archive: &[u8], folder: &str) -> Result<Vec<File>> {
    let bad = |error: &dyn ToString| Trouble::failed("the archive", error.to_string());
    let mut archive = ZipArchive::new(Cursor::new(archive)).map_err(|error| bad(&error))?;
    let (mut files, mut left) = (Vec::new(), MAX_BYTES);
    for i in 0..archive.len() {
        let mut file = archive.by_index(i).map_err(|error| bad(&error))?;
        let name = file.name().map_err(|error| bad(&error))?.replace('\\', "/");
        if name.ends_with('/') {
            continue;
        }
        if !is_plain(&name) || file.is_symlink() {
            return Err(bad(&format!("it has a file with the name {name:?}")));
        }
        let Some(name) = name.strip_prefix(folder) else { continue };
        let mut bytes = Vec::new();
        file.by_ref().take(left + 1).read_to_end(&mut bytes).map_err(|error| bad(&error))?;
        left = left.checked_sub(bytes.len() as u64).ok_or_else(|| bad(&"it is too large"))?;
        files.push((name.to_owned(), bytes));
    }
    Ok(files)
}

/// Unpacks a zip or 7z file that is too large for memory into `to`. Like [`unpack`], it takes the files below `folder`, but
/// not those whose names go on like one of `skip`. `tell` hears how many bytes are written and stops it by answering false.
pub fn unpack_to(archive: &Path, folder: &str, skip: &[String], to: &Path, tell: &mut dyn FnMut(u64) -> bool) -> Result<()> {
    let bad = |error: &dyn ToString| Trouble::failed("the archive", error.to_string());
    let mut done = 0;
    let mut put = |name: &str, source: &mut dyn Read| {
        let name = name.replace('\\', "/");
        if !is_plain(&name) {
            return Err(bad(&format!("it has a file with the name {name:?}")));
        }
        let name = name.strip_prefix(folder).filter(|name| !skip.iter().any(|skip| name.starts_with(skip.as_str())));
        if let Some(name) = name {
            let file = to.join(name);
            let around = file.parent().unwrap_or(to);
            fs::create_dir_all(around).at(around)?;
            done += io::copy(source, &mut Handle::create(&file).at(&file)?).at(&file)?;
        } else {
            // In a 7z file, one file begins where the one before it ends.
            io::copy(source, &mut io::sink()).map_err(|error| bad(&error))?;
        }
        if tell(done) { Ok(()) } else { Err(Trouble::Cancelled) }
    };

    let mut start = [0; 2];
    let mut handle = Handle::open(archive).at(archive)?;
    handle.read_exact(&mut start).at(archive)?;
    if start == *b"PK" {
        let mut archive = ZipArchive::new(io::BufReader::new(handle)).map_err(|error| bad(&error))?;
        for i in 0..archive.len() {
            let mut file = archive.by_index(i).map_err(|error| bad(&error))?;
            let name = file.name().map_err(|error| bad(&error))?.into_owned();
            if file.is_symlink() {
                return Err(bad(&format!("{name:?} leads somewhere else")));
            }
            if !file.is_dir() {
                put(&name, &mut file)?;
            }
        }
        return Ok(());
    }
    let mut trouble = None;
    let mut archive = ArchiveReader::open(archive, Password::empty()).map_err(|error| bad(&error))?;
    let end = archive.for_each_entries(|file, source| {
        if !file.is_directory()
            && let Err(error) = put(file.name(), source)
        {
            trouble = Some(error);
            return Err(io::Error::other("stopped").into());
        }
        Ok(true)
    });
    trouble.map_or_else(|| end.map_err(|error| bad(&error)), Err)
}

/// Whether a path stays inside its folder and means a normal file on Windows, too.
pub fn is_plain(path: &str) -> bool {
    let is_device = |name: &str| {
        let stem = name.split('.').next().unwrap_or_default().to_ascii_uppercase();
        matches!(stem.as_str(), "CON" | "PRN" | "AUX" | "NUL")
            || stem.len() == 4
                && (stem.starts_with("COM") || stem.starts_with("LPT"))
                && stem.ends_with(|c: char| c.is_ascii_digit())
    };
    path.split('/').all(|name| {
        !name.is_empty()
            && !name.ends_with(['.', ' '])
            && !name.contains(|c: char| c.is_control() || "<>:\"|?*\\".contains(c))
            && !is_device(name)
    })
}

#[cfg(test)]
mod tests {
    use std::io::{Cursor, Write};

    use zip::{ZipWriter, write::SimpleFileOptions};

    use super::{is_plain, unpack};

    fn archive(names: &[&str]) -> Vec<u8> {
        let mut writer = ZipWriter::new(Cursor::new(Vec::new()));
        for name in names {
            writer.start_file(*name, SimpleFileOptions::default()).unwrap();
            writer.write_all(name.as_bytes()).unwrap();
        }
        writer.finish().unwrap().into_inner()
    }

    #[test]
    fn takes_a_folder_and_drops_its_name() {
        let files = unpack(&archive(&["Pack/core/a.dll", "Pack/b.ini", "README.md"]), "Pack/").unwrap();
        let names: Vec<&str> = files.iter().map(|(name, _)| name.as_str()).collect();
        assert_eq!(names, ["core/a.dll", "b.ini"]);
        assert_eq!(files[0].1, b"Pack/core/a.dll");
    }

    #[test]
    fn refuses_names_that_lead_elsewhere() {
        for name in
            ["../a", "a/../../b", "/etc/a", "C:/a", "a\\..\\..\\b", "a/b:stream", "NUL", "a/com1.txt", "a./b", "a /b", "a//b"]
        {
            assert!(!is_plain(&name.replace('\\', "/")), "{name}");
            assert!(unpack(&archive(&["good.txt", name]), "").is_err(), "{name}");
        }
        assert!(is_plain("BepInEx/core/0Harmony.dll") && is_plain(".doorstop_version") && is_plain("Schedule I/console.txt"));
    }
}
