//! A `.sona` file is a zip of the author's folder: `sona.json`, the models, sounds and per-game overrides.

use std::collections::BTreeMap;
use std::io::{Cursor, Read, Write};

use serde_json::Value;
use zip::{CompressionMethod, ZipArchive, ZipWriter, write::SimpleFileOptions};

use crate::manifest::{Manifest, merge};
use crate::{Error, Result, limits};

const MANIFEST: &str = "sona.json";

#[derive(Clone, Default)]
pub struct Package {
    pub files: BTreeMap<String, Vec<u8>>,
}

impl Package {
    pub fn unzip(bytes: &[u8]) -> Result<Self> {
        let mut archive = ZipArchive::new(Cursor::new(bytes))?;
        let mut files = BTreeMap::new();
        let mut budget = limits::UNPACKED;
        for i in 0..archive.len() {
            let entry = archive.by_index(i)?;
            if entry.is_dir() {
                continue;
            }
            let name = entry.name()?.into_owned();
            let mut content = Vec::new();
            entry.take(budget + 1).read_to_end(&mut content)?;
            budget = budget.checked_sub(content.len() as u64).ok_or(Error::TooLarge)?;
            files.insert(name, content);
        }
        Ok(Self { files })
    }

    /// The same files always give the same bytes, so a package can be identified by its hash.
    pub fn zip(&self) -> Result<Vec<u8>> {
        let mut writer = ZipWriter::new(Cursor::new(Vec::new()));
        let options = SimpleFileOptions::DEFAULT.compression_method(CompressionMethod::Deflated);
        for (name, content) in &self.files {
            writer.start_file(name.as_str(), options)?;
            writer.write_all(content)?;
        }
        Ok(writer.finish()?.into_inner())
    }

    /// Reads an author's folder, skipping hidden files and built packages.
    #[cfg(not(target_arch = "wasm32"))]
    pub fn read_folder(root: &std::path::Path) -> Result<Self> {
        let mut package = Self::default();
        let mut folders = vec![(root.to_owned(), String::new())];
        while let Some((folder, prefix)) = folders.pop() {
            for entry in std::fs::read_dir(folder)? {
                let entry = entry?;
                let name = entry.file_name().to_string_lossy().into_owned();
                if name.starts_with('.') || name.ends_with(".sona") {
                    continue;
                }
                if entry.file_type()?.is_dir() {
                    folders.push((entry.path(), format!("{prefix}{name}/")));
                } else {
                    package.files.insert(format!("{prefix}{name}"), std::fs::read(entry.path())?);
                }
            }
        }
        Ok(package)
    }

    pub fn file(&self, path: &str) -> Result<&[u8]> {
        self.files.get(path).map(Vec::as_slice).ok_or_else(|| Error::MissingFile(path.to_owned()))
    }

    /// The manifest as one game sees it, with `games/<game>.json` applied.
    pub fn manifest(&self, game: &str) -> Result<Manifest> {
        let mut value = self.json(MANIFEST)?;
        let patch = format!("games/{game}.json");
        if self.files.contains_key(&patch) {
            merge(&mut value, &self.json(&patch)?);
        }
        Manifest::read(&value)
    }

    pub fn set_manifest(&mut self, manifest: &Manifest) {
        self.files.insert(MANIFEST.into(), serde_json::to_vec_pretty(manifest).expect("manifests serialise"));
    }

    fn json(&self, path: &str) -> Result<Value> {
        let text = self.file(path)?;
        if text.len() > limits::MANIFEST {
            return Err(Error::Manifest(format!("{path}: at most 1 MB is allowed")));
        }
        serde_json::from_slice(text).map_err(|e| Error::Manifest(format!("{path}: {e}")))
    }
}
