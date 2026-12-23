//! The engine for the browser, used by Sona Studio.
//!
//! Structured data crosses as JSON. Geometry crosses as views into WebAssembly memory, valid until the next call.

use std::cell::RefCell;
use std::collections::HashMap;
use std::sync::Arc;

use glam::Mat4;
use js_sys::{Float32Array, Uint8Array, Uint32Array};
use serde_json::{Value, json};
use sona::check::{Problem, check};
use sona::look::Change;
use sona::manifest::{Look, diff, merge};
use sona::model::{Alpha, Model, Part, Shading};
use sona::{Avatar, Basis, HUMAN_BONES, HumanBone, Instance, Manifest, Rig, Stance, Trigger, import};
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
}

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
        self.models.get_mut().remove(&path);
        self.files.files.insert(path, content);
    }

    pub fn remove(&mut self, path: &str) {
        self.models.get_mut().remove(path);
        self.files.files.remove(path);
    }

    /// A manifest filled with what the model at `path` says about itself.
    pub fn describe(&self, path: &str) -> Result<String> {
        Ok(serde_json::to_string(&import::describe(self.files.file(path)?)?)?)
    }

    /// Everything to fix in `manifest` before `game` can use it.
    pub fn check(&self, manifest: &str, game: &str) -> Result<String> {
        let (avatar, mut problems) = self.assemble(manifest)?;
        problems.extend(check(&avatar, game));
        Ok(serde_json::to_string(&problems)?)
    }

    fn assemble(&self, manifest: &str) -> Result<(Avatar, Vec<Problem>)> {
        Ok(Avatar::assemble(serde_json::from_str(manifest)?, &self.files, |path| self.model(path))?)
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

/// A character wearing the avatar.
#[wasm_bindgen]
pub struct Preview {
    instance: Instance,
}

#[wasm_bindgen]
impl Preview {
    /// `rest` has a matrix for every human bone of the skeleton that poses come from. NaN marks a missing bone.
    #[wasm_bindgen(constructor)]
    pub fn new(package: &Package, manifest: &str, rest: &[f32]) -> Result<Self> {
        let rest = matrices(rest).map(|bone| bone.is_finite().then_some(bone));
        let rig = Rig::new(Basis::ENGINE, &rest);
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
        let parts = model.parts.iter().zip(&avatar.optional).map(|(part, optional)| {
            json!({ "name": part.name, "material": part.material, "triangles": part.range().len() / 3, "optional": optional })
        });
        let materials = model.materials.iter().map(|material| {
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
                "shading": match material.shading {
                    Shading::Lit => "lit",
                    Shading::Toon => "toon",
                    Shading::Unlit => "unlit",
                },
            })
        });
        json!({
            "parts": parts.collect::<Vec<Value>>(),
            "materials": materials.collect::<Vec<Value>>(),
            "images": model.images.iter().map(|image| [image.width, image.height]).collect::<Vec<_>>(),
            "shapes": model.shapes.iter().map(|shape| &shape.name).collect::<Vec<_>>(),
            "bones": model.bones.iter().zip(human).map(|(bone, human)| {
                json!({ "name": bone.name, "parent": bone.parent, "human": human })
            }).collect::<Vec<Value>>(),
            "springs": model.springs.iter().filter_map(|spring| Some(spring.joints.first()?.bone)).collect::<Vec<_>>(),
        })
        .to_string()
    }

    /// What the character does without a pose: stand, walk or run at `speed` metres per second, or fall.
    #[wasm_bindgen(js_name = setStance)]
    pub fn set_stance(&mut self, speed: f32, airborne: bool) {
        self.instance.stance = Stance { speed, airborne };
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
        // SAFETY: the caller copies the view before the next call.
        unsafe { Uint8Array::view(&self.instance.avatar().model.images[index].pixels) }
    }

    /// Indices of the triangles that belong to a part, material, shape or bone.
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
                let root = model.bone(name);
                let mut carried = vec![false; model.bones.len()];
                for (i, bone) in model.bones.iter().enumerate() {
                    carried[i] = root == Some(i) || bone.parent.is_some_and(|parent| carried[parent]);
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

fn matrices(floats: &[f32]) -> [Mat4; HUMAN_BONES] {
    std::array::from_fn(|i| Mat4::from_cols_slice(&floats[i * 16..]))
}
