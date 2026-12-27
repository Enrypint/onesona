//! Runs `studiomdl.exe`, the model compiler that belongs to every game with Valve's Source engine.

use std::collections::BTreeMap;
use std::ffi::OsStr;
use std::fs::{self, File};
use std::path::Path;
use std::process::{Command, Stdio};
use std::thread::sleep;
use std::time::{Duration, Instant};

const PATIENCE: Duration = Duration::from_secs(300);

/// A program that works in the background and leaves the processor to a game that needs it. Windows would open a black window
/// for it when a program without one starts it.
pub fn quiet(program: impl AsRef<OsStr>) -> Command {
    #[allow(unused_mut, reason = "other systems have nothing to change")]
    let mut command = Command::new(program);
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        const CREATE_NO_WINDOW: u32 = 0x0800_0000;
        const BELOW_NORMAL_PRIORITY_CLASS: u32 = 0x0000_4000;
        command.creation_flags(CREATE_NO_WINDOW | BELOW_NORMAL_PRIORITY_CLASS);
    }
    command
}

pub struct Compiler<'a> {
    pub program: &'a Path,
    /// The folder with `gameinfo.txt`. The compiler writes into its `models`.
    pub game: &'a Path,
    pub options: &'a [&'a str],
}

impl Compiler<'_> {
    /// Compiles `<name>.qc` in `folder`, whose `$modelname` is `<model>.mdl`, and takes the resulting files out of the game's
    /// folder. They come by their extension. The report of the compiler stays in `<name>.log`.
    pub fn compile(
        &self,
        folder: &Path,
        name: &str,
        model: &str,
        extensions: &[&str],
        is_cancelled: &dyn Fn() -> bool,
    ) -> Result<BTreeMap<String, Vec<u8>>, String> {
        let log = folder.join(name).with_extension("log");
        let mut command = quiet(self.program);
        command.arg("-game").arg(self.game).args(self.options).arg(format!("{name}.qc"));
        command.current_dir(folder).stdin(Stdio::null()).stderr(Stdio::null());
        let start = |error: std::io::Error| format!("{} does not start: {error}", self.program.display());
        let output = File::create(&log).map_err(|error| error.to_string())?;
        let mut process = command.stdout(output).spawn().map_err(start)?;
        let begin = Instant::now();
        let has_worked = loop {
            if let Some(status) = process.try_wait().map_err(|error| error.to_string())? {
                break status.success();
            }
            if is_cancelled() || begin.elapsed() > PATIENCE {
                let _ = process.kill();
                let _ = process.wait();
                break false;
            }
            sleep(Duration::from_millis(50));
        };

        let built = self.game.join("models").join(model);
        let read = |extension: &&str| Some(((*extension).to_owned(), fs::read(built.with_extension(extension)).ok()?));
        let files: BTreeMap<String, Vec<u8>> = extensions.iter().filter_map(read).collect();
        let _ = built.parent().map(fs::remove_dir_all);
        if !has_worked || files.values().filter(|content| !content.is_empty()).count() < extensions.len() {
            return Err(complaint(&String::from_utf8_lossy(&fs::read(&log).unwrap_or_default())));
        }
        Ok(files)
    }
}

/// The first error in the compiler's output. What follows it only says that it gave up.
fn complaint(log: &str) -> String {
    let error = log.lines().find_map(|line| Some(line.split_once("ERROR:")?.1.trim())).filter(|error| !error.is_empty());
    format!("The game's model compiler failed: {}", error.unwrap_or("it gave no reason."))
}
