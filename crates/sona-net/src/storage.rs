//! The relay's packages, each in a file named after its hash, and the hashes that the operator blocked.
//!
//! The modification time of a file says when it was last used. There is no index, so nothing can disagree with the disk, and
//! what the operator does to the folder counts at once.

use std::fs::{self, File};
use std::io;
use std::path::{Path, PathBuf};
use std::sync::Mutex;
use std::time::{Duration, SystemTime};

use axum::body::Body;
use axum::http::StatusCode;
use futures_util::StreamExt;
use sona::protocol::MAX_PACKAGE_BYTES;
use tempfile::NamedTempFile;
use tokio::io::AsyncWriteExt;

use crate::limits::Refusal;
use crate::{check, is_hash};

const EXTENSION: &str = "sona";
/// A package used this recently may be on somebody. The relay marks what players wear more often than that.
const IN_USE: Duration = Duration::from_secs(600);

pub struct Storage {
    packages: PathBuf,
    blocked: PathBuf,
    /// Most bytes that all packages together may take.
    budget: u64,
    making_room: Mutex<()>,
}

impl Storage {
    pub fn open(folder: &Path, budget: u64) -> io::Result<Self> {
        let [packages, blocked] = ["packages", "blocked"].map(|name| folder.join(name));
        fs::create_dir_all(&packages)?;
        fs::create_dir_all(&blocked)?;
        Ok(Self { packages, blocked, budget, making_room: Mutex::default() })
    }

    /// Finds a package and marks it as used.
    pub fn find(&self, hash: &str) -> Option<PathBuf> {
        let path = self.path(hash).filter(|_| !self.is_blocked(hash))?;
        File::options().write(true).open(&path).and_then(|file| file.set_modified(SystemTime::now())).ok()?;
        Some(path)
    }

    pub fn is_blocked(&self, hash: &str) -> bool {
        is_hash(hash) && self.blocked.join(hash).exists()
    }

    /// Deletes a package and refuses it from now on.
    pub fn block(&self, hash: &str) -> io::Result<()> {
        let path = self.path(hash).ok_or_else(|| io::Error::other("that is not the hash of a package"))?;
        File::create(self.blocked.join(hash))?;
        fs::remove_file(path).or_else(|error| if error.kind() == io::ErrorKind::NotFound { Ok(()) } else { Err(error) })
    }

    /// Stores an upload if it is what its hash says and the games can open it. `program` is this program, for the check.
    pub async fn receive(&self, hash: &str, length: u64, body: Body, program: &Path) -> Result<(), Refusal> {
        let path = self.path(hash).ok_or_else(|| Refusal::never(StatusCode::BAD_REQUEST, "that is not a hash"))?;
        // An upload that breaks off deletes itself. One that a crash leaves behind goes when its space is needed.
        let (file, upload) = self.reserve(length)?.into_parts();
        let mut file = tokio::fs::File::from_std(file);
        let mut hasher = blake3::Hasher::new();
        let mut chunks = body.into_data_stream();
        while let Some(chunk) = chunks.next().await {
            let chunk = chunk.map_err(|_| Refusal::never(StatusCode::BAD_REQUEST, "the upload broke off"))?;
            hasher.update(&chunk);
            file.write_all(&chunk).await?;
        }
        file.flush().await?;
        drop(file);
        if hasher.finalize().to_hex().as_str() != hash {
            return Err(Refusal::never(StatusCode::UNPROCESSABLE_ENTITY, "the package is not the one its hash names"));
        }
        let check = check::in_own_process(program, &upload).await?;
        check.map_err(|reason| {
            Refusal::never(StatusCode::UNPROCESSABLE_ENTITY, format!("the package cannot be used: {reason}"))
        })?;
        upload.persist(path).map_err(|error| error.error)?;
        Ok(())
    }

    /// Number and size of all packages.
    pub fn size(&self) -> io::Result<(usize, u64)> {
        let files = self.files()?;
        Ok((files.len(), files.iter().map(|(_, size, _)| size).sum()))
    }

    /// Makes a file of `length` bytes, for which the packages go that nobody has used for longest.
    fn reserve(&self, length: u64) -> Result<NamedTempFile, Refusal> {
        if length > MAX_PACKAGE_BYTES as u64 {
            let limit = MAX_PACKAGE_BYTES >> 20;
            return Err(Refusal::never(StatusCode::PAYLOAD_TOO_LARGE, format!("a package may have at most {limit} MB")));
        }
        let _one_at_a_time = self.making_room.lock().unwrap();
        let mut files = self.files()?;
        files.sort();
        let mut total = length + files.iter().map(|(_, size, _)| size).sum::<u64>();
        for (used, size, path) in files {
            if total <= self.budget || used + IN_USE > SystemTime::now() {
                break;
            }
            fs::remove_file(path)?;
            total -= size;
        }
        if total > self.budget {
            return Err(Refusal::later(StatusCode::INSUFFICIENT_STORAGE, "the relay is full, try again later", IN_USE));
        }
        let file = tempfile::Builder::new().suffix(&format!(".{EXTENSION}")).tempfile_in(&self.packages)?;
        // Takes the space now, so that uploads at the same time cannot promise it twice.
        file.as_file().set_len(length)?;
        Ok(file)
    }

    /// Time of last use, size and path of every package.
    fn files(&self) -> io::Result<Vec<(SystemTime, u64, PathBuf)>> {
        let mut files = Vec::new();
        for entry in fs::read_dir(&self.packages)? {
            let path = entry?.path();
            // An upload can end while this runs.
            if let Ok(data) = path.metadata() {
                files.push((data.modified()?, data.len(), path));
            }
        }
        Ok(files)
    }

    fn path(&self, hash: &str) -> Option<PathBuf> {
        is_hash(hash).then(|| self.packages.join(hash).with_extension(EXTENSION))
    }
}
