//! The engine for the pages of the desktop program.
//!
//! Structured data crosses as JSON. Geometry crosses as views into WebAssembly memory, valid until the next call.

use std::cell::RefCell;
use std::collections::{BTreeMap, HashMap};
use std::f32::consts::TAU;
use std::sync::Arc;

use glam::{Mat4, Vec2, Vec3};
use js_sys::{Float32Array, Uint8Array, Uint32Array};
use serde_json::{Value, json};
use sona::chain;
use sona::check::{Problem, check};
use sona::look::Change;
use sona::manifest::{Look, diff, merge};
use sona::metal;
use sona::model::{Alpha, Collider, Image, Limit, Model, Part, Reach, Shading, Spring, Surface};
use sona::paint::Wanted;
use sona::{Avatar, Basis, HUMAN_BONES, HumanBone, Instance, Manifest, Posture, Rig, Stance, Trigger, import};
use wasm_bindgen::prelude::*;

type Result<T> = std::result::Result<T, JsError>;

const MAX_TEXTURE: u32 = 2048;

/// The manifest with a game's merge patch applied and every default written out.
#[wasm_bindgen]
pub fn manifest(base: &str, patch: &str) -> Result<String> {
    let mut value = serde_json::from_str(base)?;
    merge(&mut value, &serde_json::from_str(patch)?);
    Ok(serde_json::to_string(&Manifest::read(&value)?)?)
}

/// The merge patch that turns one JSON document into another.
#[wasm_bindgen]
pub fn patch(base: &str, edited: &str) -> Result<String> {
    Ok(diff(&serde_json::from_str(base)?, &serde_json::from_str(edited)?).to_string())
}

/// Names of the human bones, in the order poses list them.
#[wasm_bindgen(js_name = humanBones)]
pub fn human_bones() -> Vec<String> {
    HumanBone::ALL.iter().map(|bone| bone.name().to_owned()).collect()
}

/// The files of an avatar. Each model in it is imported once.
#[wasm_bindgen]
#[derive(Default)]
pub struct Package {
    files: sona::Package,
    models: RefCell<HashMap<String, Model>>,
    /// Pictures of materials by their paths, and those with other colours by what they were made of.
    pictures: RefCell<HashMap<String, Image>>,
    toned: RefCell<HashMap<(u64, [u32; 3]), Image>>,
}

/// While somebody pulls at a colour, there is a new picture in every moment. Only the last ones stay.
const TONED: usize = 16;

#[wasm_bindgen]
impl Package {
    #[wasm_bindgen(constructor)]
    pub fn new() -> Self {
        Self::default()
    }

    pub fn unzip(bytes: &[u8]) -> Result<Self> {
        Ok(Self { files: sona::Package::unzip(bytes)?, ..Self::default() })
    }

    pub fn zip(&self) -> Result<Vec<u8>> {
        Ok(self.files.zip()?)
    }

    pub fn paths(&self) -> Vec<String> {
        self.files.files.keys().cloned().collect()
    }

    pub fn read(&self, path: &str) -> Result<Vec<u8>> {
        Ok(self.files.file(path)?.to_vec())
    }

    pub fn write(&mut self, path: String, content: Vec<u8>) {
        self.forget(&path);
        self.files.files.insert(path, content);
    }

    pub fn remove(&mut self, path: &str) {
        self.forget(path);
        self.files.files.remove(path);
    }

    /// Everything to fix in `manifest` before `game` can use it.
    pub fn check(&self, manifest: &str, game: &str) -> Result<String> {
        let (avatar, mut problems) = self.assemble(manifest)?;
        problems.extend(check(&avatar, game));
        Ok(serde_json::to_string(&problems)?)
    }

    fn assemble(&self, manifest: &str) -> Result<(Avatar, Vec<Problem>)> {
        Ok(Avatar::assemble(
            serde_json::from_str(manifest)?,
            &self.files,
            |path| self.model(path),
            |wanted| self.picture(wanted),
        )?)
    }

    fn picture(&self, wanted: Wanted) -> sona::Result<Image> {
        match wanted {
            Wanted::File(path) => {
                if let Some(picture) = self.pictures.borrow().get(path) {
                    return Ok(picture.clone());
                }
                let picture = import::picture(self.files.file(path)?, MAX_TEXTURE)?;
                self.pictures.borrow_mut().insert(path.to_owned(), picture.clone());
                Ok(picture)
            }
            Wanted::Toned(image, tone) => {
                let mut toned = self.toned.borrow_mut();
                if toned.len() >= TONED && !toned.contains_key(&(image.id, tone.key())) {
                    toned.clear();
                }
                Ok(toned.entry((image.id, tone.key())).or_insert_with(|| tone.paint(image)).clone())
            }
        }
    }

