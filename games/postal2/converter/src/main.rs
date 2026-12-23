//! `sona-postal2`: converts Sona avatars into packages that POSTAL 2 can load.

mod convert;
mod face;
mod fit;
mod game;
mod geometry;
mod package;
mod skeletal;
mod sound;
mod surface;
#[cfg(test)]
mod tests;

use std::fs;
use std::path::{Path, PathBuf};

use anyhow::{Context, Result, bail, ensure};
use clap::Parser;
use sona::Package;
use sona_native::settings::{Height, Settings};

use convert::convert;
use game::Game;
use package::{Value, Writer};

/// Converts Sona avatars for POSTAL 2.
#[derive(Parser)]
#[command(name = "sona-postal2", version)]
struct Arguments {
    /// Folder of the game [default: found through Steam or Windows]
    #[arg(long)]
    game: Option<PathBuf>,
    /// Avatars to convert: .sona files or avatar folders [default: all in the Sona folder]
    avatars: Vec<PathBuf>,
}

/// Tells the mod the number of the newest index.
const NOTE: &str = "SonaIndex.int";

/// What the mod learns about a converted avatar before it loads the package.
struct Listed {
    id: String,
    name: String,
    package: String,
}

fn main() -> Result<()> {
    let arguments = Arguments::parse();
    let folder = match arguments.game {
        Some(folder) => game::within(&folder).with_context(|| format!("POSTAL 2 is not in {}", folder.display()))?,
        None => game::find()?,
    };
    let game = Game::read(&folder).with_context(|| format!("cannot read the game in {}", folder.display()))?;
    let home = sona_native::default_home().context("this computer has no folder for application data")?;
    let settings = Settings::load(&home.join("settings.json"));
    let avatars = if arguments.avatars.is_empty() { find_avatars(&home.join("avatars"))? } else { arguments.avatars };
    ensure!(!avatars.is_empty(), "there are no avatars in {}", home.join("avatars").display());

    let packages = folder.join("Animations");
    let mut listed = Vec::new();
    for path in &avatars {
        match read(path).and_then(|avatar| convert(&avatar, &game, &settings)) {
            Ok(avatar) => {
                // A package that the game has open cannot be replaced, so every version gets a name of its own.
                let package = format!("Sona_{}_{:08x}", plain(&avatar.id), checksum(&avatar.bytes));
                write(&packages.join(format!("{package}.ukx")), &avatar.bytes)?;
                println!("{}\n{}", avatar.name, avatar.summary);
                listed.push(Listed { id: avatar.id, name: avatar.name, package });
            }
            Err(error) => println!("{}\n  skipped: {error:#}", path.display()),
        }
    }
    if listed.is_empty() {
        bail!("no avatar could be converted");
    }
    let number = write_index(&folder, &listed, &settings)?;
    forget_old(&packages, &listed, number);
    println!(
        "Wrote {} to {}",
        if listed.len() == 1 { "1 avatar".into() } else { format!("{} avatars", listed.len()) },
        packages.display()
    );
    Ok(())
}

fn find_avatars(folder: &Path) -> Result<Vec<PathBuf>> {
    let files = fs::read_dir(folder).with_context(|| format!("cannot read {}", folder.display()))?;
    let is_avatar =
        |path: &PathBuf| path.extension().is_some_and(|extension| extension == "sona") || path.join("sona.json").is_file();
    let mut avatars: Vec<PathBuf> = files.flatten().map(|file| file.path()).filter(is_avatar).collect();
    avatars.sort();
    Ok(avatars)
}

fn read(path: &Path) -> Result<Package> {
    Ok(if path.is_dir() { Package::read_folder(path)? } else { Package::unzip(&fs::read(path)?)? })
}

fn write(path: &Path, bytes: &[u8]) -> Result<()> {
    fs::write(path, bytes)
        .with_context(|| format!("cannot write {}; a game in Program Files takes administrator rights", path.display()))
}

/// Lists the avatars for the mod. The mod reads the number once and then looks whether the next index exists, which is
/// how it notices a new conversion while the game runs.
fn write_index(folder: &Path, listed: &[Listed], settings: &Settings) -> Result<u32> {
    let note = folder.join("System").join(NOTE);
    let last = fs::read_to_string(&note).ok().and_then(|text| text.rsplit_once("Number=")?.1.trim().parse::<u32>().ok());
    let number = last.unwrap_or(0) + 1;
    let column = |value: fn(&Listed) -> &String| listed.iter().map(|avatar| value(avatar).clone()).collect::<Vec<_>>();
    let mut index = Writer::new();
    index.add("Sona.SonaIndex", "Index", |package, object| {
        let values = [
            ("Ids", Value::Texts(&column(|avatar| &avatar.id))),
            ("Titles", Value::Texts(&column(|avatar| &avatar.name))),
            ("Packages", Value::Texts(&column(|avatar| &avatar.package))),
            ("Worn", Value::Text(&settings.avatar)),
            ("Volume", Value::Float(settings.volume)),
            ("OwnHeight", Value::Int((settings.height == Height::Own) as i32)),
        ];
        object.properties(package, &values);
    });
    write(&folder.join("Animations").join(format!("SonaIndex{number}.ukx")), &index.finish())?;
    // Expansions and big mods start from a folder of their own and read notes only from there.
    for system in game::folders(folder, "System").iter().filter(|system| system.join("Default.ini").is_file()) {
        write(&system.join(NOTE), format!("[Sona]\r\nNumber={number}\r\n").as_bytes())?;
    }
    Ok(number)
}

/// Deletes what earlier conversions wrote. Files that the game still uses stay until the next time.
fn forget_old(packages: &Path, listed: &[Listed], number: u32) {
    for path in fs::read_dir(packages).into_iter().flatten().flatten().map(|file| file.path()) {
        let name = path.file_stem().unwrap_or_default().to_string_lossy().into_owned();
        let ours = name.starts_with("Sona_") || name.starts_with("SonaIndex");
        if ours && name != format!("SonaIndex{number}") && listed.iter().all(|avatar| avatar.package != name) {
            let _ = fs::remove_file(path);
        }
    }
}

/// Package names allow only letters, digits and underscores.
fn plain(id: &str) -> String {
    id.chars().map(|c| if c.is_ascii_alphanumeric() { c } else { '_' }).take(40).collect()
}

/// FNV-1a.
fn checksum(bytes: &[u8]) -> u32 {
    bytes.iter().fold(0x811C_9DC5, |hash, byte| (hash ^ *byte as u32).wrapping_mul(0x0100_0193))
}
