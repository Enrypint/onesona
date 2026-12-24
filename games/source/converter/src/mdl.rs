//! Reads what a new model has to keep of an original one: everything but its meshes. Versions 44 to 49 agree on all of it.

use anyhow::{Result, ensure};
use glam::{EulerRot, Mat4, Quat, Vec3};

use crate::file::File;
use crate::human;
use crate::skeleton::{Biped, Bone};

pub struct Mdl {
    /// The file itself. Offsets in it count from the thing they belong to.
    bytes: Vec<u8>,
    pub biped: Biped,
    /// The body of the ragdoll that each bone belongs to.
    pub bodies: Vec<i32>,
    pub attachments: Vec<Attachment>,
    pub hitboxes: Vec<(String, Vec<Hitbox>)>,
    pub chains: Vec<Chain>,
    /// Chains by number, with how much their place and their turn are held while other animations play on top.
    pub locks: Vec<(usize, [f32; 2])>,
    pub sequences: Vec<String>,
    pub sliders: Vec<Slider>,
    /// Paths of models whose animations belong to this one, below the game's folder.
    pub includes: Vec<String>,
    pub key_values: String,
    pub surface: String,
    pub eyes: Vec3,
    pub light: Vec3,
    /// The room it takes, and the box that decides whether it is on the screen.
    pub hull: [Vec3; 2],
    pub view: [Vec3; 2],
}

pub struct Attachment {
    pub name: String,
    pub bone: usize,
    pub local: Mat4,
}

pub struct Hitbox {
    pub bone: usize,
    pub group: i32,
    pub min: Vec3,
    pub max: Vec3,
}

/// A limb that reaches for things.
pub struct Chain {
    pub name: String,
    pub end: usize,
    pub knee: Vec3,
}

/// What moves a face: scenes and speech set it by name.
pub struct Slider {
    pub kind: String,
    pub name: String,
    pub min: f32,
    pub max: f32,
}

/// Places in the header.
mod at {
    pub const VERSION: usize = 4;
    pub const CHECKSUM: usize = 8;
    pub const NAME: usize = 12;
    pub const LENGTH: usize = 76;
    pub const EYES: usize = 80;
    pub const LIGHT: usize = 92;
    pub const HULL: usize = 104;
    pub const VIEW: usize = 128;
    pub const BONES: usize = 156;
    pub const HITBOXES: usize = 172;
    pub const SEQUENCES: usize = 188;
    pub const ATTACHMENTS: usize = 240;
    pub const SLIDERS: usize = 268;
    pub const CHAINS: usize = 284;
    pub const SURFACE: usize = 308;
    pub const KEY_VALUES: usize = 312;
    pub const LOCKS: usize = 320;
    pub const MASS: usize = 328;
    pub const INCLUDES: usize = 336;
    /// Inside a bone of 216 bytes.
    pub const BONE_BODY: usize = 172;
}

const BONE: usize = 216;
const NAME_LENGTH: usize = 64;

