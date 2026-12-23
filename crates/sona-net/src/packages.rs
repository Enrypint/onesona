//! The relay's folder of packages, each named after its hash.
//!
//! The modification time of a file says when it was last used. There is no index, so nothing can disagree with the disk.

use std::fs::{self, File};
use std::io;
use std::path::{Path, PathBuf};
use std::time::SystemTime;

use axum::body::Body;
use axum::http::StatusCode;
use futures_util::StreamExt;
use sona::protocol::MAX_PACKAGE_BYTES;
use tokio::io::AsyncWriteExt;

use crate::is_hash;

const EXTENSION: &str = "sona";

pub struct Packages {
    folder: PathBuf,
    budget: u64,
}

impl Packages {
    pub fn open(folder: PathBuf, budget: u64) -> io::Result<Self> {
        fs::create_dir_all(&folder)?;
        Ok(Self { folder, budget })
    }

    /// Finds a package and marks it as used.
    pub fn find(&self, hash: &str) -> Option<PathBuf> {
        let path = self.path(hash)?;
        File::options().write(true).open(&path).and_then(|file| file.set_modified(SystemTime::now())).ok()?;
        Some(path)
    }

    /// Stores an upload if it is what its hash says.
    pub async fn receive(&self, hash: &str, body: Body) -> Result<(), StatusCode> {
        let path = self.path(hash).ok_or(StatusCode::BAD_REQUEST)?;
        // An upload that breaks off deletes itself. One that a crash leaves behind is evicted like a package.
        let upload = tempfile::Builder::new().suffix(&format!(".{EXTENSION}")).tempfile_in(&self.folder).map_err(broken)?;
        let (file, upload) = upload.into_parts();
        let mut file = tokio::fs::File::from_std(file);
        let mut hasher = blake3::Hasher::new();
        let mut chunks = body.into_data_stream();
        while let Some(chunk) = chunks.next().await {
            let chunk = chunk.map_err(|_| StatusCode::BAD_REQUEST)?;
            hasher.update(&chunk);
            if hasher.count() > MAX_PACKAGE_BYTES as u64 {
                return Err(StatusCode::PAYLOAD_TOO_LARGE);
            }
            file.write_all(&chunk).await.map_err(broken)?;
        }
        file.flush().await.map_err(broken)?;
        drop(file);
        if hasher.finalize().to_hex().as_str() != hash {
            return Err(StatusCode::UNPROCESSABLE_ENTITY);
        }
        upload.persist(path).map_err(broken)?;
        let (folder, budget) = (self.folder.clone(), self.budget);
        tokio::task::spawn_blocking(move || evict(&folder, budget)).await.map_err(broken)?.map_err(broken)
    }

    fn path(&self, hash: &str) -> Option<PathBuf> {
        is_hash(hash).then(|| self.folder.join(hash).with_extension(EXTENSION))
    }
}

/// Deletes the least recently used packages until the rest fits the budget.
fn evict(folder: &Path, budget: u64) -> io::Result<()> {
    let mut packages = Vec::new();
    for entry in fs::read_dir(folder)? {
        let path = entry?.path();
        // Another upload may be evicting at the same time, so a file can be gone by now.
        if let (Some(true), Ok(data)) = (path.extension().map(|extension| extension == EXTENSION), path.metadata()) {
            packages.push((data.modified()?, data.len(), path));
        }
    }
    packages.sort();
    let mut total: u64 = packages.iter().map(|(_, size, _)| size).sum();
    for (_, size, path) in packages {
        if total <= budget {
            break;
        }
        let _ = fs::remove_file(path);
        total -= size;
    }
    Ok(())
}

fn broken<E>(_: E) -> StatusCode {
    StatusCode::INTERNAL_SERVER_ERROR
}
