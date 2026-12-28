//! Turns models of other programs into avatars: FBX, Unity packages, Blender files, and archives with any of them.
//!
//! Everything becomes a `.glb` model with small textures inside, so that the engine and the games know a single format.

mod blender;
mod fbx;
mod files;
mod glb;
mod looks;
mod moods;
mod offer;
mod outside;
mod physics;
mod pictures;
mod portrait;
mod rig;
mod scene;
mod unity;

use std::collections::{BTreeMap, BTreeSet, HashSet};
use std::path::{Path, PathBuf};
use std::thread;

use image::{DynamicImage, RgbaImage};
use sona::manifest::{Look, Manifest, MaterialSettings, Toggle};
use sona::{HumanBone, Package, import};
use twox_hash::XxHash64;

pub use files::{Files, PICTURES};
use files::{MODELS, ending, stem};
use glb::Picture;
pub use offer::{Bundle, Kind, Model, Offer};
pub use outside::outside;
pub use portrait::face;
use scene::{Alpha, Material, Piece, Scene};
use unity::fury::Fury;
use unity::stage::{Bumper, Stage, Swing};

/// Bytes of a model that can still be sent to other players.
const SENDABLE: usize = 30 << 20;
/// Pixels along the side of pictures that only add to another one.
const DETAIL: u32 = 1024;

pub type Result<T, E = Error> = std::result::Result<T, E>;

