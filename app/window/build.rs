//! Packs the mods of all games into the program. They come from the archives that `package.ps1` makes: the folder `downloads`
//! of the repository, or the one that `ONESONA_DOWNLOADS` names. A game without an archive is left out.

use std::collections::BTreeMap;
use std::fs;
use std::io::{Cursor, Read, Write};
use std::path::{Path, PathBuf};

use zip::{ZipArchive, ZipWriter, write::SimpleFileOptions};

const ENGINE: &str = "sona_native.dll";

fn main() {
    tauri_build::build();
    let repository = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let downloads = std::env::var_os("ONESONA_DOWNLOADS").map_or_else(|| repository.join("downloads"), PathBuf::from);
    println!("cargo:rerun-if-env-changed=ONESONA_DOWNLOADS");
    println!("cargo:rerun-if-changed={}", downloads.display());

    let mut files = BTreeMap::new();
    for entry in fs::read_dir(repository.join("games")).expect("the repository has games").flatten() {
        let game = entry.file_name().to_string_lossy().into_owned();
        let Ok(description) = fs::read(entry.path().join("install.json")) else { continue };
        println!("cargo:rerun-if-changed={}", entry.path().join("install.json").display());
        let Some(archive) = find(&downloads, &format!("onesona-{game}-")) else {
            println!("cargo:warning={} has no onesona-{game}-*, so the program comes without that game", downloads.display());
            continue;
        };
        println!("cargo:rerun-if-changed={}", archive.display());
        files.insert(format!("{game}/install.json"), description);
        for (path, bytes) in content(&archive) {
            let name = path.rsplit('/').next().unwrap_or(&path).to_owned();
            if name == ENGINE {
                // One engine serves all mods, so all archives have to come from the same run of `package.ps1`.
                let other = files.insert(name, bytes.clone());
                assert!(
                    other.is_none_or(|other| other == bytes),
                    "{} has another engine than the archives before it",
                    archive.display()
                );
            } else if !name.ends_with(".exe") {
                check_unity(&name, &bytes, &files[&format!("{game}/install.json")], &archive);
                // The names of our files tell them apart from everybody else's.
                assert!(path.to_lowercase().contains("sona"), "{path} in {} does not name Sona", archive.display());
                files.insert(format!("{game}/files/{path}"), bytes);
            }
        }
    }
    for entry in fs::read_dir(repository.join("avatars")).expect("the repository has avatars").flatten() {
        let name = format!("{}.sona", entry.file_name().to_string_lossy());
        match fs::read(downloads.join(&name)) {
            Ok(avatar) => _ = files.insert(format!("avatars/{name}"), avatar),
            Err(_) => println!("cargo:warning={} has no {name}, so the program comes without that avatar", downloads.display()),
        }
    }

    let mut pack = ZipWriter::new(Cursor::new(Vec::new()));
    for (path, bytes) in files {
        pack.start_file(path, SimpleFileOptions::default()).expect("the path is fine");
        pack.write_all(&bytes).expect("memory can be written");
    }
    let pack = pack.finish().expect("memory can be written").into_inner();
    let output = PathBuf::from(std::env::var_os("OUT_DIR").expect("cargo sets OUT_DIR"));
    fs::write(output.join("mods.zip"), pack).expect("OUT_DIR can be written");
}

/// Games on Mono and games on IL2CPP get different libraries with the same name. The one for Mono is built for .NET Standard.
fn check_unity(name: &str, bytes: &[u8], description: &[u8], archive: &Path) {
    if name == "Sona.Unity.dll" {
        let has = |bytes: &[u8], text: &[u8]| bytes.windows(text.len()).any(|window| window == text);
        let is_for_mono = has(description, b"\"bepinex-5\"");
        assert!(
            has(bytes, b"netstandard") == is_for_mono,
            "{} has the Sona.Unity.dll of the other kind of game",
            archive.display()
        );
    }
}

fn find(folder: &Path, start: &str) -> Option<PathBuf> {
    let files = fs::read_dir(folder).into_iter().flatten().flatten().map(|entry| entry.path());
    files.filter(|path| path.file_name().is_some_and(|name| name.to_string_lossy().starts_with(start))).max()
}

/// The files in an archive. A Java mod is one file as it is.
fn content(archive: &Path) -> Vec<(String, Vec<u8>)> {
    let bytes = fs::read(archive).expect("the archive can be read");
    if archive.extension().is_some_and(|extension| extension == "jar") {
        let name = archive.file_name().expect("it has a name").to_string_lossy();
        return vec![(format!("mods/{name}"), bytes)];
    }
    let mut zip = ZipArchive::new(Cursor::new(bytes)).expect("it is an archive");
    let mut files = Vec::new();
    for i in 0..zip.len() {
        let mut file = zip.by_index(i).expect("the archive is whole");
        let path = file.name().expect("names are UTF-8").replace('\\', "/");
        if !path.ends_with('/') {
            let mut bytes = Vec::new();
            file.read_to_end(&mut bytes).expect("the archive is whole");
            files.push((path, bytes));
        }
    }
    files
}
