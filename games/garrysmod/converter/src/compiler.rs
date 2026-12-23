//! Runs `studiomdl.exe`, the model compiler that comes with the game.

use std::collections::BTreeMap;
use std::fs::{self, File};
use std::os::windows::process::CommandExt;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::thread::sleep;
use std::time::{Duration, Instant};

use crate::job::{Stop, Watch};
use crate::source::Kind;

const NO_WINDOW: u32 = 0x0800_0000;
const PATIENCE: Duration = Duration::from_secs(300);

/// The folder of the running game, which contains `bin` and `garrysmod`.
pub fn game_folder() -> Option<PathBuf> {
    let exe = std::env::current_exe().ok()?;
    exe.ancestors().find(|folder| folder.join("garrysmod/gameinfo.txt").is_file()).map(Path::to_owned)
}

/// Compiles `<kind>.qc` in `folder` and takes the resulting files out of the game's own folder.
pub fn compile(game: &Path, folder: &Path, id: &str, kind: Kind, watch: &Watch) -> Result<BTreeMap<String, Vec<u8>>, Stop> {
    let compiler =
        ["bin/win64/studiomdl.exe", "bin/studiomdl.exe"].map(|path| game.join(path)).into_iter().find(|path| path.is_file());
    let compiler =
        compiler.ok_or("The game's model compiler, bin/win64/studiomdl.exe, is missing. Verify the game's files in Steam.")?;
    let log = folder.join(kind.name()).with_extension("log");
    let mut process = Command::new(compiler)
        .arg("-game")
        .arg(game.join("garrysmod"))
        // Without Perforce, and without the files for DirectX 8 that the game never reads.
        .args(["-nop4", "-fastbuild"])
        .arg(format!("{}.qc", kind.name()))
        .current_dir(folder)
        .stdin(Stdio::null())
        .stderr(Stdio::null())
        .stdout(File::create(&log)?)
        .creation_flags(NO_WINDOW)
        .spawn()?;
    let start = Instant::now();
    let has_worked = loop {
        if let Some(status) = process.try_wait()? {
            break status.success();
        }
        if watch.check().is_err() || start.elapsed() > PATIENCE {
            let _ = process.kill();
            let _ = process.wait();
            break false;
        }
        sleep(Duration::from_millis(50));
    };

    // Arms have no ragdoll.
    let extensions = if kind == Kind::Arms { &["mdl", "vvd", "dx90.vtx"][..] } else { &["mdl", "vvd", "dx90.vtx", "phy"] };
    let models = game.join("garrysmod/models/sona").join(id);
    let names = extensions.iter().map(|extension| format!("{}.{extension}", kind.name()));
    let files: BTreeMap<String, Vec<u8>> =
        names.filter_map(|name| Some((format!("models/sona/{id}/{name}"), fs::read(models.join(&name)).ok()?))).collect();
    let _ = fs::remove_dir_all(&models);
    watch.check()?;
    if !has_worked || files.values().filter(|content| !content.is_empty()).count() < extensions.len() {
        return Err(complaint(&String::from_utf8_lossy(&fs::read(&log).unwrap_or_default())).into());
    }
    Ok(files)
}

/// The first error in the compiler's output. What follows it only says that it gave up.
fn complaint(log: &str) -> String {
    let error = log.lines().find_map(|line| Some(line.split_once("ERROR:")?.1.trim())).filter(|error| !error.is_empty());
    format!("The game's model compiler failed: {}", error.unwrap_or("it gave no reason."))
}
