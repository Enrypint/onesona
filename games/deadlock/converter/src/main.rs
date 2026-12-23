//! `sona-deadlock`: puts Sona avatars on Deadlock heroes.

use std::path::{Path, PathBuf};

use anyhow::{Context, Result};
use clap::{Args, Parser, Subcommand};
use sona_deadlock::hero::Hero;
use sona_deadlock::tools::Tools;
use sona_deadlock::{Step, build, install, page, read};

/// Puts Sona avatars on Deadlock heroes.
#[derive(Parser)]
#[command(name = "sona-deadlock", version)]
struct Arguments {
    /// Without a command, a page opens in the browser to choose everything there
    #[command(subcommand)]
    command: Option<Command>,
    #[command(flatten)]
    places: Places,
}

/// Where the tools are. Each is remembered, so name it once.
#[derive(Args)]
struct Places {
    /// Folder of the game [default: found through Steam]
    #[arg(long, global = true)]
    game: Option<PathBuf>,
    /// Source2Viewer-CLI.exe, or its folder
    #[arg(long, global = true)]
    viewer: Option<PathBuf>,
    /// Folder of CSDK 13, which contains `content` and `game`
    #[arg(long, global = true)]
    csdk: Option<PathBuf>,
}

#[derive(Subcommand)]
enum Command {
    /// Lists the heroes an avatar can replace
    Heroes,
    /// Builds an avatar on a hero into one .vpk
    Build {
        /// A .sona file or an avatar folder
        avatar: PathBuf,
        #[arg(long)]
        hero: String,
        /// Names of the toggles that are on, with commas; all others are off [default: as the avatar says]
        #[arg(long, value_delimiter = ',')]
        toggles: Option<Vec<String>>,
        /// Where to write the archive [default: <avatar>_<hero>_dir.vpk]
        #[arg(short, long)]
        output: Option<PathBuf>,
    },
    /// Copies a .vpk into the first free place of the game's addons folder
    Install { file: PathBuf },
}

fn main() -> Result<()> {
    let Arguments { command, places } = Arguments::parse();
    let home = sona_native::default_home().context("this computer has no folder for application data")?;
    let known = Tools::load(&home);
    let tools = known.clone().renamed(Tools { game: places.game, viewer: places.viewer, csdk: places.csdk });
    if tools != known {
        tools.save(&home)?;
    }
    match command {
        None => page::serve(&home, open),
        Some(Command::Heroes) => list(),
        Some(Command::Build { avatar, hero, toggles, output }) => {
            let hero = Hero::find(&hero)?;
            let package = read(&avatar)?;
            let output = output.unwrap_or_else(|| {
                let name = avatar.file_stem().unwrap_or_default().to_string_lossy();
                PathBuf::from(format!("{name}_{}_dir.vpk", hero.id))
            });
            let toggles = toggles.map(|names| names.iter().map(|name| name.trim().to_owned()).collect::<Vec<_>>());
            let mut progress = |step: Step| println!("{}/{} {}", step as usize + 1, Step::ALL.len(), step.describe());
            build(&tools, &package, &hero, toggles.as_deref(), &output, &mut progress)?;
            println!("Wrote {}. Install it with `sona-deadlock install {0}`.", output.display());
            Ok(())
        }
        Some(Command::Install { file }) => put(&tools, &file),
    }
}

/// Opens the page in the player's browser. If that fails, the address is there to copy.
fn open(address: &str) {
    println!("The page is at {address}\nClose this window when you are done.");
    let mut browser = std::process::Command::new(if cfg!(windows) { "cmd" } else { "xdg-open" });
    let _ = if cfg!(windows) { browser.args(["/c", "start", "", address]) } else { browser.arg(address) }.spawn();
}

fn list() -> Result<()> {
    for hero in Hero::all()? {
        println!("{:<16}{}", hero.id, hero.name);
    }
    Ok(())
}

fn put(tools: &Tools, file: &Path) -> Result<()> {
    let installed = install::install(tools, file)?;
    println!("Installed as {}", installed.file.display());
    for rival in &installed.rivals {
        let loser = if installed.wins(rival) { "yours wins" } else { "that one wins, so yours will not show" };
        println!("{} also replaces {}: {loser}. Keep only one of them.", rival.display(), installed.hero.name);
    }
    if !installed.is_searched {
        println!("The game does not look into its addons folder yet. The README says which line to add to gameinfo.gi.");
    }
    Ok(())
}
