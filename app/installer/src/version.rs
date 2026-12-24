//! Reads version numbers out of files without starting anything.

use std::fs;
use std::io::Read;
use std::path::Path;

use crate::archive::unpack;

/// The version that a Windows library or a Java archive tells about itself.
pub fn of_file(path: &Path) -> Option<String> {
    let bytes = fs::read(path).ok()?;
    if path.extension()? == "jar" {
        let manifest = unpack(&bytes, "META-INF/MANIFEST.MF").ok()?.into_iter().next()?.1;
        let text = String::from_utf8_lossy(&manifest).into_owned();
        return text.lines().find_map(|line| Some(line.strip_prefix("Implementation-Version:")?.trim().to_owned()));
    }
    // The text after this name in a library's resources, both in UTF-16.
    let name: Vec<u8> = "ProductVersion\0".encode_utf16().flat_map(u16::to_le_bytes).collect();
    let after = bytes.windows(name.len()).position(|window| window == name)? + name.len();
    let units = bytes[after..].as_chunks::<2>().0.iter().map(|unit| u16::from_le_bytes(*unit));
    let text: Vec<u16> = units.skip_while(|unit| *unit == 0).take_while(|unit| *unit != 0).take(64).collect();
    Some(String::from_utf16_lossy(&text))
}

/// The version of a Unity game: the last text that looks like one after the name of the product.
pub fn of_unity(path: &Path) -> Option<String> {
    let mut start = Vec::new();
    fs::File::open(path).ok()?.take(8192).read_to_end(&mut start).ok()?;
    let looks_right = |text: &&[u8]| {
        text.first().is_some_and(u8::is_ascii_digit)
            && text.contains(&b'.')
            && text.iter().all(|byte| byte.is_ascii_alphanumeric() || *byte == b'.')
    };
    // Unity's own version is the first such text in the file, in its header.
    let texts = start.split(|byte| *byte < b' ').filter(looks_right);
    texts.skip(1).last().map(|text| String::from_utf8_lossy(text).into_owned())
}

/// Whether a version is at least as new as another. Everything after a `+` only names the build.
pub fn is_at_least(version: &str, least: &str) -> bool {
    let mut pair = [numbers(version), numbers(least)];
    let length = pair[0].len().max(pair[1].len());
    pair.iter_mut().for_each(|numbers| numbers.resize(length, 0));
    pair[0] >= pair[1]
}

/// Whether a version comes after another.
pub fn is_newer(version: &str, than: &str) -> bool {
    !is_at_least(than, version)
}

fn numbers(version: &str) -> Vec<u32> {
    let version = version.split('+').next().unwrap_or_default();
    version.split(|c: char| !c.is_ascii_digit()).filter_map(|number| number.parse().ok()).collect()
}

#[cfg(test)]
mod tests {
    use super::{is_at_least, of_file, of_unity};

    #[test]
    fn compares_versions() {
        assert!(is_at_least("6.0.0-be.788+5b766a3", "6.0.0-be.788"));
        assert!(is_at_least("0.7.5", "0.7.3") && is_at_least("0.7.3+99", "0.7.3") && is_at_least("1.0", "1.0.0"));
        assert!(!is_at_least("0.6.6", "0.7.3") && !is_at_least("0.4.6f8", "0.4.7") && is_at_least("0.4.7f12", "0.4.7"));
    }

    #[test]
    fn reads_versions() {
        let folder = tempfile::tempdir().unwrap();
        let wide = |text: &str| text.encode_utf16().flat_map(u16::to_le_bytes).collect::<Vec<u8>>();
        let library = folder.path().join("a.dll");
        std::fs::write(&library, [b"MZ".to_vec(), wide("ProductVersion\0\0"), wide("0.7.3\0other")].concat()).unwrap();
        assert_eq!(of_file(&library).as_deref(), Some("0.7.3"));

        let game = folder.path().join("globalgamemanagers");
        let text = b"\0\x0b\x002022.3.62f2\0\0\x05\0\0\0TVGS\x0a\0\0\0Schedule I\0\0\x03\0\0\x001.0\0\x08\0\0\x000.4.7f12\0\x04\0\0\0path";
        std::fs::write(&game, text).unwrap();
        assert_eq!(of_unity(&game).as_deref(), Some("0.4.7f12"));
    }
}
