//! `sona`: creates, checks and builds avatars.

use std::fs;
use std::path::{Path, PathBuf};

use anyhow::{Context, Result, ensure};
use clap::{Parser, Subcommand};
use sona::{Avatar, Package, check::check, import};

#[derive(Parser)]
#[command(name = "sona", version, about = "Creates, checks and builds Sona avatars")]
struct Arguments {
    #[command(subcommand)]
    command: Command,
}

#[derive(Subcommand)]
enum Command {
    /// Starts an avatar folder from a .vrm or .glb model
    New { model: PathBuf, folder: PathBuf },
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
        Command::New { model, folder } => new(&model, &folder),
        Command::Build { folder, output } => build(&folder, output.unwrap_or_else(|| folder.with_extension("sona"))),
    }
}

fn new(model: &Path, folder: &Path) -> Result<()> {
    ensure!(!folder.exists(), "{} already exists", folder.display());
    let bytes = fs::read(model).with_context(|| format!("cannot read {}", model.display()))?;
    let file = model.file_name().context("the model has no file name")?.to_string_lossy().into_owned();
    let mut manifest = import::describe(&bytes)?;
    let stem = model.file_stem().unwrap_or_default().to_string_lossy().to_lowercase().replace(' ', "-");
    manifest.id = format!("local.{stem}");
    if manifest.name.is_empty() {
        manifest.name = stem;
    }
    manifest.model = file.clone();

    let mut package = Package::default();
    package.files.insert(file, bytes);
    package.set_manifest(&manifest);
    Avatar::load(&package, "", u32::MAX)?;
    fs::create_dir_all(folder)?;
    for (name, content) in &package.files {
        fs::write(folder.join(name), content)?;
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
