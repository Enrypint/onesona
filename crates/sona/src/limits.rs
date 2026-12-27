//! How large an avatar may be. All numbers are here.
//!
//! Avatars come from strangers. A file of a few hundred bytes can claim billions of vertices or use one texture a thousand
//! times, and filling the memory ends a game at once. So everything is counted before it is made. The limits leave room for
//! several times the heaviest avatars that people wear.

use std::collections::HashSet;
use std::io::Cursor;

use gltf::{Accessor, Document, Semantic, image::Source};
use image::{ImageFormat, ImageReader};

use crate::model::{Image, Model, Spring};
use crate::{Error, Result};

/// Games name the toggles that are on with one bit each.
pub const TOGGLES: usize = 64;
/// Bytes of a package when it is unpacked.
pub const UNPACKED: u64 = 256 << 20;
/// Bytes of `sona.json`, or of its changes for one game.
pub const MANIFEST: usize = 1 << 20;
/// Bytes of one sound. A megabyte of the smallest kind still lasts minutes.
pub const SOUND: usize = 1 << 20;
/// Shapes that the looks of all groups put back, together. Beyond that, looks mix.
pub const PUT_BACK: usize = 1_000_000;
/// Seconds after which a game ends a sound.
pub const SOUND_SECONDS: f64 = 10.0;
/// Metres from the origin. Models in centimetres pass as well.
const DISTANCE: f32 = 100_000.0;
/// Pixels along one side of a texture.
const TEXTURE_SIDE: u32 = 8192;
/// Games scale textures down to this, unless the player chooses otherwise.
const USUAL_TEXTURE: u32 = 2048;

pub const REACTIONS: Limit = Limit { what: "reactions", most: 256, text: "256" };
pub const PROPS: Limit = Limit { what: "props", most: 256, text: "256" };
/// Joints, and the colliders that each of them can hit. Springs do this work in every frame.
pub const SPRINGS: Limit = Limit { what: "spring joints with colliders", most: 500_000, text: "500,000 pairs" };
/// Vertices that blend shapes move, all shapes together.
pub const MOVED: Limit = Limit { what: "vertices in its blend shapes", most: 10_000_000, text: "10 million" };
pub const VERTICES: Limit = Limit { what: "vertices", most: 1_000_000, text: "1 million" };
const TRIANGLES: Limit = Limit { what: "triangles", most: 2_000_000, text: "2 million" };
const BONES: Limit = Limit { what: "bones", most: 10_000, text: "10,000" };
const PARTS: Limit = Limit { what: "parts with a material", most: 5_000, text: "5,000" };
/// Counted apart from their size, because a game needs time for every single one.
pub const MATERIALS: Limit = Limit { what: "materials", most: 1_000, text: "1,000" };
const TEXTURES: Limit = Limit { what: "textures", most: 1_000, text: "1,000" };
/// These take 2 GB in the memory of a game.
pub const PIXELS: Limit = Limit {
    what: "large textures",
    most: 128 * (USUAL_TEXTURE * USUAL_TEXTURE) as usize,
    text: "128 of 2048 x 2048 pixels, and smaller ones count less",
};
/// Things that the model's JSON describes, such as nodes and lists of numbers.
const DESCRIBED: Limit = Limit { what: "objects in its model file", most: 500_000, text: "500,000" };
const DESCRIPTION: Limit = Limit { what: "bytes of JSON in its model file", most: 16 << 20, text: "16 MB" };
/// Vertices to read, most of which a blend shape does not move. This is about time and not about memory.
const READ: Limit = Limit { what: "blend shapes on large meshes", most: 200_000_000, text: "200 million vertices" };

#[derive(Clone, Copy)]
pub struct Limit {
    what: &'static str,
    most: usize,
    /// `most` as people read it.
    text: &'static str,
}

/// What is left of a limit while something is counted.
pub struct Quota {
    limit: Limit,
    left: usize,
}

impl Limit {
    pub fn check(self, amount: usize) -> Result<()> {
        self.quota().take(amount)
    }

    pub fn quota(self) -> Quota {
        Quota { limit: self, left: self.most }
    }
}

impl Quota {
    pub fn take(&mut self, amount: usize) -> Result<()> {
        let Limit { what, text, .. } = self.limit;
        self.left = self.left.checked_sub(amount).ok_or(Error::TooMany { what, most: text })?;
        Ok(())
    }
}

/// Checks a `.glb` or `.vrm` file before its JSON is unpacked into memory, where `{},{},{}` takes a hundred times the space.
pub fn check_file(bytes: &[u8]) -> Result<()> {
    if !bytes.starts_with(b"glTF") {
        return Err(Error::Model("the model must be a binary .glb or .vrm file"));
    }
    let json = bytes.get(12..).and_then(|chunks| chunks.split_first_chunk());
    let (length, chunk) = json.ok_or(Error::Model("the model is cut off"))?;
    let json = &chunk[..chunk.len().min((u32::from_le_bytes(*length) as usize).saturating_add(4))];
    DESCRIPTION.check(json.len())?;
    DESCRIBED.check(json.iter().filter(|byte| **byte == b'{').count())
}

