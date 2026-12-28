//! Programs that builds of avatars need. They stay in a folder of Sona's and change nothing in a game, so no record is kept.

use std::fs;
use std::path::Path;
use std::thread;
use std::time::Duration;

use crate::archive::unpack_to;
use crate::download::save;
use crate::game::{Download, Loader};
use crate::{At, Result, Step, Trouble};

/// How many bytes of a program are still to be downloaded.
pub fn left(program: &Loader, folder: &Path) -> u64 {
    let known = |file: &Download| fs::metadata(folder.with_file_name(&file.sha256)).map_or(0, |part| part.len());
    program.files.iter().map(|file| file.size.saturating_sub(known(file))).sum()
}

/// Downloads a program and unpacks it. `folder` is only there once all of it is.
pub fn equip(program: &Loader, folder: &Path, tell: &mut dyn FnMut(Step) -> bool) -> Result<()> {
    let home = folder.parent().ok_or(Trouble::WrongFolder)?;
    let draft = home.join("new");
    fs::create_dir_all(home).at(home)?;
    let parts: Vec<_> = program.files.iter().map(|file| home.join(&file.sha256)).collect();
    let needed = program.room + left(program, folder);
    if let Some(free) = free(home).filter(|free| *free < needed) {
        return Err(Trouble::Full { folder: home.to_owned(), lacks: needed - free });
    }

    for (file, part) in program.files.iter().zip(&parts) {
        save(file, part, &mut |done| tell(Step::Download { name: program.name.clone(), done, size: file.size }))?;
    }
    clear(&draft)?;
    let unpacked = program.files.iter().zip(&parts).try_for_each(|(file, part)| {
        let tell = &mut |done| tell(Step::Unpack { name: program.name.clone(), done, size: program.room });
        unpack_to(part, file.unpack.as_deref().unwrap_or_default(), &program.skip, &draft.join(&file.to), tell)
    });
    if let Err(trouble) = unpacked {
        let _ = clear(&draft);
        return Err(trouble);
    }
    if !draft.join(&program.proof).is_file() {
        return Err(Trouble::failed(&program.name, format!("it came without {}", program.proof)));
    }
    clear(folder)?;
    settle(&draft, folder)?;
    parts.iter().for_each(|part| _ = fs::remove_file(part));
    Ok(())
}

fn clear(folder: &Path) -> Result<()> {
    if folder.exists() { fs::remove_dir_all(folder).at(folder) } else { Ok(()) }
}

/// Gives a folder its name. Windows refuses that while something looks for viruses in it.
fn settle(draft: &Path, folder: &Path) -> Result<()> {
    for _ in 0..60 {
        if fs::rename(draft, folder).is_ok() {
            return Ok(());
        }
        thread::sleep(Duration::from_millis(500));
    }
    fs::rename(draft, folder).at(folder)
}

/// How many bytes the player can still write to the disk of a folder, if the system tells.
#[cfg(windows)]
fn free(folder: &Path) -> Option<u64> {
    use std::os::windows::ffi::OsStrExt;
    use windows_sys::Win32::Storage::FileSystem::GetDiskFreeSpaceExW;
    let path: Vec<u16> = folder.as_os_str().encode_wide().chain([0]).collect();
    let mut free = 0;
    // SAFETY: the path ends with a zero, and Windows takes null for answers that nobody wants.
    let is_told = unsafe { GetDiskFreeSpaceExW(path.as_ptr(), &mut free, std::ptr::null_mut(), std::ptr::null_mut()) };
    (is_told != 0).then_some(free)
}

#[cfg(not(windows))]
fn free(_: &Path) -> Option<u64> {
    None
}

#[cfg(test)]
mod tests {
    use std::io::{Cursor, Write};

    use sevenz_rust2::{ArchiveEntry, ArchiveWriter};
    use zip::{ZipWriter, write::SimpleFileOptions};

    use super::*;
    use crate::game::loaders;
    use crate::record::hash;