impl Mdl {
    pub fn read(bytes: Vec<u8>) -> Result<Self> {
        let file = File(&bytes);
        ensure!(bytes.get(..4) == Some(b"IDST"), "this is not a model");
        let version = file.int(at::VERSION)?;
        ensure!((44..=49).contains(&version), "models of version {version} are not supported");
        ensure!(file.int(at::LENGTH)? as usize <= bytes.len(), "the model is cut off");

        let mut bones: Vec<Bone> = Vec::new();
        let mut bodies = Vec::new();
        for place in file.list(at::BONES, BONE)? {
            let parent = usize::try_from(file.int(place + 4)?).ok();
            ensure!(parent.is_none_or(|parent| parent < bones.len()), "the bones are out of order");
            let turn = Quat::from_array(file.floats(place + 44)?).normalize();
            let local = Mat4::from_rotation_translation(turn, Vec3::from_array(file.floats(place + 32)?));
            let world = parent.map_or(local, |parent| bones[parent].world * local);
            bones.push(Bone { name: file.text(place, place)?, parent, world });
            bodies.push(file.int(place + at::BONE_BODY)?);
        }

        let attachment = |place: usize| {
            let rows: [f32; 12] = file.floats(place + 12)?;
            let local = Mat4::from_cols_array(&[
                rows[0], rows[4], rows[8], 0.0, rows[1], rows[5], rows[9], 0.0, rows[2], rows[6], rows[10], 0.0, rows[3],
                rows[7], rows[11], 1.0,
            ]);
            Ok(Attachment { name: file.text(place, place)?, bone: file.int(place + 8)? as usize, local })
        };
        let hitbox = |place: usize| {
            let [a, b, c, d, e, f] = file.floats(place + 8)?;
            let (min, max) = (Vec3::new(a, b, c), Vec3::new(d, e, f));
            Ok(Hitbox { bone: file.int(place)? as usize, group: file.int(place + 4)?, min, max })
        };
        let hitboxes = |place: usize| {
            let boxes = file.list_of(place, place + 4, 68)?.map(hitbox).collect::<Result<_>>()?;
            Ok((file.text(place, place)?, boxes))
        };
        let chain = |place: usize| {
            // The last of its three links is the hand or the foot. The first says where the knee points.
            let links = place + file.int(place + 12)? as usize;
            let knee = Vec3::from_array(file.floats(links + 4)?);
            Ok(Chain { name: file.text(place, place)?, end: file.int(links + 2 * 28)? as usize, knee })
        };
        let slider = |place: usize| {
            let [min, max] = file.floats(place + 12)?;
            Ok(Slider { kind: file.text(place, place)?, name: file.text(place, place + 4)?, min, max })
        };
        let lock = |place: usize| Ok((file.int(place)? as usize, file.floats(place + 4)?));
        let pair = |place: usize| -> Result<[Vec3; 2]> {
            let [a, b, c, d, e, f] = file.floats(place)?;
            Ok([Vec3::new(a, b, c), Vec3::new(d, e, f)])
        };
        let key_values = match file.int(at::KEY_VALUES + 4)? {
            0 => String::new(),
            _ => file.text(0, at::KEY_VALUES)?,
        };
        let human = human::recognise(&bones);
        Ok(Self {
            biped: Biped { bones, human },
            bodies,
            attachments: file.list(at::ATTACHMENTS, 92)?.map(attachment).collect::<Result<_>>()?,
            hitboxes: file.list(at::HITBOXES, 12)?.map(hitboxes).collect::<Result<_>>()?,
            chains: file.list(at::CHAINS, 16)?.map(chain).collect::<Result<_>>()?,
            locks: file.list(at::LOCKS, 32)?.map(lock).collect::<Result<_>>()?,
            sequences: file.list(at::SEQUENCES, 212)?.map(|place| file.text(place, place + 4)).collect::<Result<_>>()?,
            sliders: file.list(at::SLIDERS, 20)?.map(slider).collect::<Result<_>>()?,
            includes: file.list(at::INCLUDES, 8)?.map(|place| file.text(place, place + 4)).collect::<Result<_>>()?,
            key_values,
            surface: file.text(0, at::SURFACE)?,
            eyes: Vec3::from_array(file.floats(at::EYES)?),
            light: Vec3::from_array(file.floats(at::LIGHT)?),
            hull: pair(at::HULL)?,
            view: pair(at::VIEW)?,
            bytes,
        })
    }

    /// The original file under another name. Only the header knows the name.
    pub fn renamed(&self, name: &str) -> Vec<u8> {
        let mut bytes = self.bytes.clone();
        rename(&mut bytes, name);
        bytes
    }

    pub fn bytes(&self) -> &[u8] {
        &self.bytes
    }

    pub fn mass(&self) -> [u8; 4] {
        std::array::from_fn(|i| self.bytes[at::MASS + i])
    }
}

/// Finishes a compiled model that takes the place of `original`: its name, and which bone belongs to which body of the
/// original's ragdoll. Returns the checksum that all files of a model share.
pub fn adopt(bytes: &mut [u8], name: &str, original: &Mdl) -> Result<[u8; 4]> {
    rename(bytes, name);
    let built = File(bytes);
    let mut bodies = Vec::new();
    for place in built.list(at::BONES, BONE)? {
        let bone = built.text(place, place)?;
        let own = original.biped.bones.iter().position(|known| known.name.eq_ignore_ascii_case(&bone));
        // Springs come after the bone they hang on and belong to the same body.
        let parent = usize::try_from(built.int(place + 4)?).ok();
        let body = own.map(|own| original.bodies[own]).or(parent.map(|parent| bodies[parent])).unwrap_or(-1);
        bodies.push(body);
    }
    let first = built.int(at::BONES + 4)? as usize;
    for (i, body) in bodies.iter().enumerate() {
        let place = first + i * BONE + at::BONE_BODY;
        bytes[place..place + 4].copy_from_slice(&body.to_le_bytes());
    }
    bytes[at::MASS..at::MASS + 4].copy_from_slice(&original.mass());
    Ok(std::array::from_fn(|i| bytes[at::CHECKSUM + i]))
}

/// Writes a new name into the header, below the folder `models`.
fn rename(bytes: &mut [u8], name: &str) {
    let field = &mut bytes[at::NAME..at::NAME + NAME_LENGTH];
    field.fill(0);
    let length = name.len().min(NAME_LENGTH - 1);
    field[..length].copy_from_slice(&name.as_bytes()[..length]);
}

/// The angles in degrees that scripts use for a turn: around X, Y and Z, in this order of writing.
pub fn angles(turn: Quat) -> Vec3 {
    let (z, y, x) = turn.to_euler(EulerRot::ZYX);
    Vec3::new(x, y, z) * 180.0 / std::f32::consts::PI
}
