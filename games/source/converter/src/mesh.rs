//! Reads the meshes of a model of the game, for the parts of it that stay: a weapon keeps its shape when its hands change.

use anyhow::{Context, Result, ensure};
use glam::{Vec2, Vec3};

use crate::body::Vertex;
use crate::file::File;

/// The first choice of every body group, in full detail.
pub struct Meshes {
    pub vertices: Vec<Vertex>,
    pub groups: Vec<Group>,
    /// Folders below `materials` in which the materials can lie.
    pub folders: Vec<String>,
}

/// Triangles with the same material.
pub struct Group {
    pub material: String,
    pub triangles: Vec<[u32; 3]>,
}

const VERTEX: usize = 48;

impl Meshes {
    /// Takes the three files that a model consists of.
    pub fn read(mdl: &[u8], vvd: &[u8], vtx: &[u8]) -> Result<Self> {
        let (mdl, vvd, vtx) = (File(mdl), File(vvd), File(vtx));
        ensure!(vvd.0.get(..4) == Some(b"IDSV") && vtx.int(0)? == 7, "these are no meshes that Sona knows");
        ensure!(mdl.int(8)? == vvd.int(8)? && mdl.int(8)? == vtx.int(16)?, "the files of the model do not belong together");

        let names: Vec<String> = mdl.list(204, 64)?.map(|place| mdl.text(place, place)).collect::<Result<_>>()?;
        let folders = mdl.list(212, 4)?.map(|place| mdl.text(0, place)).collect::<Result<_>>()?;
        let mut groups = Vec::new();
        for (part, built) in mdl.list(232, 16)?.zip(vtx.list(28, 8)?) {
            let models = mdl.list_from(part, part + 4, part + 12, 148)?;
            for (model, built) in models.zip(vtx.list_of(built, built, 8)?).take(1) {
                let first = mdl.int(model + 84)? as usize / VERTEX;
                let detail = vtx.list_of(built, built, 12)?.next().context("the model has no meshes")?;
                for (mesh, built) in mdl.list_of(model, model + 72, 116)?.zip(vtx.list_of(detail, detail, 9)?) {
                    let first = first + mdl.int(mesh + 12)? as usize;
                    let mut triangles = Vec::new();
                    for strips in vtx.list_of(built, built, 25)? {
                        let corners: Vec<u32> = vtx
                            .list_of(strips, strips, 9)?
                            .map(|corner| Ok((first + vtx.short(corner + 4)? as usize) as u32))
                            .collect::<Result<_>>()?;
                        let order: Vec<u16> =
                            vtx.list_of(strips, strips + 8, 2)?.map(|place| vtx.short(place)).collect::<Result<_>>()?;
                        for triangle in order.as_chunks::<3>().0 {
                            let corner =
                                |i: usize| corners.get(usize::from(triangle[i])).copied().context("the model is damaged");
                            triangles.push([corner(0)?, corner(1)?, corner(2)?]);
                        }
                    }
                    let material = mdl.int(mesh)? as usize;
                    groups.push(Group { material: names.get(material).context("the model is damaged")?.clone(), triangles });
                }
            }
        }
        Ok(Self { vertices: vertices(&vvd)?, groups, folders })
    }
}

fn vertices(vvd: &File) -> Result<Vec<Vertex>> {
    let (count, start) = (vvd.int(16)? as usize, vvd.int(56)? as usize);
    let read = |i: usize| {
        let place = start + i * VERTEX;
        let weights: [f32; 3] = vvd.floats(place)?;
        let bones: [u8; 4] = vvd.array(place + 12)?;
        let of_bone = bones.iter().zip(weights).take(bones[3].min(3).into());
        Ok(Vertex {
            position: Vec3::from_array(vvd.floats(place + 16)?),
            normal: Vec3::from_array(vvd.floats(place + 28)?),
            uv: Vec2::from_array(vvd.floats(place + 40)?),
            weights: of_bone.map(|(&bone, weight)| (usize::from(bone), weight)).collect(),
        })
    };
    // Models with less detailed versions list which vertices the full one uses.
    let pieces: Vec<[i32; 3]> =
        vvd.list(48, 12)?.map(|place| Ok([vvd.int(place)?, vvd.int(place + 4)?, vvd.int(place + 8)?])).collect::<Result<_>>()?;
    match pieces.is_empty() {
        true => (0..count).map(read).collect(),
        false => pieces.iter().flat_map(|&[_, from, count]| from as usize..(from + count) as usize).map(read).collect(),
    }
}
