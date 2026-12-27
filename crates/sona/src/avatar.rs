//! A package made ready to draw: the model with its props attached and every look resolved.

use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;

use glam::{EulerRot, Mat4, Quat, Vec3};

use crate::chain;
use crate::check::Problem;
use crate::import::{import, picture};
use crate::limits;
use crate::look::Change;
use crate::manifest::{Look, Manifest, Prop};
use crate::model::{Bone, Image, Model, Transform};
use crate::paint::{Wanted, paint};
use crate::{Error, HumanBone, Package, Result};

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
        let picture = |wanted: Wanted| match wanted {
            Wanted::File(path) => picture(package.file(path)?, max_texture),
            Wanted::Toned(image, tone) => Ok(tone.paint(image)),
        };
        let (avatar, problems) = Self::assemble(package.manifest(game)?, package, import, picture)?;
        match problems.first() {
            Some(problem) => Err(Error::Manifest(format!("{}: {}", problem.at.join("."), problem.message))),
            None => Ok(avatar),
        }
    }

    /// Builds the avatar without the settings that refer to something missing, and lists them. Editors use this to keep
    /// showing an unfinished avatar. `model_at` returns the imported model at a path and `picture_at` a picture for a material,
    /// so that editors make them just once.
    pub fn assemble(
        manifest: Manifest,
        package: &Package,
        model_at: impl Fn(&str) -> Result<Model>,
        picture_at: impl Fn(Wanted) -> Result<Image>,
    ) -> Result<(Self, Vec<Problem>)> {
        let mut problems = Vec::new();
        let mut model = model_at(&manifest.model)?;
        for (human, name) in &manifest.bones {
            let bone = model.bones.iter().position(|bone| bone.name == *name);
            match HumanBone::from_name(human) {
                Some(human) if bone.is_some() || name.is_empty() => {
                    // A bone stands for one human bone only.
                    model.human.0.iter_mut().filter(|known| known.is_some() && **known == bone).for_each(|known| *known = None);
                    model.human[human] = bone;
                }
                Some(_) => problems.push(Problem::fatal(["model", "bones", human], no_bone(name))),
                None => problems.push(Problem::fatal(["bones", human], format!("a human has no bone `{human}`. Remove it."))),
            }
        }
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
        paint(&mut model, &manifest, picture_at, &mut problems)?;
        add_springs(&manifest, &mut model, &mut problems)?;
        model.split_regions();

        let mut resolve = |kind: &str, name: &str, look: &Look| {
            Change::resolve(look, &model, |field, key, error| {
                problems.push(Problem::fatal([kind, name, field, key], format!("{error}. Remove it or choose another.")));
            })
        };
        let mut toggles: Vec<Change> =
            manifest.toggles.iter().map(|(name, toggle)| resolve("toggles", name, &toggle.look)).collect();
        let mut reactions: Vec<Change> =
            manifest.reactions.iter().map(|(name, reaction)| resolve("reactions", name, &reaction.look)).collect();
        let groups = manifest.toggles.values().map(|toggle| &toggle.look.group);
        let groups = groups.chain(manifest.reactions.values().map(|reaction| &reaction.look.group));
        separate(toggles.iter_mut().chain(&mut reactions).zip(groups));
        if toggles.len() > limits::TOGGLES {
            problems
                .push(Problem::fatal(["toggles"], format!("An avatar has at most {} toggles. Remove some.", limits::TOGGLES)));
        }
        let mut optional = vec![false; model.parts.len()];
        toggles.iter().chain(&reactions).flat_map(|change| &change.show).for_each(|&part| optional[part] = true);

        for (name, settings) in &manifest.parts {
            let mut own = (0..model.parts.len()).filter(|&part| model.parts[part].name == *name).peekable();
            if own.peek().is_none() {
                problems.push(Problem::fatal(["parts", name], format!("no part is named `{name}`. Remove it.")));
            }
            own.for_each(|part| optional[part] |= settings.hidden);
        }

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

/// Makes every look put back the shapes that others of its group move, so that a later one does not mix with them.
fn separate<'a>(looks: impl Iterator<Item = (&'a mut Change, &'a String)>) {
    let mut groups: BTreeMap<&String, Vec<&mut Change>> = BTreeMap::new();
    looks.filter(|(_, group)| !group.is_empty()).for_each(|(change, group)| groups.entry(group).or_default().push(change));
    let mut left = limits::PUT_BACK;
    for changes in groups.into_values() {
        let moved: BTreeSet<usize> = changes.iter().flat_map(|change| &change.shapes).map(|(shape, _)| *shape).collect();
        left = left.saturating_sub(moved.len() * changes.len());
        for change in changes.into_iter().filter(|_| left > 0) {
            let own: BTreeSet<usize> = change.shapes.iter().map(|(shape, _)| *shape).collect();
            change.shapes.extend(moved.difference(&own).map(|shape| (*shape, 0.0)));
        }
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

/// The author's physics take the place of the model's own on the same bones, but keep what those bones can hit.
fn add_springs(manifest: &Manifest, model: &mut Model, problems: &mut Vec<Problem>) -> Result<()> {
    let mut colliders = BTreeMap::new();
    for (name, settings) in &manifest.colliders {
        match chain::collider(model, settings) {
            Some(collider) => _ = colliders.insert(name.as_str(), collider),
            None => problems.push(Problem::fatal(["colliders", name, "bone"], no_bone(&settings.bone))),
        }
    }
    let mut roots = Vec::new();
    for (name, settings) in &manifest.springs {
        match model.bone(&settings.bone) {
            Some(root) => roots.push((root, settings)),
            None => problems.push(Problem::fatal(["springs", name, "bone"], no_bone(&settings.bone))),
        }
        for collider in settings.colliders.iter().filter(|collider| !manifest.colliders.contains_key(*collider)) {
            let message = format!("no collider is named `{collider}`. Remove it or choose another.");
            problems.push(Problem::fatal(["springs", name, "colliders", collider], message));
        }
    }
    let mut own = std::mem::take(&mut model.springs);
    let mut begins = vec![false; model.bones.len()];
    roots.iter().for_each(|(root, _)| begins[*root] = true);
    // Counted one by one, before a thousand chains of a thousand bones fill the memory.
    let mut work = limits::SPRINGS.quota();
    let mut springs = Vec::new();
    for (root, settings) in roots {
        let hit = settings.colliders.iter().filter_map(|name| colliders.get(name.as_str()).copied()).collect();
        let mut spring = chain::spring(model, root, settings, &begins, hit);
        let mut taken = vec![false; model.bones.len()];
        spring.joints.iter().for_each(|joint| taken[joint.bone] = true);
        for own in &mut own {
            let before = own.joints.len();
            own.joints.retain(|joint| !taken[joint.bone]);
            if own.joints.len() < before {
                spring.colliders.extend(&own.colliders);
            }
        }
        work.take(limits::spring_work(&spring))?;
        springs.push(spring);
    }
    springs.extend(own.into_iter().filter(|spring| !spring.joints.is_empty()));
    model.springs = springs;
    // Whatever hangs on another chain comes after it.
    model.springs.sort_by_key(|spring| spring.joints[0].bone);
    if model.springs.iter().all(chain::is_sound) {
        Ok(())
    } else {
        Err(Error::Model("its physics have numbers that make no sense"))
    }
}

fn no_bone(name: &str) -> String {
    format!("no bone is named `{name}`. Choose another one.")
}
