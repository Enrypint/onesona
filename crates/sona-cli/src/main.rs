//! `sona`: creates, checks and builds avatars.

use std::fs;
use std::path::{Path, PathBuf};

use anyhow::{Context, Result, bail, ensure};
use clap::{Parser, Subcommand};
use sona::{Avatar, Package, check::check};
use sona_convert::Answer;

#[derive(Parser)]
#[command(name = "sona", version, about = "Creates, checks and builds Sona avatars")]
struct Arguments {
    #[command(subcommand)]
    command: Command,
}

#[derive(Subcommand)]
enum Command {
    /// Starts an avatar folder from a model: .vrm, .glb, .fbx, .unitypackage, .blend, or a folder, .zip, .7z or .rar with one of them
    New {
        model: PathBuf,
        folder: PathBuf,
        /// Which of several models to take. For one of several packages, name the package first and then the model
        #[arg(short, long)]
        which: Vec<String>,
    },
    /// Checks an avatar folder and packs it into a .sona file
    Build {
        folder: PathBuf,
        /// Where to write the package [default: <folder>.sona]
        #[arg(short, long)]
        output: Option<PathBuf>,
    },
}

fn main() -> Result<()> {
    match Arguments::parse().command {
        Command::New { model, folder, which } => new(model, &folder, &which),
        Command::Build { folder, output } => build(&folder, output.unwrap_or_else(|| folder.with_extension("sona"))),
    }
}

fn new(model: PathBuf, folder: &Path, which: &[String]) -> Result<()> {
    ensure!(!folder.exists(), "{} already exists", folder.display());
    let opened = match sona_convert::open(std::slice::from_ref(&model), which)
        .with_context(|| format!("cannot open {}", model.display()))?
    {
        Answer::Avatar(opened) => opened,
        Answer::Choose(names) => bail!("there are several, name one with --which: {}", names.join(", ")),
    };
    Avatar::load(&opened.package, "", u32::MAX)?;
    for (name, content) in &opened.package.files {
        let file = folder.join(name);
        fs::create_dir_all(file.parent().unwrap_or(folder))?;
        fs::write(file, content)?;
    }
    for name in opened.missing {
        println!("The texture {name} was not found. Put it beside the model and start again.");
    }
    println!("Created {}. Describe the avatar in sona.json, then run `sona build {0}`.", folder.display());
    Ok(())
}

fn build(folder: &Path, output: PathBuf) -> Result<()> {
    let package = Package::read_folder(folder).with_context(|| format!("cannot read {}", folder.display()))?;
    let avatar = Avatar::load(&package, "", u32::MAX)?;
    for file in package.files.keys() {
        if let Some(game) = file.strip_prefix("games/").and_then(|file| file.strip_suffix(".json")) {
            Avatar::load(&package, game, 1).with_context(|| format!("in {file}"))?;
        }
    }
    let bytes = package.zip()?;
    fs::write(&output, &bytes).with_context(|| format!("cannot write {}", output.display()))?;

    let model = &avatar.model;
    println!("{} {}", avatar.manifest.name, avatar.manifest.version);
    println!("  {} triangles, {} bones, {} materials", model.indices.len() / 3, model.bones.len(), model.materials.len());
    println!("  {} toggles, {} reactions", avatar.toggles.len(), avatar.reactions.len());
    for problem in check(&avatar, "") {
        println!("  {}: {}", problem.at.join("."), problem.message);
    }
    println!("Wrote {} ({:.1} MB)", output.display(), bytes.len() as f64 / 1e6);
    Ok(())
}
