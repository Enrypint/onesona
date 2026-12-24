//! The command line that all of these games share.

use std::path::PathBuf;

use anyhow::{Context, Result};
use clap::{Args, Parser, Subcommand};

use crate::game::{Game, Tools};
use crate::{Step, read};

#[derive(Parser)]
#[command(version, arg_required_else_help = true)]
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
    /// Valve's studiomdl.exe [default: found through Steam]
    #[arg(long, global = true)]
    compiler: Option<PathBuf>,
}

#[derive(Subcommand)]
enum Command {
    /// Lists whom an avatar can replace
    Characters,
    /// Builds an avatar in the place of a character into one .vpk
    Build {
        /// A .sona file or an avatar folder
        avatar: PathBuf,
        #[arg(long = "as")]
        character: String,
        /// Names of the toggles that are on, with commas; all others are off [default: as the avatar says]
        #[arg(long, value_delimiter = ',')]
        toggles: Option<Vec<String>>,
        /// Where to write the archive [default: <avatar>_<character>.vpk]
        #[arg(short, long)]
        output: Option<PathBuf>,
    },
    /// Copies a .vpk to where the game looks for it
    Install { file: PathBuf },
}

pub fn run(game: &Game) -> Result<()> {
    let Arguments { command, places } = Arguments::parse();
    let home = sona_native::default_home().context("this computer has no folder for application data")?;
    let known = Tools::load(&home, game);
    let tools = known.clone().renamed(Tools { game: places.game, compiler: places.compiler });
    if tools != known {
        tools.save(&home, game)?;
    }
    match command {
        Command::Characters => {
            game.characters()?.iter().for_each(|character| println!("{:<16}{}", character.id, character.name));
        }
        Command::Build { avatar, character, toggles, output } => {
            let character = game.character(&character)?;
            let package = read(&avatar)?;
            let output = output.unwrap_or_else(|| {
                let name = avatar.file_stem().unwrap_or_default().to_string_lossy();
                PathBuf::from(format!("{name}_{}.vpk", character.id))
            });
            let toggles = toggles.map(|names| names.iter().map(|name| name.trim().to_owned()).collect::<Vec<_>>());
            let mut progress = |step: Step| println!("{}/{} {}", step as usize + 1, Step::ALL.len(), step.describe());
            game.build(&tools, &package, &character, toggles.as_deref(), &output, &mut progress)?;
            println!("Wrote {}. Put it into the game with `install {0}`.", output.display());
        }
        Command::Install { file } => {
            let installed = game.install(&tools, &file)?;
            println!("Installed as {}", installed.file.display());
            for rival in &installed.rivals {
                println!("{} also replaces {}. Keep only one of them.", rival.display(), installed.character.name);
            }
        }
    }
    Ok(())
}
