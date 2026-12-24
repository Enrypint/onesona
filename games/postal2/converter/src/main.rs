//! `sona-postal2`: converts Sona avatars into packages that POSTAL 2 can load.

use std::path::PathBuf;

use anyhow::{Context, Result, ensure};
use clap::Parser;
use sona_native::settings::Settings;
use sona_postal2::{convert_all, find, find_avatars, packages, within};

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

fn main() -> Result<()> {
    let arguments = Arguments::parse();
    let folder = match arguments.game {
        Some(folder) => within(&folder).with_context(|| format!("POSTAL 2 is not in {}", folder.display()))?,
        None => find()?,
    };
    let home = sona_native::default_home().context("this computer has no folder for application data")?;
    let settings = Settings::load(&home.join("settings.json"));
    let avatars = if arguments.avatars.is_empty() { find_avatars(&home.join("avatars"))? } else { arguments.avatars };
    ensure!(!avatars.is_empty(), "there are no avatars in {}", home.join("avatars").display());

    let count = convert_all(&folder, &avatars, &settings, &mut |path, result| match result {
        Ok(avatar) => println!("{}\n{}", avatar.name, avatar.summary),
        Err(error) => println!("{}\n  skipped: {error:#}", path.display()),
    })?;
    let avatars = if count == 1 { "1 avatar".into() } else { format!("{count} avatars") };
    println!("Wrote {avatars} to {}", packages(&folder).display());
    Ok(())
}