/// Adds up what a model says about itself before its data is read. Meshes count for every node that uses them.
pub fn check_claims(document: &Document, blob: &[u8]) -> Result<()> {
    BONES.check(document.nodes().len())?;
    MATERIALS.check(document.materials().len())?;
    TEXTURES.check(document.images().len())?;
    let (mut parts, mut triangles, mut read) = (PARTS.quota(), TRIANGLES.quota(), READ.quota());
    let mut known = HashSet::new();
    for mesh in document.nodes().filter_map(|node| node.mesh()) {
        for primitive in mesh.primitives() {
            let count = |accessor: Option<Accessor>| accessor.map_or(0, |accessor| accessor.count());
            let vertices = count(primitive.get(&Semantic::Positions));
            parts.take(1)?;
            VERTICES.check(vertices)?;
            triangles.take(count(primitive.indices()) / 3)?;
            read.take(vertices)?;
            for target in primitive.morph_targets() {
                let lists = [target.positions(), target.normals()];
                if known.insert(lists.each_ref().map(|list| list.as_ref().map(Accessor::index))) {
                    read.take(lists.into_iter().map(count).max().unwrap_or(0))?;
                }
            }
        }
    }
    let mut pixels = PIXELS.quota();
    for image in document.images() {
        let Source::View { view, .. } = image.source() else { continue };
        // One that cannot be read is an error only if something uses it.
        let picture = slice(blob, &view).and_then(|bytes| picture(bytes).ok());
        let Some((width, height)) = picture.and_then(|picture| picture.into_dimensions().ok()) else { continue };
        check_side(width, height)?;
        let scale = (USUAL_TEXTURE as f32 / width.max(height) as f32).min(1.0);
        pixels.take((width as f32 * scale * height as f32 * scale) as usize)?;
    }
    Ok(())
}

/// Checks the size of a picture before it is read.
pub fn check_picture(bytes: &[u8]) -> Result<()> {
    let (width, height) = picture(bytes)?.into_dimensions()?;
    check_side(width, height)
}

fn check_side(width: u32, height: u32) -> Result<()> {
    match width.max(height) {
        0..=TEXTURE_SIDE => Ok(()),
        _ => Err(Error::Model("a texture is too large, the limit is 8192 x 8192 pixels")),
    }
}

/// Pixels of an image, for [`PIXELS`].
pub fn pixels(image: &Image) -> usize {
    (image.width.min(USUAL_TEXTURE) * image.height.min(USUAL_TEXTURE)) as usize
}

/// Checks an avatar that grew by its props.
pub fn check_model(model: &Model) -> Result<()> {
    BONES.check(model.bones.len())?;
    PARTS.check(model.parts.len())?;
    VERTICES.check(model.vertices.len())?;
    MATERIALS.check(model.materials.len())?;
    TEXTURES.check(model.images.len())?;
    MOVED.check(model.shapes.iter().map(|shape| shape.deltas.len()).sum())?;
    PIXELS.check(model.images.iter().map(pixels).sum())?;
    check_numbers(model)
}

/// One number that is not finite spreads to every vertex of a character.
pub fn check_numbers(model: &Model) -> Result<()> {
    let near = |point: glam::Vec3| point.is_finite() && point.abs().max_element() < DISTANCE;
    let bones = model.bones.iter().all(|bone| bone.rest.is_finite() && near(bone.rest.w_axis.truncate()));
    let vertices = model.vertices.iter().all(|vertex| {
        let weights = vertex.weights.iter().all(|weight| weight.is_finite());
        near(vertex.position) && vertex.normal.is_finite() && vertex.uv.is_finite() && weights
    });
    let mut deltas = model.shapes.iter().flat_map(|shape| &shape.deltas);
    if bones && vertices && deltas.all(|delta| near(delta.position) && delta.normal.is_finite()) {
        Ok(())
    } else {
        Err(Error::Model("the model has numbers that make no sense, or reaches further than 100 km"))
    }
}

/// Joints and their colliders, for [`SPRINGS`].
pub fn spring_work(spring: &Spring) -> usize {
    spring.joints.len().saturating_mul(1 + spring.colliders.len())
}

/// Reads PNG and JPEG and nothing else, even in a program that knows more formats. All games take the same avatars.
pub fn picture(bytes: &[u8]) -> Result<ImageReader<Cursor<&[u8]>>> {
    match image::guess_format(bytes) {
        Ok(format @ (ImageFormat::Png | ImageFormat::Jpeg)) => Ok(ImageReader::with_format(Cursor::new(bytes), format)),
        _ => Err(Error::Model("textures must be PNG or JPEG")),
    }
}

/// The bytes of a buffer view, unless it reaches outside of the file.
pub fn slice<'a>(blob: &'a [u8], view: &gltf::buffer::View) -> Option<&'a [u8]> {
    blob.get(view.offset()..)?.get(..view.length())
}

#[cfg(test)]
mod tests {
    use super::picture;

    #[test]
    fn textures_have_two_formats() {
        assert!(picture(b"\x89PNG\r\n\x1a\n").is_ok() && picture(b"\xff\xd8\xff").is_ok());
        assert!(picture(b"II*\0").is_err() && picture(b"RIFF\0\0\0\0WEBP").is_err() && picture(b"").is_err());
    }
}
