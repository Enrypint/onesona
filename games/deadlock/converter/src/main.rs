//! `sona-deadlock`: puts Sona avatars on Deadlock heroes.

use std::fs;
use std::path::{Path, PathBuf};

use anyhow::{Context, Result};
use clap::{Args, Parser, Subcommand};
use sona_deadlock::hero::Hero;
use sona_deadlock::tools::Tools;
use sona_deadlock::{Options, Step, build, install, read};

/// Puts Sona avatars on Deadlock heroes.
#[derive(Parser)]
#[command(name = "sona-deadlock", version, arg_required_else_help = true)]
struct Arguments {
    #[command(subcommand)]
    command: Command,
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
        /// Size of the avatar's head, compared to the rest
        #[arg(long, default_value_t = 1.0)]
        head: f32,
        /// Keeps ears, tails and cloth still
        #[arg(long)]
        still: bool,
        /// Scales larger textures down to this many pixels
        #[arg(long, default_value_t = Options::default().max_texture)]
        textures: u32,
        /// Where to write the archive [default: <avatar>_<hero>_dir.vpk]
        #[arg(short, long)]
        output: Option<PathBuf>,
    },
    /// Copies a .vpk into the game, in the place of the older one for the same hero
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
    let kept = home.join("deadlock");
    fs::create_dir_all(&kept)?;
    let heroes = || Hero::here(&tools, &kept);
    match command {
        Command::Heroes => {
            for hero in heroes()? {
                println!("{:<16}{}", hero.id, hero.name);
            }
            Ok(())
        }
        Command::Build { avatar, hero, toggles, head, still, textures, output } => {
            let hero = Hero::find(heroes()?, &hero)?;
            let package = read(&avatar)?;
            let output = output.unwrap_or_else(|| {
                let name = avatar.file_stem().unwrap_or_default().to_string_lossy();
                PathBuf::from(format!("{name}_{}_dir.vpk", hero.id))
            });
            let toggles = toggles.map(|names| names.iter().map(|name| name.trim().to_owned()).collect::<Vec<_>>());
            let mut progress = |step: Step| println!("{}/{} {}", step as usize + 1, Step::ALL.len(), step.describe());
            let options = Options { head, swing: !still, max_texture: textures };
            build(&tools, &package, &hero, toggles.as_deref(), &options, &output, &mut progress)?;
            println!("Wrote {}. Install it with `sona-deadlock install {0}`.", output.display());
            Ok(())
        }
        Command::Install { file } => put(&tools, &file),
    }
}

fn put(tools: &Tools, file: &Path) -> Result<()> {
    println!("Installed as {}", install::install(tools, file)?.display());
    if !install::is_searched(tools)? {
        println!("The game does not look there yet. The README says which lines to add to gameinfo.gi.");
    }
    Ok(())
}