#[derive(Debug, thiserror::Error)]
pub enum Error {
    #[error("there is no model in it")]
    NoModel,
    #[error("`{0}` has to be unpacked first")]
    Packed(String),
    #[error("`{0}` is locked with a password and has to be unpacked first")]
    Locked(String),
    #[error("this is no picture")]
    NoPicture,
    #[error("Blender is not installed")]
    NoBlender,
    #[error("Blender could not open it: {0}")]
    Blender(String),
    #[error("`{0}` is damaged: {1}")]
    Damaged(String, String),
    #[error("the file `{0}` is missing")]
    Missing(String),
    #[error("it is larger than 4 GB unpacked")]
    TooLarge,
    #[error(transparent)]
    Avatar(#[from] sona::Error),
    #[error(transparent)]
    Io(#[from] std::io::Error),
}

pub enum Answer {
    Avatar(Opened),
    /// The names of several packages or models, one of which has to be named.
    Choose(Vec<String>),
}

pub struct Opened {
    pub package: Package,
    /// Names of textures that the model wants but that were nowhere.
    pub missing: Vec<String>,
}

/// A model that was found, as far as it had to be read to know what it is.
enum Found {
    /// A file that the engine reads, or that waits for Blender.
    File,
    Scene(Box<Draft>),
}

struct Draft {
    scene: Scene,
    humans: scene::Humans,
    swings: Vec<Swing>,
    bumpers: Vec<Bumper>,
    descriptor: Option<looks::Descriptor>,
    furies: Vec<Fury>,
    mouth: Option<String>,
    blink: Option<String>,
    /// Prefabs show a model as its nodes stand. A model on its own shows where its skin was bound.
    is_prefab: bool,
}

/// Makes an avatar of files or a folder. `which` has the names that were chosen so far: one of several packages, and one of
/// several models.
pub fn open(paths: &[PathBuf], which: &[String]) -> Result<Answer> {
    if let Some(finished) = finished(paths) {
        return finished.map(Answer::Avatar);
    }
    let offer = Offer::new(paths)?;
    let mut which = which.iter().peekable();
    let bundles = offer.bundles();
    let bundle = match which.next_if(|_| !bundles.is_empty()) {
        Some(name) => &bundles.iter().find(|bundle| bundle.name == *name).ok_or(Error::NoModel)?.path,
        None if bundles.is_empty() => "",
        None => return Ok(Answer::Choose(bundles.into_iter().map(|bundle| bundle.name).collect())),
    };
    let models = offer.models(bundle)?;
    let model = match which.next() {
        Some(name) => models.iter().find(|model| model.name == *name).ok_or(Error::NoModel)?,
        None if models.len() == 1 => &models[0],
        None => return Ok(Answer::Choose(models.into_iter().map(|model| model.name).collect())),
    };
    offer.take(bundle, &model.path).map(Answer::Avatar)
}

/// Reads a picture for a material, and writes it as the engine wants it.
pub fn picture(path: &Path) -> Result<Vec<u8>> {
    let image = pictures::read(&path.to_string_lossy(), &std::fs::read(path)?).ok_or(Error::NoPicture)?;
    let is_clear = image.pixels().any(|pixel| pixel.0[3] < 255);
    Ok(pictures::write(&image, is_clear).1)
}

/// Whether there is somebody in a model, and not only clothes or ears for somebody else. Those come with a whole skeleton, too.
pub fn is_somebody(model: &sona::model::Model) -> bool {
    use HumanBone::{Chest, Head, Hips, Neck, Spine, UpperChest};
    let mut moves = vec![false; model.bones.len()];
    for vertex in &model.vertices {
        (0..4).filter(|&i| vertex.weights[i] > 0.3).for_each(|i| moves[vertex.joints[i] as usize] = true);
    }
    if model.human[Hips].is_none() || model.human[Head].is_none() {
        // Nobody knows these bones, but a thing would not have so many.
        return moves.iter().filter(|moves| **moves).count() > 12;
    }
    // Hair belongs to the head, and a skirt to the hips.
    let holder = |bone: usize| {
        let human = |bone: &usize| HumanBone::ALL.iter().copied().find(|human| model.human[*human] == Some(*bone));
        std::iter::successors(Some(bone), |&bone| model.bones[bone].parent).find_map(|bone| human(&bone))
    };
    let held: HashSet<HumanBone> = (0..moves.len()).filter(|&bone| moves[bone]).filter_map(holder).collect();
    held.contains(&Head) && [Hips, Spine, Chest, UpperChest, Neck].iter().any(|bone| held.contains(bone))
}

/// The avatar in a folder that somebody works on.
pub fn finished(paths: &[PathBuf]) -> Option<Result<Opened>> {
    let [folder] = paths else { return None };
    folder.join("sona.json").is_file().then(|| Ok(Package::read_folder(folder)?.into()))
}

/// Makes an avatar of one of the files. With `glance`, textures get no more pixels than that along each side.
fn convert(path: &str, name: &str, files: &mut Files, glance: Option<u32>) -> Result<Opened> {
    let kind = ending(path);
    let draft = match &*kind {
        "sona" => return Ok(Package::unzip(&files.read(path)?)?.into()),
        "blend" => Draft::new(blender::read(path, files)?),
        _ => match look(path, &kind, files)?.ok_or(Error::NoModel)?.0 {
            Found::Scene(draft) => *draft,
            Found::File => {
                let mut manifest = import::describe(&files.read(path)?)?;
                manifest.model = path.rsplit('/').next().unwrap_or(path).to_owned();
                return Ok(pack(name, manifest, files.read(path)?.to_vec())?.into());
            }
        },
    };
    draft.finish(name, files, glance)
}

/// The names and paths of the best models in the files: finished avatars first, then what tells most about materials and physics.
fn find(files: &mut Files) -> Result<Vec<(String, String)>> {
    let mut others = Vec::new();
    let mut trouble = None;
    for kind in MODELS {
        let mut paths: Vec<String> = files.paths().filter(|path| ending(path) == kind).map(str::to_owned).collect();
        if paths.len() > 1 {
            // Authors like to put a model beside the package that has it too. There, Unity knows more about it.
            paths.sort_by_key(|path| !files.contains(&format!("{path}.meta")));
            let mut known = HashSet::new();
            paths.retain(|path| {
                let bytes = files.read(path).map(|bytes| XxHash64::oneshot(0, &bytes));
                bytes.map_or(true, |bytes| known.insert((stem(path).to_owned(), bytes)))
            });
        }
        let mut people = Vec::new();
        for path in &paths {
            let own = (label(path, &paths), path.clone());
            match look(path, kind, files) {
                Ok(Some((found, true))) => {
                    let is_avatar = matches!(found, Found::Scene(draft) if draft.descriptor.is_some());
                    people.push((is_avatar, own));
                }
                Ok(Some((_, false))) => others.push(own),
                Ok(None) => {}
                Err(error) => trouble = trouble.or(Some(error)),
            }
        }
        // Clothes have the bones of a body, too. What VRChat accepts as an avatar is one.
        if people.iter().any(|(is_avatar, _)| *is_avatar) {
            people.retain(|(is_avatar, _)| *is_avatar);
        }
        if !people.is_empty() {
            return Ok(people.into_iter().map(|(_, own)| own).collect());
        }
    }
    // Things without bones, such as a hat. The first kind that has any is enough.
    let kind = others.first().map(|(_, path)| ending(path));
    others.retain(|(_, path)| Some(ending(path)) == kind);
    if others.is_empty() { Err(trouble.unwrap_or(Error::NoModel)) } else { Ok(others) }
}

/// Reads a model, and whether it is somebody. None if there is nothing to see in it.
fn look(path: &str, kind: &str, files: &mut Files) -> Result<Option<(Found, bool)>> {
    if !matches!(kind, "prefab" | "unity" | "fbx") {
        return Ok(Some((Found::File, true)));
    }
    let stage = Stage::build(files, path)?;
    let mut draft = Draft {
        is_prefab: kind != "fbx",
        swings: stage.swings,
        bumpers: stage.bumpers,
        descriptor: stage.descriptor,
        furies: stage.furies,
        mouth: stage.mouth,
        blink: stage.blink,
        ..Draft::new(stage.scene)
    };
    if !stage.humans.is_empty() {
        draft.humans = rig::humans(&draft.scene, &stage.humans);
    }
    let is_somebody = [HumanBone::Hips, HumanBone::Head].iter().all(|bone| draft.humans.contains_key(bone));
    Ok((!draft.scene.meshes.is_empty()).then(|| (Found::Scene(draft.into()), is_somebody)))
}

/// The name of a file, with as many of its folders as it takes to tell it from the others.
fn label(path: &str, all: &[impl AsRef<str>]) -> String {
    let plain = |path: &str| path.rsplit_once('.').map_or(path.to_owned(), |(plain, _)| plain.to_owned());
    let end = |path: &str, count: usize| {
        let parts: Vec<String> = plain(path).split('/').map(str::to_owned).collect();
        parts[parts.len().saturating_sub(count)..].join("/")
    };
    let is_unique = |count: &usize| all.iter().filter(|other| end(other.as_ref(), *count) == end(path, *count)).count() == 1;
    (1..=path.matches('/').count()).find(is_unique).map_or_else(|| plain(path), |count| end(path, count))
}

impl From<Package> for Opened {
    fn from(package: Package) -> Self {
        Self { package, missing: Vec::new() }
    }
}

impl Draft {
    fn new(scene: Scene) -> Self {
        let humans = rig::humans(&scene, &[]);
        Self {
            scene,
            humans,
            swings: Vec::new(),
            bumpers: Vec::new(),
            descriptor: None,
            furies: Vec::new(),
            mouth: None,
            blink: None,
            is_prefab: false,
        }
    }

    /// Switches off meshes that lie around beside a body, such as helpers of the program that made it.
    fn tidy(&mut self) {
        let Some(&hips) = self.humans.get(&HumanBone::Hips) else { return };
        let nodes = &self.scene.nodes;
        let hangs = |node: usize| {
            std::iter::successors(Some(node), |&node| nodes[node].parent).take(nodes.len()).any(|node| node == hips)
        };
        for mesh in self.scene.meshes.iter_mut().filter(|mesh| mesh.joints.is_empty()) {
            mesh.is_hidden |= !hangs(mesh.node);
        }
    }

    fn finish(mut self, name: &str, files: &mut Files, glance: Option<u32>) -> Result<Opened> {
        if !self.is_prefab {
            self.tidy();
        }
        let chains = physics::chains(&self.scene, &self.humans, &self.swings, &self.bumpers);
        let swinging = physics::nodes(&self.scene, &chains, &self.bumpers);
        let descriptor = self.descriptor.take();
        let switches = descriptor.map(|descriptor| looks::read(&mut self.scene, &descriptor, &self.furies, files));
        let switches = switches.unwrap_or_default();
        for (mesh, shape) in looks::taken_back(&switches) {
            self.scene.meshes[mesh].undone.push(shape);
        }
        let swaps = looks::swaps(&switches);
        let (body, bone_of) = self.scene.stand(!self.is_prefab, &self.humans, &swinging);
        if body.pieces.iter().all(|piece| piece.parts.is_empty()) {
            return Err(Error::NoModel);
        }
        let mut materials = self.scene.materials.clone();
        if !self.is_prefab {
            guess_textures(&mut materials, files);
        }
        let mesh_bytes = body.pieces.iter().map(|piece| piece.positions.len() * 40 + piece.parts.len() * 1000).sum();
        let (pictures, missing) = dress(&mut materials, &body.pieces, &swaps, files, mesh_bytes, glance);
        let faces = rig::faces(&self.scene, self.mouth, self.blink);
        let model = glb::write(&body, &materials, &swaps, &pictures, &faces);

        let bone_name = |node: usize| body.bones[bone_of[&node]].name.clone();
        let mut manifest = Manifest { model: "model.glb".into(), ..Manifest::default() };
        physics::write(chains, &self.bumpers, (&self.scene, &self.humans), (&body, &bone_of), &mut manifest);
        let parts: Vec<String> = body.pieces.iter().map(|piece| piece.name.clone()).collect();
        for Material { name, tone, .. } in &materials {
            if let Some([wheel, saturation, brightness]) = *tone {
                // Half a turn to the left is shorter than one and a half to the right.
                let hue = (wheel - wheel.round()) * 360.0;
                manifest.materials.insert(name.clone(), MaterialSettings { hue, saturation, brightness, ..Default::default() });
            }
        }
        let faces = looks::write(switches, &self.scene, &parts, &mut manifest);
        moods::write(&faces, &mut manifest);
        // The engine knows bones by their names. It has to be told only where they do not say enough.
        let known = import::import(&model, 1)?;
        fit(&mut manifest, &known);
        // What no switch shows gets one of its own.
        for piece in body.pieces.iter().filter(|piece| piece.is_hidden && !piece.parts.is_empty()) {
            let is_shown = |toggle: &Toggle| toggle.look.show.contains(&piece.name);
            if !manifest.toggles.values().any(is_shown) {
                let look = Look { show: vec![piece.name.clone()], ..Look::default() };
                let is_new = !manifest.toggles.contains_key(&piece.name);
                let name = if is_new { piece.name.clone() } else { format!("{} 2", piece.name) };
                manifest.toggles.insert(name, Toggle { look, ..Toggle::default() });
            }
        }
        manifest.toggles.truncate(sona::limits::TOGGLES);
        for &human in HumanBone::ALL {
            let guessed = known.human[human].map(|bone| known.bones[bone].name.clone());
            let right = self.humans.get(&human).map(|&node| bone_name(node));
            if let Some(right) = right.filter(|right| guessed.as_ref() != Some(right)) {
                manifest.bones.insert(human.name().into(), right);
            }
        }
        Ok(Opened { package: pack(name, manifest, model)?, missing })
    }
}

/// Leaves out of the looks what did not make it into the model, such as a mesh without triangles.
fn fit(manifest: &mut Manifest, model: &sona::model::Model) {
    let is_part = |name: &String| model.parts.iter().any(|part| part.name == *name);
    let is_material = |name: &String| model.materials.iter().any(|material| material.name == *name);
    let fits = |look: &mut Look| {
        look.show.retain(is_part);
        look.hide.retain(is_part);
        look.materials.retain(|from, to| is_material(from) && is_material(to));
        look.shapes.retain(|name, _| model.shapes.iter().any(|shape| shape.name == *name));
        !(look.show.is_empty() && look.hide.is_empty() && look.materials.is_empty() && look.shapes.is_empty())
    };
    manifest.materials.retain(|name, _| is_material(name));
    manifest.toggles.retain(|_, toggle| fits(&mut toggle.look));
    manifest.reactions.retain(|_, reaction| fits(&mut reaction.look));
}

/// Puts the model and a complete description of it into a package.
fn pack(name: &str, mut manifest: Manifest, model: Vec<u8>) -> Result<Package> {
    let plain: String =
        name.to_lowercase().chars().map(|letter| if letter.is_ascii_alphanumeric() { letter } else { ' ' }).collect();
    let mut words: Vec<String> = plain.split_whitespace().map(str::to_owned).collect();
    if !name.is_ascii() {
        // Names in other alphabets would all look the same.
        words.push(format!("{:x}", XxHash64::oneshot(0, name.as_bytes())));
    }
    manifest.id = format!("local.{}", words.join("-"));
    if manifest.name.is_empty() {
        manifest.name = name.to_owned();
    }
    if manifest.version.is_empty() {
        manifest.version = "1.0.0".into();
    }
    let mut package = Package::default();
    package.files.insert(manifest.model.clone(), model);
    package.set_manifest(&manifest);
    Ok(package)
}

/// Finds pictures for materials that name none, as in most models that were made for Unity.
fn guess_textures(materials: &mut [Material], files: &Files) {
    const OTHERS: [&str; 22] = [
        "normal",
        "nrm",
        "norm",
        "bump",
        "mask",
        "emission",
        "emissive",
        "emit",
        "metal",
        "metallic",
        "rough",
        "roughness",
        "smoothness",
        "ao",
        "occlusion",
        "matcap",
        "uv",
        "guide",
        "shadow",
        "outline",
        "ramp",
        "height",
    ];
    let words = |name: &str| -> Vec<String> {
        name.to_lowercase()
            .split(|letter: char| !letter.is_alphanumeric())
            .filter(|word| !word.is_empty())
            .map(str::to_owned)
            .collect()
    };
    let is_color = |path: &&str| {
        files::PICTURES.contains(&&*ending(path)) && !words(stem(path)).iter().any(|word| OTHERS.contains(&word.as_str()))
    };
    let mut all: Vec<&str> = files.paths().filter(is_color).collect();
    // The same picture may lie there as a Photoshop file, too.
    let rank = |path: &str| files::PICTURES.iter().position(|picture| *picture == ending(path));
    all.sort_by_key(|path| rank(path));
    let mut names = BTreeSet::new();
    all.retain(|path| names.insert(stem(path).to_lowercase()));
    // Words that say nothing about which part of the body it is.
    const EMPTY: [&str; 10] = ["mat", "material", "tex", "texture", "color", "albedo", "diffuse", "base", "main", "map"];
    for material in materials.iter_mut().filter(|material| material.texture.is_none()) {
        let own: Vec<String> = words(&material.name).into_iter().filter(|word| !EMPTY.contains(&word.as_str())).collect();
        let score = |path: &str| {
            let mut name = words(stem(path));
            name.retain(|word| !EMPTY.contains(&word.as_str()));
            let shared = own.iter().filter(|word| word.len() > 2 && name.contains(word)).count();
            if name == own { usize::MAX } else { shared }
        };
        let best = all.iter().filter(|path| !own.is_empty() && score(path) > 0);
        let best = best.max_by_key(|path| (score(path), std::cmp::Reverse(path.len())));
        if let Some(path) = best.or(all.first().filter(|_| all.len() == 1)) {
            material.texture = Some((*path).to_owned());
            material.color = [1.0; 4];
        }
    }
}

/// Makes one picture out of those that limit the glow of a material. Without one of them it would glow where it should not.
fn limit_glow(material: &mut Material, images: &mut BTreeMap<String, RgbaImage>) {
    let layers: Option<Vec<&RgbaImage>> = material.glow_textures.iter().map(|path| images.get(path)).collect();
    match layers.as_deref() {
        _ if material.glow == [0.0; 3] => material.glow_textures.clear(),
        None => (material.glow, material.glow_textures) = ([0.0; 3], Vec::new()),
        // One picture does it by itself.
        Some([] | [_]) => {}
        Some(layers) => {
            let image = pictures::multiply(layers, DETAIL);
            if image.pixels().all(|pixel| pixel.0[..3] == [0; 3]) {
                (material.glow, material.glow_textures) = ([0.0; 3], Vec::new());
            } else {
                let name = material.glow_textures.join(" * ");
                images.insert(name.clone(), image);
                material.glow_textures = vec![name];
            }
        }
    }
}

/// Reads the textures of everything that is worn, finds out where they are transparent, and makes them small enough to send.
fn dress(
    materials: &mut [Material],
    pieces: &[Piece],
    swaps: &[(usize, usize)],
    files: &mut Files,
    others: usize,
    glance: Option<u32>,
) -> (BTreeMap<String, Picture>, Vec<String>) {
    let worn = pieces.iter().flat_map(|piece| &piece.parts).map(|(material, _)| *material);
    let worn: BTreeSet<usize> = worn.chain(swaps.iter().map(|(_, to)| *to)).collect();
    let mut wanted: BTreeMap<String, u32> = BTreeMap::new();
    for material in worn.iter().map(|&i| &materials[i]) {
        let glow = material.glow_textures.iter().filter(|_| material.glow != [0.0; 3]).map(|path| (path, DETAIL));
        let others = material.texture.iter().map(|path| (path, pictures::SIDE));
        for (path, side) in glow.chain(others).chain(material.normal_texture.iter().map(|path| (path, DETAIL))) {
            let known = wanted.entry(path.clone()).or_default();
            *known = side.min(glance.unwrap_or(side)).max(*known);
        }
    }
    let read: Vec<_> =
        wanted.iter().map(|(path, side)| (path.clone(), *side, files.read(path).ok().map(|bytes| bytes.to_vec()))).collect();
    let decoded = in_parallel(read, |(path, side, bytes)| {
        let image = bytes.and_then(|bytes| pictures::read(&path, &bytes));
        (path, image.map(|image| pictures::shrink(DynamicImage::ImageRgba8(image), side).into_rgba8()))
    });
    let mut images: BTreeMap<String, RgbaImage> = BTreeMap::new();
    let mut missing = Vec::new();
    for (path, image) in decoded {
        match image {
            Some(image) => _ = images.insert(path, image),
            None => missing.push(path.rsplit('/').next().unwrap_or(&path).to_owned()),
        }
    }
    for &i in &worn {
        limit_glow(&mut materials[i], &mut images);
    }
    let used = |path: &String| {
        worn.iter().map(|&i| &materials[i]).any(|material| {
            let mut own = material.texture.iter().chain(&material.glow_textures).chain(&material.normal_texture);
            own.any(|own| own == path)
        })
    };
    images.retain(|path, _| used(path));

    let mut clear: BTreeSet<String> = BTreeSet::new();
    for &i in &worn {
        let material = &mut materials[i];
        let image = material.texture.as_ref().and_then(|path| images.get(path));
        let uvs = pieces.iter().flat_map(|piece| {
            let parts = piece.parts.iter().filter(move |(material, _)| *material == i || swaps.contains(&(*material, i)));
            parts
                .flat_map(|(_, triangles)| triangles.as_chunks::<3>().0)
                .map(|triangle| triangle.map(|corner| piece.uvs[corner as usize]))
        });
        let alpha = match image {
            // Glass and the like has one transparency for all of it.
            _ if material.color[3] < 0.99 && material.alpha == Some(Alpha::Blend) => Alpha::Blend,
            Some(image) => pictures::alpha(image, uvs, material.alpha),
            None => Alpha::Opaque,
        };
        material.alpha = Some(alpha);
        if alpha != Alpha::Opaque {
            clear.extend(material.texture.clone());
        } else {
            material.color[3] = 1.0;
        }
    }
    let written = in_parallel(images.into_iter().collect(), |(path, image)| {
        let (mime, bytes) = pictures::write(&image, clear.contains(&path));
        (path, image, Picture { mime, bytes })
    });
    let mut written: Vec<(String, RgbaImage, Picture)> = written;
    loop {
        let total: usize = written.iter().map(|(.., picture)| picture.bytes.len()).sum();
        let largest = written
            .iter_mut()
            .filter(|(_, image, _)| image.width().max(image.height()) > 512)
            .max_by_key(|(.., picture)| picture.bytes.len());
        let Some((path, image, picture)) = largest.filter(|_| total + others > SENDABLE) else { break };
        let side = image.width().max(image.height()) / 2;
        *image = pictures::shrink(DynamicImage::ImageRgba8(std::mem::take(image)), side).into_rgba8();
        let (mime, bytes) = pictures::write(image, clear.contains(path));
        *picture = Picture { mime, bytes };
    }
    (written.into_iter().map(|(path, _, picture)| (path, picture)).collect(), missing)
}

/// Works on every item, with all processors but in the same order.
fn in_parallel<T: Send, R: Send>(items: Vec<T>, work: impl Fn(T) -> R + Sync) -> Vec<R> {
    let most = thread::available_parallelism().map_or(4, usize::from).min(8);
    let mut done = Vec::with_capacity(items.len());
    let mut items = items.into_iter();
    loop {
        let batch: Vec<T> = items.by_ref().take(most).collect();
        if batch.is_empty() {
            return done;
        }
        let work = &work;
        done.extend(thread::scope(|scope| {
            let threads: Vec<_> = batch.into_iter().map(|item| scope.spawn(move || work(item))).collect();
            threads.into_iter().map(|thread| thread.join().expect("the work does not panic")).collect::<Vec<R>>()
        }));
    }
}
