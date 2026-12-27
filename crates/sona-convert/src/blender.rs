//! Opens `.blend` files, which only Blender itself can read, with the Blender that is installed on this computer.

use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::thread;
use std::time::{Duration, Instant};

use serde_json::Value;

use crate::Files;
use crate::scene::{Alpha, Scene};
use crate::{Error, Result, fbx};

const SCRIPT: &str = include_str!("export.py");
const PATIENCE: Duration = Duration::from_secs(600);

pub fn read(path: &str, files: &mut Files) -> Result<Scene> {
    let blender = find().ok_or(Error::NoBlender)?;
    let work = tempfile::tempdir()?;
    let script = work.path().join("export.py");
    fs::write(&script, SCRIPT)?;
    let out = work.path().join("out");
    fs::create_dir(&out)?;
    let place = match files.place(path) {
        // Pictures are found from where the file lies.
        Some(place) => std::path::absolute(place)?,
        None => {
            let place = work.path().join("model.blend");
            fs::write(&place, files.read(path)?)?;
            place
        }
    };
    run(&blender, &place, &script, &out, work.path())?;

    let failed = |what: &str| Error::Blender(what.to_owned());
    let model = fs::read(out.join("model.fbx")).map_err(|_| failed("it wrote no model"))?;
    let notes: Value = serde_json::from_slice(&fs::read(out.join("notes.json"))?).map_err(|error| failed(&error.to_string()))?;
    let model_path = format!("{path}/model.fbx");
    files.keep(&model_path, model);
    let mut scene = fbx::read(&model_path, files)?;
    for node in &mut scene.nodes {
        node.is_hidden = notes["hidden"].as_array().is_some_and(|hidden| hidden.iter().any(|name| *name == *node.name));
    }
    for material in &mut scene.materials {
        let note = &notes["materials"][&material.name];
        if note.is_null() {
            continue;
        }
        let mut picture = |key: &str| {
            if let Some(name) = note[key]["missing"].as_str() {
                return Some(files.picture(name, "").unwrap_or_else(|| name.to_owned()));
            }
            let name = note[key]["file"].as_str()?;
            let place = format!("{path}/{name}");
            files.keep(&place, fs::read(out.join(name)).ok()?);
            Some(place)
        };
        let number = |value: &Value| value.as_f64().unwrap_or(1.0).clamp(0.0, 1.0) as f32;
        material.texture = picture("texture");
        material.glow_textures = picture("glow_texture").into_iter().collect();
        material.normal_texture = picture("normal_texture");
        let color = std::array::from_fn(|i| number(&note["color"][i]));
        material.color = if material.texture.is_some() { [1.0, 1.0, 1.0, color[3]] } else { color };
        material.glow = if note["glow"].is_array() { std::array::from_fn(|i| number(&note["glow"][i])) } else { [0.0; 3] };
        material.alpha = Some(if note["alpha"] == true { Alpha::Blend } else { Alpha::Opaque });
        material.is_double_sided = note["double"] == true;
    }
    Ok(scene)
}

fn run(blender: &Path, file: &Path, script: &Path, out: &Path, work: &Path) -> Result<()> {
    let log = work.join("log.txt");
    let writer = fs::File::create(&log)?;
    let mut command = Command::new(blender);
    command
        // The file may come from a stranger, so its own scripts stay asleep.
        .args(["--background", "--factory-startup", "--disable-autoexec", "--python-exit-code", "1"])
        .arg(file)
        .arg("--python")
        .arg(script)
        .arg("--")
        .arg(out)
        .current_dir(work)
        .stdin(Stdio::null())
        .stdout(writer.try_clone()?)
        .stderr(writer);
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        const CREATE_NO_WINDOW: u32 = 0x0800_0000;
        command.creation_flags(CREATE_NO_WINDOW);
    }
    let mut child = command.spawn().map_err(|error| Error::Blender(error.to_string()))?;
    let start = Instant::now();
    let status = loop {
        match child.try_wait()? {
            Some(status) => break status,
            None if start.elapsed() > PATIENCE => {
                let _ = child.kill();
                let _ = child.wait();
                return Err(Error::Blender("it took longer than ten minutes".into()));
            }
            None => thread::sleep(Duration::from_millis(100)),
        }
    };
    if status.success() {
        return Ok(());
    }
    // The last line of a report from Python says what went wrong.
    let log = String::from_utf8_lossy(&fs::read(log)?).into_owned();
    let reason = log.lines().rev().find(|line| line.contains("Error")).unwrap_or("it stopped without a word");
    Err(Error::Blender(reason.trim().to_owned()))
}

