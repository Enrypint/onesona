//! A package made ready to draw: the model with its props attached and every look resolved.

use std::collections::BTreeMap;
use std::sync::Arc;

use glam::{EulerRot, Mat4, Quat, Vec3};

use crate::check::Problem;
use crate::import::{chain, import};
use crate::limits;
use crate::look::Change;
use crate::manifest::{Look, Manifest, Prop};
use crate::model::{Bone, Model, Spring, Transform};
use crate::{Error, Package, Result};

pub struct Avatar {
    pub manifest: Manifest,
    pub model: Model,
    pub toggles: Vec<Change>,
    pub reactions: Vec<Change>,
    /// Parts that stay hidden until a look shows them.
    pub optional: Vec<bool>,
    pub sounds: BTreeMap<String, Arc<[u8]>>,
}

impl Avatar {
    /// Loads the avatar as `game` sees it. Textures larger than `max_texture` pixels are scaled down.
    pub fn load(package: &Package, game: &str, max_texture: u32) -> Result<Self> {
        let import = |path: &str| import(package.file(path)?, max_texture);
        let (avatar, problems) = Self::assemble(package.manifest(game)?, package, import)?;
        match problems.first() {
            Some(problem) => Err(Error::Manifest(format!("{}: {}", problem.at.join("."), problem.message))),
            None => Ok(avatar),
        }
    }

    /// Builds the avatar without the settings that refer to something missing, and lists them. Editors use this to keep
    /// showing an unfinished avatar. `model_at` returns the imported model at a path, so that editors import it just once.
    pub fn assemble(
        manifest: Manifest,
        package: &Package,
        model_at: impl Fn(&str) -> Result<Model>,
    ) -> Result<(Self, Vec<Problem>)> {
        let mut problems = Vec::new();
        let mut model = model_at(&manifest.model)?;
        limits::PROPS.check(manifest.props.len())?;
        limits::REACTIONS.check(manifest.reactions.len())?;
        for (name, prop) in &manifest.props {
            match (model.bone(&prop.bone), model_at(&prop.model)) {
                (Some(bone), Ok(other)) => {
                    attach_prop(&mut model, name, prop, bone, other);
                    limits::check_model(&model)?;
                }
                (None, _) => problems.push(Problem::fatal(["props", name, "bone"], no_bone(&prop.bone))),
                (_, Err(error)) => {
                    problems.push(Problem::fatal(["props", name, "model"], format!("{error}. Add the model again.")))
                }
            }
        }
        let mut work = limits::SPRINGS.quota();
        for (name, settings) in &manifest.springs {
            match model.bone(&settings.bone) {
                Some(root) => {
                    let spring = Spring { joints: chain(&model, root, settings), colliders: Vec::new() };
                    work.take(limits::spring_work(&spring))?;
                    model.springs.push(spring);
                }
                None => problems.push(Problem::fatal(["springs", name, "bone"], no_bone(&settings.bone))),
            }
        }
        model.split_regions();

        let mut resolve = |kind: &str, name: &str, look: &Look| {
            Change::resolve(look, &model, |field, key, error| {
                problems.push(Problem::fatal([kind, name, field, key], format!("{error}. Remove it or choose another.")));
            })
        };
        let toggles: Vec<Change> = manifest.toggles.iter().map(|(name, toggle)| resolve("toggles", name, &toggle.look)).collect();
        let reactions: Vec<Change> =
            manifest.reactions.iter().map(|(name, reaction)| resolve("reactions", name, &reaction.look)).collect();
        if toggles.len() > limits::TOGGLES {
            problems
                .push(Problem::fatal(["toggles"], format!("An avatar has at most {} toggles. Remove some.", limits::TOGGLES)));
        }
        let mut optional = vec![false; model.parts.len()];
        toggles.iter().chain(&reactions).flat_map(|change| &change.show).for_each(|&part| optional[part] = true);

        let mut sounds = BTreeMap::new();
        for (name, reaction) in &manifest.reactions {
            for path in &reaction.play {
                match package.file(path) {
                    Ok(sound) if sound.len() > limits::SOUND => problems.push(Problem::fatal(
                        ["reactions", name, "play", path],
                        "A sound has at most 1 MB. Shorten it or save it as .ogg.",
                    )),
                    Ok(sound) => _ = sounds.insert(path.clone(), sound.into()),
                    Err(error) => {
                        problems.push(Problem::fatal(["reactions", name, "play", path], format!("{error}. Add the sound again.")))
                    }
                }
            }
        }
        Ok((Self { manifest, model, toggles, reactions, optional, sounds }, problems))
    }
}

/// The prop becomes a bone and parts of the avatar, all with the prop's name.
fn attach_prop(model: &mut Model, name: &str, prop: &Prop, parent: usize, mut other: Model) {
    let [x, y, z] = prop.rotation.map(f32::to_radians);
    let local = Transform {
        position: prop.position.into(),
        rotation: Quat::from_euler(EulerRot::XYZ, x, y, z),
        scale: Vec3::splat(prop.scale),
    };
    model.bones.push(Bone { name: name.into(), parent: Some(parent), local, rest: Mat4::IDENTITY });
    model.update_rest();
    other.parts.iter_mut().for_each(|part| part.name = name.into());
    model.attach(other, model.bones.len() - 1);
}

fn no_bone(name: &str) -> String {
    format!("no bone is named `{name}`. Choose another one.")
}