    fn model(&self, path: &str) -> sona::Result<Model> {
        if let Some(model) = self.models.borrow().get(path) {
            return Ok(model.clone());
        }
        let model = import::import(self.files.file(path)?, MAX_TEXTURE)?;
        self.models.borrow_mut().insert(path.to_owned(), model.clone());
        Ok(model)
    }
}

impl Package {
    fn forget(&mut self, path: &str) {
        self.models.get_mut().remove(path);
        self.pictures.get_mut().remove(path);
    }
}

/// A character wearing the avatar.
#[wasm_bindgen]
pub struct Preview {
    instance: Instance,
}

#[wasm_bindgen]
impl Preview {
    /// `rest` has a matrix for every human bone of the skeleton that poses come from. NaN marks a missing bone. With
    /// `follow_joints` the avatar takes the proportions of that skeleton.
    #[wasm_bindgen(constructor)]
    pub fn new(package: &Package, manifest: &str, rest: &[f32], follow_joints: bool) -> Result<Self> {
        let rest = matrices(rest).map(|bone| bone.is_finite().then_some(bone));
        let mut rig = Rig::new(Basis::ENGINE, &rest);
        rig.follow_joints = follow_joints;
        Ok(Self { instance: Instance::new(Arc::new(package.assemble(manifest)?.0), Arc::new(rig)) })
    }

    /// Continues with an edited avatar.
    pub fn change(&mut self, package: &Package, manifest: &str) -> Result<()> {
        self.instance.change(Arc::new(package.assemble(manifest)?.0));
        Ok(())
    }

    /// Parts, materials, images, shapes and bones of the avatar with its props.
    pub fn describe(&self) -> String {
        let avatar = self.instance.avatar();
        let model = &avatar.model;
        let mut human: Vec<Option<&str>> = vec![None; model.bones.len()];
        for &bone in HumanBone::ALL {
            if let Some(i) = model.human[bone] {
                human[i] = Some(bone.name());
            }
        }
        let mut moves = vec![false; model.bones.len()];
        for vertex in &model.vertices {
            (0..4).filter(|&k| vertex.weights[k] > 0.0).for_each(|k| moves[vertex.joints[k] as usize] = true);
        }
        let parts = model.parts.iter().zip(&avatar.optional).map(|(part, optional)| {
            json!({ "name": part.name, "material": part.material, "triangles": part.range().len() / 3, "optional": optional })
        });
        let (drawn, images) = metal::drawn(model);
        let materials = drawn.iter().zip(&model.materials).map(|(material, own)| {
            json!({
                "name": material.name,
                "color": material.color,
                "emissive": material.emissive,
                "texture": material.texture,
                "emissiveTexture": material.emissive_texture,
                "normalTexture": material.normal_texture,
                "cutoff": if let Alpha::Mask { cutoff } = material.alpha { cutoff } else { 0.0 },
                "blend": material.alpha == Alpha::Blend,
                "doubleSided": material.double_sided,
                "shading": match own.shading {
                    Shading::Lit => "lit",
                    Shading::Toon => "toon",
                    Shading::Unlit => "unlit",
                    Shading::Metal => "metal",
                },
            })
        });
        json!({
            "parts": parts.collect::<Vec<Value>>(),
            "materials": materials.collect::<Vec<Value>>(),
            "images": images.iter().map(|image| [image.width as u64, image.height as u64, image.id]).collect::<Vec<_>>(),
            "shapes": model.shapes.iter().map(|shape| &shape.name).collect::<Vec<_>>(),
            "bones": model.bones.iter().zip(human).zip(moves).map(|((bone, human), moves)| {
                json!({ "name": bone.name, "parent": bone.parent, "human": human, "moves": moves })
            }).collect::<Vec<Value>>(),
        })
        .to_string()
    }

