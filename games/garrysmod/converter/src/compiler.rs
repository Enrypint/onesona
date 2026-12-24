//! Finds the running game and the model compiler that comes with it.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use sona_source::compiler::Compiler;

use crate::job::{Stop, Watch};
use crate::source::Kind;

/// The folder of the running game, which contains `bin` and `garrysmod`.
pub fn game_folder() -> Option<PathBuf> {
    let exe = std::env::current_exe().ok()?;
    exe.ancestors().find(|folder| folder.join("garrysmod/gameinfo.txt").is_file()).map(Path::to_owned)
}

/// Compiles `<kind>.qc` in `folder`. The files come under their paths in the game.
pub fn compile(game: &Path, folder: &Path, id: &str, kind: Kind, watch: &Watch) -> Result<BTreeMap<String, Vec<u8>>, Stop> {
    let program =
        ["bin/win64/studiomdl.exe", "bin/studiomdl.exe"].map(|path| game.join(path)).into_iter().find(|path| path.is_file());
    let program =
        program.ok_or("The game's model compiler, bin/win64/studiomdl.exe, is missing. Verify the game's files in Steam.")?;
    // Without Perforce, and without the files for DirectX 8 that the game never reads.
    let compiler = Compiler { program: &program, game: &game.join("garrysmod"), options: &["-nop4", "-fastbuild"] };
    // Arms have no ragdoll.
    let extensions = if kind == Kind::Arms { &["mdl", "vvd", "dx90.vtx"][..] } else { &["mdl", "vvd", "dx90.vtx", "phy"] };
    let model = format!("sona/{id}/{}", kind.name());
    let files = compiler.compile(folder, kind.name(), &model, extensions, &|| watch.check().is_err());
    watch.check()?;
    Ok(files?.into_iter().map(|(extension, content)| (format!("models/{model}.{extension}"), content)).collect())
}
