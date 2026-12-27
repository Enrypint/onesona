//! The list of files at the start of a `.vpk`.

use std::fs;
use std::io::{BufReader, Read};
use std::path::Path;

use anyhow::{Context, Result, ensure};

const SIGNATURE: u32 = 0x55AA_1234;

/// Every file in an archive with its checksum.
pub fn files(archive: &Path) -> Result<Vec<(String, u32)>> {
    let mut file = BufReader::new(fs::File::open(archive)?);
    let mut number = || -> Result<u32> {
        let mut bytes = [0; 4];
        file.read_exact(&mut bytes)?;
        Ok(u32::from_le_bytes(bytes))
    };
    ensure!(number()? == SIGNATURE, "this is not a .vpk file");
    let (version, size) = (number()?, number()?);
    // Version 2 has the sizes of four more sections here.
    for _ in 0..if version == 2 { 4 } else { 0 } {
        number()?;
    }
    let mut directory = Vec::new();
    file.take(size.into()).read_to_end(&mut directory)?;

    // Names are sorted by extension, then by folder. An empty one ends each level.
    let mut list = List { rest: &directory };
    let mut files = Vec::new();
    while let Some(extension) = list.name()? {
        while let Some(folder) = list.name()? {
            while let Some(name) = list.name()? {
                files.push((format!("{folder}/{name}.{extension}"), list.checksum()?));
            }
        }
    }
    Ok(files)
}

struct List<'a> {
    rest: &'a [u8],
}

impl List<'_> {
    fn take(&mut self, length: usize) -> Result<&[u8]> {
        let (taken, rest) = self.rest.split_at_checked(length).context("the archive is cut off")?;
        self.rest = rest;
        Ok(taken)
    }

    fn name(&mut self) -> Result<Option<String>> {
        let length = self.rest.iter().position(|byte| *byte == 0).context("the archive is cut off")?;
        let name = String::from_utf8_lossy(&self.take(length + 1)?[..length]).into_owned();
        Ok((!name.is_empty()).then_some(name))
    }

    /// After a name come 18 bytes about its content. They begin with the checksum and the length of what follows them.
    fn checksum(&mut self) -> Result<u32> {
        let about = self.take(18)?;
        let (checksum, more) = ([about[0], about[1], about[2], about[3]], [about[4], about[5]]);
        self.take(u16::from_le_bytes(more).into())?;
        Ok(u32::from_le_bytes(checksum))
    }
}

#[cfg(test)]
pub mod tests {
    use super::files;

    /// An archive with these files: extension, folder and name. Each brings three bytes of its content along.
    pub fn archive(files: &[[&str; 3]]) -> Vec<u8> {
        let mut directory = Vec::new();
        for [extension, folder, name] in files {
            directory.extend(format!("{extension}\0{folder}\0{name}\0").bytes());
            directory.extend([7, 0, 0, 0, 3, 0]);
            directory.extend([0; 12]);
            directory.extend(b"abc\0\0");
        }
        directory.push(0);
        [&0x55AA_1234u32.to_le_bytes()[..], &[2, 0, 0, 0], &(directory.len() as u32).to_le_bytes(), &[0; 16], &directory].concat()
    }

    #[test]
    fn lists_files_with_their_checksums() {
        let folder = tempfile::tempdir().unwrap();
        let path = folder.path().join("a.vpk");
        let bytes = archive(&[["vmdl_c", "models/haze", "haze"], ["txt", "sona", "haze"]]);
        std::fs::write(&path, &bytes).unwrap();
        assert_eq!(files(&path).unwrap(), [("models/haze/haze.vmdl_c".to_owned(), 7), ("sona/haze.txt".to_owned(), 7)]);
        std::fs::write(&path, &bytes[..60]).unwrap();
        assert!(files(&path).is_err());
    }
}