    /// The chains that swing and everything that they can hit, for showing them. A chain without a name belongs to the model
    /// itself. It comes with the settings that would make a named one of it.
    pub fn physics(&self) -> String {
        let avatar = self.instance.avatar();
        let model = &avatar.model;
        let named = |spring: &Spring| {
            let first = spring.joints.first()?.bone;
            Some(avatar.manifest.springs.iter().find(|(_, settings)| model.bone(&settings.bone) == Some(first))?.0)
        };
        let shape = |collider: Collider| {
            let kind = match collider.surface {
                Surface::Plane => "plane",
                Surface::Inside => "inside",
                Surface::Outside { .. } => "outside",
            };
            json!({ "bone": collider.bone, "from": collider.from.to_array(), "to": collider.to.to_array(), "radius": collider.radius, "kind": kind })
        };
        let springs = model.springs.iter().map(|spring| {
            let name = named(spring);
            let joints = spring.joints.iter().map(|joint| {
                let bone = &model.bones[joint.bone];
                json!({
                    "bone": joint.bone,
                    "tail": joint.tail.to_array(),
                    "radius": joint.radius,
                    "holder": bone.parent,
                    "reach": joint.limit.map(|limit| outline(&limit, joint.tail.length(), bone.local.matrix())),
                })
            });
            json!({
                "name": name,
                "settings": name.is_none().then(|| chain::settings(model, spring)),
                "joints": joints.collect::<Vec<_>>(),
                "colliders": spring.colliders.iter().copied().map(shape).collect::<Vec<_>>(),
            })
        });
        let colliders = avatar.manifest.colliders.iter();
        let colliders = colliders.filter_map(|(name, settings)| Some((name, shape(chain::collider(model, settings)?))));
        json!({ "springs": springs.collect::<Vec<_>>(), "colliders": colliders.collect::<BTreeMap<_, _>>() }).to_string()
    }

    /// What the character does without a pose: stand, walk or run at `speed` metres per second, or fall.
    #[wasm_bindgen(js_name = setStance)]
    pub fn set_stance(&mut self, speed: f32, airborne: bool) {
        self.instance.stance = Stance { speed, posture: if airborne { Posture::Airborne } else { Posture::Upright } };
    }

    /// What a player changes about the body: its size, that of its head, and how much ears, tails and cloth swing.
    pub fn tune(&mut self, size: f32, head: f32, swing: f32) {
        self.instance.scale = size;
        self.instance.head = head;
        self.instance.swing = swing;
    }

    /// Poses the character. An empty `pose` leaves it to its stance.
    pub fn update(&mut self, pose: &[f32], root: &[f32], dt: f32) {
        let pose = (!pose.is_empty()).then(|| matrices(pose));
        self.instance.update(pose.as_ref(), Mat4::from_cols_slice(root), dt);
    }

    /// Reports a game event and returns the sounds to play.
    pub fn trigger(&mut self, trigger: &str, value: f32) -> Result<Vec<String>> {
        let trigger: Trigger = serde_json::from_value(trigger.into())?;
        Ok(self.instance.trigger(trigger, value))
    }

    pub fn toggles(&self) -> Vec<u8> {
        self.instance.toggles().iter().map(|&on| on.into()).collect()
    }

    #[wasm_bindgen(js_name = setToggle)]
    pub fn set_toggle(&mut self, index: usize, on: bool) {
        self.instance.set_toggle(index, on);
    }

    /// Wears a look over all others until the next call or change.
    pub fn hold(&mut self, look: &str) -> Result<()> {
        let look: Look = serde_json::from_str(look)?;
        self.instance.hold(Change::resolve(&look, &self.instance.avatar().model, |_, _, _| {}));
        Ok(())
    }

    /// Position, normal and texture coordinates of every vertex: 8 floats each.
    pub fn vertices(&self) -> Float32Array {
        let vertices = self.instance.vertices();
        // SAFETY: `Vertex` is `repr(C)` and consists of 8 floats.
        unsafe { Float32Array::view(std::slice::from_raw_parts(vertices.as_ptr().cast(), vertices.len() * 8)) }
    }

    pub fn indices(&self) -> Uint32Array {
        // SAFETY: the caller copies the view before the next call.
        unsafe { Uint32Array::view(&self.instance.avatar().model.indices) }
    }

    /// First index, index count, material and views of every draw: 4 integers each.
    pub fn draws(&self) -> Uint32Array {
        let draws = self.instance.draws();
        // SAFETY: `Draw` is `repr(C)` and consists of 4 integers.
        unsafe { Uint32Array::view(std::slice::from_raw_parts(draws.as_ptr().cast(), draws.len() * 4)) }
    }

    /// Changes whenever the draws do.
    pub fn look(&self) -> u32 {
        self.instance.look()
    }

    /// The current matrix of every bone.
    pub fn bones(&self) -> Float32Array {
        let bones = self.instance.bones();
        // SAFETY: a matrix consists of 16 floats.
        unsafe { Float32Array::view(std::slice::from_raw_parts(bones.as_ptr().cast(), bones.len() * 16)) }
    }

