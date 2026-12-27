//! Decides whether the games can use an upload, by opening it the way they do.
//!
//! Strangers send these files. They are opened in a process of their own, so that one made to fill the memory, to run for ever
//! or to crash whoever reads it does not reach the relay.

use std::io::Read;
use std::path::Path;
use std::process::Stdio;
use std::sync::Arc;
use std::time::Duration;
use std::{fs, io};

use glam::{Mat3, Mat4};
use lzma_rust2::LzmaReader;
use sona::protocol::MAX_PACKAGE_BYTES;
use sona::{Avatar, Basis, HUMAN_BONES, Instance, Package, Rig};
use tokio::process::Command;
use tokio::time::timeout;

/// Most memory for opening a package. A package that needs more would be a danger to the games too.
pub const MEMORY: usize = 512 << 20;
/// The largest avatars need less than one second.
const TIME: Duration = Duration::from_secs(10);

/// Only the size of textures in the games depends on this, and the check needs none of it.
const TEXTURE_SIZE: u32 = 64;
const FRAMES: usize = 100;

/// An avatar that was converted for Garry's Mod comes as LZMA, the way that game unpacks it. A `.sona` never begins like this.
const PACKED: u8 = 0x5D;
/// Most memory for unpacking, in KB.
const WINDOW: u32 = 32 << 10;
const ARCHIVE: &[u8] = b"GMAD\x03";
const ARCHIVE_FILES: [&str; 9] = ["mdl", "vvd", "vtx", "phy", "vmt", "vtf", "wav", "ogg", "mp3"];

/// Runs `program check <upload>` with a limit on time. The program limits its memory itself.
pub async fn in_own_process(program: &Path, upload: &Path) -> io::Result<Result<(), String>> {
    let mut command = Command::new(program);
    command.arg("check").arg(upload).stderr(Stdio::null()).kill_on_drop(true);
    let Ok(output) = timeout(TIME, command.output()).await else { return Ok(Err("it takes too long to open".into())) };
    let output = output?;
    Ok(match output.status.code() {
        Some(0) => Ok(()),
        Some(1) => Err(String::from_utf8_lossy(&output.stdout).trim().to_owned()),
        _ => Err("it is damaged or needs too much memory".into()),
    })
}

/// Opens a package as each game that it has changes for, and plays it for a moment.
pub fn check(upload: &Path) -> Result<(), String> {
    let bytes = fs::read(upload).map_err(|error| error.to_string())?;
    if bytes.first() == Some(&PACKED) {
        let archive = unpack(&bytes);
        let files = archive.as_ref().and_then(|archive| archive.strip_prefix(ARCHIVE));
        return files.and_then(check_archive).ok_or_else(|| "it is not an avatar for Garry's Mod".into());
    }
    let package = Package::unzip(&bytes).map_err(|error| error.to_string())?;
    let games = package.files.keys().filter_map(|path| path.strip_prefix("games/")?.strip_suffix(".json"));
    let rig = Arc::new(Rig::new(Basis { axes: Mat3::IDENTITY, meters_per_unit: 1.0 }, &[None; HUMAN_BONES]));
    for game in games.chain([""]) {
        let avatar = Avatar::load(&package, game, TEXTURE_SIZE).map_err(|error| error.to_string())?;
        let mut instance = Instance::new(Arc::new(avatar), rig.clone());
        (0..FRAMES).for_each(|_| instance.update(None, Mat4::IDENTITY, 1.0 / 30.0));
        if !instance.vertices().iter().flat_map(|vertex| vertex.position).all(f32::is_finite) {
            return Err("it has numbers that make no sense".into());
        }
    }
    Ok(())
}

/// The game makes room for as many bytes as the header promises, so that number has to be true and within the limit.
fn unpack(bytes: &[u8]) -> Option<Vec<u8>> {
    let size = u64::from_le_bytes(bytes.get(5..13)?.try_into().ok()?);
    if size > MAX_PACKAGE_BYTES as u64 {
        return None;
    }
    let mut archive = Vec::new();
    LzmaReader::new_mem_limit(bytes, WINDOW, None).ok()?.read_to_end(&mut archive).ok()?;
    (archive.len() as u64 == size).then_some(archive)
}

/// The game would also mount an archive with scripts or with files of the game itself, so only the files of one avatar pass.
fn check_archive(bytes: &[u8]) -> Option<()> {
    // The author's Steam id, the time and an empty list of required content.
    let mut rest = bytes.get(17..)?;
    for _title_description_author in 0..3 {
        read_text(&mut rest)?;
    }
    rest = rest.get(4..)?;
    let mut avatar = None;
    let mut size = 0u64;
    while rest.split_off(..4)? != [0; 4] {
        let path = read_text(&mut rest)?;
        let (folder, file) = path.rsplit_once('/')?;
        let (name, extension) = file.rsplit_once('.')?;
        let id = match extension {
            "json" => (folder == "data_static/sona").then_some(name),
            _ => ["models/sona/", "materials/models/sona/", "sound/sona/"].iter().find_map(|place| folder.strip_prefix(place)),
        }?;
        let is_known = extension == "json" || ARCHIVE_FILES.contains(&extension);
        let is_plain = file.bytes().all(|byte| byte.is_ascii_alphanumeric() || b"_.".contains(&byte));
        if !is_known || !is_plain || *avatar.get_or_insert(id) != id || !id.bytes().all(|byte| byte.is_ascii_hexdigit()) {
            return None;
        }
        size = size.checked_add(u64::from_le_bytes(rest.split_off(..8)?.try_into().ok()?))?;
        let _checksum = rest.split_off(..4)?;
    }
    // Then come the contents, and a checksum.
    (avatar.is_some() && size.checked_add(4)? == rest.len() as u64).then_some(())
}

fn read_text<'a>(rest: &mut &'a [u8]) -> Option<&'a str> {
    let end = rest.iter().position(|byte| *byte == 0)?;
    let text = rest.split_off(..end)?;
    let _zero = rest.split_off(..1)?;
    std::str::from_utf8(text).ok()
}
