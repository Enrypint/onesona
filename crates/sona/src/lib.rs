//! Sona's engine. It loads an avatar once and drives it from any game's humanoid pose.
//!
//! [`Package`] holds the files, [`Avatar`] is a package made ready to draw,
//! and an [`Instance`] is one character in a scene wearing it.

pub mod avatar;
pub mod chain;
pub mod check;
mod gait;
pub mod human;
pub mod import;
pub mod instance;
pub mod limits;
pub mod look;
pub mod manifest;
pub mod metal;
pub mod model;
pub mod package;
pub mod paint;
pub mod pose;
pub mod protocol;
mod spring;
pub mod strike;

pub use avatar::Avatar;
pub use gait::{Posture, Stance};
pub use human::{HUMAN_BONES, HumanBone};
pub use instance::Instance;
pub use manifest::{Manifest, Trigger};
pub use package::Package;
pub use pose::{Basis, Rig};

pub type Result<T, E = Error> = std::result::Result<T, E>;

#[derive(Debug, thiserror::Error)]
pub enum Error {
    #[error("the package has no file `{0}`")]
    MissingFile(String),
    #[error("sona.json: {0}")]
    Manifest(String),
    #[error("no {kind} is named `{name}`")]
    Unknown { kind: &'static str, name: String },
    #[error("{0}")]
    Model(&'static str),
    #[error("the package is too large, the limit is 256 MB unpacked")]
    TooLarge,
    #[error("the avatar has too many {what}, the limit is {most}")]
    TooMany { what: &'static str, most: &'static str },
    #[error(transparent)]
    Zip(#[from] zip::result::ZipError),
    #[error(transparent)]
    Gltf(#[from] gltf::Error),
    #[error(transparent)]
    Image(#[from] image::ImageError),
    #[error(transparent)]
    Io(#[from] std::io::Error),
}