    /// RGBA pixels of an image.
    pub fn image(&self, index: usize) -> Uint8Array {
        let (_, images) = metal::drawn(&self.instance.avatar().model);
        // SAFETY: the caller copies the view before the next call. The model keeps the pixels, or the picture of metal does.
        unsafe { Uint8Array::view(&images[index].pixels) }
    }

    /// Who looks at the character, looking along Z with Y up. Metal needs to know.
    #[wasm_bindgen(js_name = lookFrom)]
    pub fn look_from(&mut self, camera: &[f32]) {
        self.instance.camera = Some(Mat4::from_cols_slice(camera));
    }

    /// Indices of the triangles that belong to a part, material, shape or bone, or to the chain that begins with a bone.
    pub fn triangles(&self, kind: &str, name: &str) -> Vec<u32> {
        let model = &self.instance.avatar().model;
        let whole = |wanted: &dyn Fn(&Part) -> bool| {
            model.parts.iter().filter(|part| wanted(part)).flat_map(|part| &model.indices[part.range()]).copied().collect()
        };
        let mut touched = vec![false; model.vertices.len()];
        match kind {
            "part" => return whole(&|part| part.name == name),
            "material" => return whole(&|part| model.materials[part.material].name == name),
            "shape" => {
                let deltas = model.shapes.iter().filter(|shape| shape.name == name).flat_map(|shape| &shape.deltas);
                deltas.for_each(|delta| touched[delta.vertex as usize] = true);
            }
            _ => {
                let mut carried = vec![false; model.bones.len()];
                if kind == "chain" {
                    let chain =
                        model.springs.iter().find(|spring| spring.joints.first().map(|joint| joint.bone) == model.bone(name));
                    let swinging = chain.iter().flat_map(|spring| &spring.joints).filter(|joint| joint.tail != Vec3::ZERO);
                    swinging.for_each(|joint| carried[joint.bone] = true);
                } else if let Some(root) = model.bone(name) {
                    carried[root] = true;
                }
                let others: Vec<usize> = model.springs.iter().flat_map(|spring| &spring.joints).map(|joint| joint.bone).collect();
                for (i, bone) in model.bones.iter().enumerate() {
                    let is_other = kind == "chain" && others.contains(&i);
                    carried[i] |= !is_other && bone.parent.is_some_and(|parent| carried[parent]);
                }
                for (touched, vertex) in touched.iter_mut().zip(&model.vertices) {
                    *touched = (0..4).any(|k| vertex.weights[k] > 0.3 && carried[vertex.joints[k] as usize]);
                }
            }
        }
        let drawn = self.instance.draws().iter().flat_map(|draw| {
            let first = draw.first_index as usize;
            model.indices[first..first + draw.index_count as usize].as_chunks::<3>().0
        });
        drawn.filter(|triangle| triangle.iter().any(|&i| touched[i as usize])).flatten().copied().collect()
    }
}

/// The edge of what a joint may point at, as a ring of points relative to the bone that it hangs on.
fn outline(limit: &Limit, length: f32, place: Mat4) -> Vec<[f32; 3]> {
    const POINTS: usize = 24;
    let direction = |along: f32, across: f32| Vec3::new(across.sin(), across.cos() * along.cos(), across.cos() * along.sin());
    let corners = |points: &[[f32; 2]]| -> Vec<Vec3> {
        let sides = points.iter().zip(points.iter().cycle().skip(1));
        let side = |(from, to): (&[f32; 2], &[f32; 2])| {
            let [from, to] = [Vec2::from(*from), Vec2::from(*to)];
            (0..POINTS / 4).map(move |i| from.lerp(to, i as f32 / (POINTS / 4) as f32)).map(|at| direction(at.x, at.y))
        };
        sides.flat_map(side).collect()
    };
    let ring: Vec<Vec3> = match limit.reach {
        Reach::Cone(angle) => (0..POINTS)
            .map(|i| i as f32 / POINTS as f32 * TAU)
            .map(|turn| Vec3::new(turn.sin() * angle.sin(), angle.cos(), turn.cos() * angle.sin()))
            .collect(),
        Reach::Hinge(angle) => corners(&[[-angle, 0.0], [angle, 0.0]]),
        Reach::Window([along, across]) => corners(&[[-along, -across], [along, -across], [along, across], [-along, across]]),
    };
    ring.into_iter().map(|direction| place.transform_point3(limit.axes * direction * length).to_array()).collect()
}

fn matrices(floats: &[f32]) -> [Mat4; HUMAN_BONES] {
    std::array::from_fn(|i| Mat4::from_cols_slice(&floats[i * 16..]))
}