/// The small picture that Blender keeps at the beginning of a file, as PNG. Files that were saved compressed do not show it.
pub fn thumbnail(file: &[u8]) -> Option<Vec<u8>> {
    let number = |at: usize| Some(i32::from_le_bytes(file.get(at..at + 4)?.try_into().ok()?));
    let rest = file.strip_prefix(b"BLENDER")?;
    // Since Blender 5, the length of the head stands behind the name, and the heads of the blocks are larger.
    let (mut at, head, length_at) = if rest.starts_with(b"17-") { (17, 32, 16) } else { (12, 24, 4) };
    if head == 24 && !rest.starts_with(b"-v") {
        return None;
    }
    for _ in 0..64 {
        let length = usize::try_from(number(at + length_at)?).ok()?;
        if file.get(at..at + 4)? == b"TEST" {
            let size = |at| u32::try_from(number(at)?).ok().filter(|size| (1..=1024).contains(size));
            let (width, height) = (size(at + head)?, size(at + head + 4)?);
            let pixels = file.get(at + head + 8..)?.get(..(width * height * 4) as usize)?;
            // The first line is at the bottom.
            let mut picture = image::RgbaImage::from_raw(width, height, pixels.to_vec())?;
            image::imageops::flip_vertical_in_place(&mut picture);
            let mut bytes = std::io::Cursor::new(Vec::new());
            picture.write_to(&mut bytes, image::ImageFormat::Png).ok()?;
            return Some(bytes.into_inner());
        }
        at = at.checked_add(head)?.checked_add(length)?;
    }
    None
}

/// The newest Blender on this computer.
pub fn find() -> Option<PathBuf> {
    let name = if cfg!(windows) { "blender.exe" } else { "blender" };
    let mut found: Vec<PathBuf> = Vec::new();
    #[cfg(windows)]
    found.extend(registered());
    let programs = ["ProgramFiles", "ProgramFiles(x86)"].iter().filter_map(std::env::var_os).map(PathBuf::from);
    for programs in programs {
        found.push(programs.join("Blender").join(name));
        found.push(programs.join("Steam/steamapps/common/Blender").join(name));
        let versions = programs.join("Blender Foundation").read_dir().into_iter().flatten().flatten();
        let mut versions: Vec<PathBuf> = versions.map(|version| version.path().join(name)).collect();
        versions.sort_by_key(|path| std::cmp::Reverse(version(path)));
        found.extend(versions);
    }
    found.extend(std::env::split_paths(&std::env::var_os("PATH").unwrap_or_default()).map(|folder| folder.join(name)));
    found.push("/Applications/Blender.app/Contents/MacOS/Blender".into());
    found.push("/snap/bin/blender".into());
    found.into_iter().find(|path| path.is_file())
}

/// `Blender 4.10` is newer than `Blender 4.9`.
fn version(path: &Path) -> Vec<u32> {
    let name = path.parent().and_then(Path::file_name).unwrap_or_default().to_string_lossy().into_owned();
    name.split(|letter: char| !letter.is_ascii_digit()).filter_map(|number| number.parse().ok()).collect()
}

/// The program that opens `.blend` files with a double click.
#[cfg(windows)]
fn registered() -> Vec<PathBuf> {
    use winreg::RegKey;
    use winreg::enums::HKEY_CLASSES_ROOT;
    let classes = RegKey::predef(HKEY_CLASSES_ROOT);
    let kind = classes.open_subkey(".blend").and_then(|key| key.get_value::<String, _>(""));
    let command = kind.and_then(|kind| classes.open_subkey(format!("{kind}\\shell\\open\\command"))?.get_value::<String, _>(""));
    let quoted = command.ok().and_then(|command| Some(command.split('"').nth(1)?.to_owned()));
    // Blender's launcher ends at once and leaves the work to another program.
    let folder = quoted.and_then(|program| Some(PathBuf::from(program).parent()?.join("blender.exe")));
    folder.into_iter().collect()
}
