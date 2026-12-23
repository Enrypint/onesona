//! Packs files into a `.gma`, the archive the game mounts while it runs.

use std::collections::BTreeMap;

/// The game ignores checksums, so they stay zero.
const CHECKSUM: [u8; 4] = [0; 4];

pub fn pack(title: &str, files: &BTreeMap<String, Vec<u8>>) -> Vec<u8> {
    let mut archive = b"GMAD\x03".to_vec();
    // The Steam id of the author, the time and the list of required content.
    archive.extend([0; 8 + 8 + 1]);
    for text in [title, "{}", "Sona"] {
        archive.extend(text.bytes().filter(|byte| *byte != 0));
        archive.push(0);
    }
    archive.extend(1i32.to_le_bytes());
    for (number, (path, content)) in (1u32..).zip(files) {
        archive.extend(number.to_le_bytes());
        archive.extend(path.to_lowercase().bytes());
        archive.push(0);
        archive.extend((content.len() as i64).to_le_bytes());
        archive.extend(CHECKSUM);
    }
    archive.extend([0; 4]);
    files.values().for_each(|content| archive.extend(content));
    archive.extend(CHECKSUM);
    archive
}