    const FILES: [&str; 5] =
        ["Kit/bin/compiler.exe", "Kit/bin/empty.txt", "Kit/maps/large.map", "Kit/read me.txt", "Other/a.txt"];

    fn text(name: &str) -> &[u8] {
        if name.contains("empty") { b"" } else { name.as_bytes() }
    }

    fn seven(names: &[&str]) -> Vec<u8> {
        let mut writer = ArchiveWriter::new(Cursor::new(Vec::new())).unwrap();
        for name in names {
            writer.push_archive_entry(ArchiveEntry::new_file(name), Some(text(name))).unwrap();
        }
        writer.finish().unwrap().into_inner()
    }

    fn zip(names: &[&str]) -> Vec<u8> {
        let mut writer = ZipWriter::new(Cursor::new(Vec::new()));
        for name in names {
            writer.start_file(*name, SimpleFileOptions::default()).unwrap();
            writer.write_all(text(name)).unwrap();
        }
        writer.finish().unwrap().into_inner()
    }

    /// A program whose archive has been downloaded already, so that no server is asked.
    fn program(archive: &[u8], home: &Path) -> Loader {
        let mut program = loaders().shift_remove("csdk").unwrap();
        (program.proof, program.room, program.skip) = ("bin/compiler.exe".into(), 100, vec!["maps/".into()]);
        let file = &mut program.files[0];
        (file.size, file.sha256, file.unpack) = (archive.len() as u64, hash(archive), Some("Kit/".into()));
        fs::create_dir_all(home).unwrap();
        fs::write(home.join(&file.sha256), archive).unwrap();
        program
    }

    #[test]
    fn unpacks_what_builds_need() {
        for archive in [seven(&FILES), zip(&FILES)] {
            let home = tempfile::tempdir().unwrap();
            let (tools, folder) = (home.path().join("tools"), home.path().join("tools/kit-1"));
            let program = program(&archive, &tools);
            assert_eq!(left(&program, &folder), 0);
            fs::create_dir_all(folder.join("bin")).unwrap();
            fs::write(folder.join("bin/old.dll"), "").unwrap();
            equip(&program, &folder, &mut |_| true).unwrap();
            assert_eq!(fs::read(folder.join("bin/compiler.exe")).unwrap(), text(FILES[0]));
            assert_eq!(fs::read(folder.join("bin/empty.txt")).unwrap(), b"");
            assert_eq!(fs::read(folder.join("read me.txt")).unwrap(), text(FILES[3]));
            assert!(!folder.join("maps").exists() && !folder.join("a.txt").exists() && !folder.join("bin/old.dll").exists());
            assert_eq!(fs::read_dir(&tools).unwrap().count(), 1);
        }
    }

    #[test]
    fn leaves_no_half_of_a_program() {
        let cases: [(&[&str], bool); 3] = [(&["Kit/a.txt", "Kit/../../b"], true), (&["Kit/a.txt"], true), (&FILES, false)];
        for (names, goes_on) in cases {
            for archive in [seven(names), zip(names)] {
                let home = tempfile::tempdir().unwrap();
                let (tools, folder) = (home.path().join("tools"), home.path().join("tools/kit-1"));
                let program = program(&archive, &tools);
                let stopped = equip(&program, &folder, &mut |step| goes_on || !matches!(step, Step::Unpack { .. }));
                assert!(stopped.is_err() && !folder.exists() && !home.path().join("b").exists());
                assert!(!tools.join("new/bin").exists());
            }
        }
    }

    #[test]
    #[cfg(windows)]
    fn asks_for_room_first() {
        let home = tempfile::tempdir().unwrap();
        let program = Loader { room: 1 << 60, ..program(&seven(&FILES), home.path()) };
        let full = equip(&program, &home.path().join("kit-1"), &mut |_| panic!("nothing begins"));
        assert!(matches!(full, Err(Trouble::Full { .. })));
    }
}
