//! What the converter knows about each hero, and which bones of the game are human ones.

use std::collections::HashMap;
use std::fs;
use std::ops::Range;
use std::path::Path;

use anyhow::{Context, Result, ensure};
use glam::{EulerRot, Mat4, Quat, Vec3};
use include_dir::{Dir, include_dir};
use indexmap::IndexMap;
use serde::{Deserialize, Serialize};
use sona::HumanBone;

use crate::dmx::Dmx;
use crate::kv3::{Document, Node};
use crate::tools::Tools;

static HEROES: Dir = include_dir!("$CARGO_MANIFEST_DIR/../heroes");

/// Shapes of a hero's face that an avatar's shapes stand in for: the shape, how much of it, and the side of the face.
pub const FACE: [(&str, &str, f32, Option<Side>); 6] = [
    ("jawOpen", "aa", 1.0, None),
    ("jawOpen_50", "aa", 0.5, None),
    ("eyeClosedL", "blink", 1.0, Some(Side::Left)),
    ("eyeClosedL_50", "blink", 0.5, Some(Side::Left)),
    ("eyeClosedR", "blink", 1.0, Some(Side::Right)),
    ("eyeClosedR_50", "blink", 0.5, Some(Side::Right)),
];

/// Meshes with less weight than this on human bones are weapons, pets and tools.
const BODY_SHARE: f32 = 0.2;

#[derive(Clone, Copy, PartialEq)]
pub enum Side {
    Left,
    Right,
}

/// Heroes whose bodies are not human enough for an avatar.
const NOT_HUMAN: [&str; 3] = ["krill", "ratking", "baba"];

/// One file of the `heroes` folder. Everything else comes from the hero's model.
#[derive(Clone, Default, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Hero {
    /// The name to choose it by, which is the name of the file.
    #[serde(skip)]
    pub id: String,
    pub name: String,
    /// The name in the game's files, which leads to the name in other languages.
    pub code: String,
    /// The game's own picture of the hero.
    pub portrait: String,
    pub model: String,
    /// Meshes to leave alone although they hang on the body, such as cards in a hand.
    #[serde(default)]
    pub keep: Vec<String>,
    /// Meshes to remove although they do not hang on human bones, such as a jacket.
    #[serde(default)]
    pub hide: Vec<String>,
    /// The avatar's shape for meshes that show another face, such as closed eyes.
    #[serde(default)]
    pub faces: IndexMap<String, String>,
    /// Another one means that an update of the game changed the model.
    #[serde(skip)]
    pub checksum: Option<u32>,
}

/// What the game itself tells about a hero.
#[derive(Serialize, Deserialize)]
struct Found {
    code: String,
    name: String,
    portrait: String,
    model: String,
    checksum: Option<u32>,
}

#[derive(Serialize, Deserialize)]
struct Kept {
    /// See [`Tools::version`].
    version: u64,
    heroes: Vec<Found>,
}

impl Hero {
    /// The heroes as this copy of the game has them. An update can move a model, or bring somebody whom no file here knows.
    /// Without the game or the viewer, they are those of the files.
    pub fn here(tools: &Tools, folder: &Path) -> Result<Vec<Self>> {
        let known = Self::all()?;
        let Ok(found) = find_all(tools, folder) else { return Ok(known) };
        let mut known: HashMap<String, Self> = known.into_iter().map(|hero| (hero.code.clone(), hero)).collect();
        let heroes = found.into_iter().map(|Found { code, name, portrait, model, checksum }| {
            let new = || Self { id: code.clone(), name, code: code.clone(), ..Self::default() };
            Self { portrait, model, checksum, ..known.remove(&code).unwrap_or_else(new) }
        });
        Ok(heroes.collect())
    }

    pub fn all() -> Result<Vec<Self>> {
        let read = |file: &include_dir::File| {
            let mut hero: Self = serde_json::from_slice(file.contents()).with_context(|| file.path().display().to_string())?;
            hero.id = file.path().file_stem().unwrap_or_default().to_string_lossy().into_owned();
            Ok(hero)
        };
        HEROES.files().map(read).collect()
    }

    pub fn find(heroes: Vec<Self>, name: &str) -> Result<Self> {
        let is_it = |hero: &Self| [&hero.id, &hero.name, &hero.code].iter().any(|known| known.eq_ignore_ascii_case(name));
        let hero = heroes.into_iter().find(is_it);
        hero.with_context(|| format!("no hero is called `{name}`; `sona-deadlock heroes` lists them"))
    }

    /// The game's own picture, without the ending that tells whether it is still compiled.
    pub fn picture(&self) -> String {
        format!("panorama/images/heroes/{}_psd", self.portrait)
    }

    /// The compiled model, as archives name it.
    pub fn compiled(&self) -> String {
        format!("{}_c", self.model)
    }
}

/// Asks the game who can be played. That takes a moment, so the answer is kept in `folder` until the game changes.
fn find_all(tools: &Tools, folder: &Path) -> Result<Vec<Found>> {
    let (file, version) = (folder.join("heroes.json"), tools.version()?);
    let kept = fs::read(&file).ok().and_then(|bytes| serde_json::from_slice::<Kept>(&bytes).ok());
    if let Some(kept) = kept.filter(|kept| kept.version == version) {
        return Ok(kept.heroes);
    }
    let new = Kept { version, heroes: look(tools, folder)? };
    fs::write(file, serde_json::to_vec(&new)?)?;
    Ok(new.heroes)
}

fn look(tools: &Tools, folder: &Path) -> Result<Vec<Found>> {
    const LIST: &str = "scripts/heroes.vdata";
    tools.extract(&format!("{LIST}_c"), folder)?;
    let list = folder.join(LIST);
    let text = fs::read_to_string(&list).context("the game has no list of heroes")?;
    let _ = fs::remove_file(&list);
    let names = tools.names("english");
    let mut heroes = read_list(&text, &names)?;
    let known: Vec<String> = Hero::all()?.into_iter().map(|hero| hero.code).collect();
    heroes.retain(|hero| known.contains(&hero.code) || is_human(tools, hero, folder));
    ensure!(!heroes.is_empty(), "the game's list of heroes looks different now; look for a newer Sona");

    let files: HashMap<String, u32> = crate::archive::files(&tools.archive()?)?.into_iter().collect();
    heroes.iter_mut().for_each(|hero| hero.checksum = files.get(&format!("{}_c", hero.model)).copied());
    Ok(heroes)
}

fn read_list(text: &str, names: &HashMap<String, String>) -> Result<Vec<Found>> {
    let list = Node::parse(text)?;
    let heroes = list.entries().iter().filter_map(|(key, hero)| {
        let code = key.strip_prefix("hero_")?.to_owned();
        // Stand-ins for tests have no type.
        let is_played = hero.string("m_bDisabled") == "false"
            && hero.string("m_bInDevelopment") == "false"
            && hero.get("m_eHeroType").is_some();
        if !is_played || NOT_HUMAN.contains(&code.as_str()) {
            return None;
        }
        let portrait = hero.string("m_strIconHeroCard").rsplit('/').next()?.trim_end_matches(".psd").to_owned();
        let model = hero.string("m_strModelName").trim_start_matches("resource_name:").to_owned();
        let name = names.get(&code).unwrap_or(&code).clone();
        Some(Found { code, name, portrait, model, checksum: None })
    });
    Ok(heroes.collect())
}

/// Whether somebody new has the bones that an avatar needs.
fn is_human(tools: &Tools, hero: &Found, folder: &Path) -> bool {
    use HumanBone::{Head, Hips, LeftFoot, LeftHand, RightFoot, RightHand};
    let hero = Hero { id: hero.code.clone(), model: hero.model.clone(), ..Hero::default() };
    let rest = crate::rest(tools, &hero, folder);
    rest.is_ok_and(|rest| {
        [Hips, Head, LeftHand, RightHand, LeftFoot, RightFoot].iter().all(|bone| rest[*bone as usize].is_some())
    })
}

/// The human bone behind a name such as `arm_upper_L` or `finger_index_0_R`.
pub fn human_bone(name: &str) -> Option<HumanBone> {
    match name {
        "pelvis" => return Some(HumanBone::Hips),
        "spine_0" => return Some(HumanBone::Spine),
        "spine_2" => return Some(HumanBone::Chest),
        "spine_3" => return Some(HumanBone::UpperChest),
        "neck_0" => return Some(HumanBone::Neck),
        "head" => return Some(HumanBone::Head),
        _ => {}
    }
    let (part, side) = name.rsplit_once('_')?;
    let side = match side {
        "L" => "left",
        "R" => "right",
        _ => return None,
    };
    let limb = match part {
        "clavicle" => "Shoulder",
        "arm_upper" => "UpperArm",
        "arm_lower" => "LowerArm",
        "hand" => "Hand",
        "leg_upper" => "UpperLeg",
        "leg_lower" => "LowerLeg",
        "ankle" => "Foot",
        "ball" => "Toes",
        "finger_thumb_0" => "ThumbMetacarpal",
        "finger_thumb_1" => "ThumbProximal",
        "finger_thumb_2" => "ThumbDistal",
        _ => {
            let (finger, joint) = part.strip_prefix("finger_")?.rsplit_once('_')?;
            let finger = [("index", "Index"), ("middle", "Middle"), ("ring", "Ring"), ("pinky", "Little")]
                .into_iter()
                .find_map(|(known, human)| (known == finger).then_some(human))?;
            let joint = ["Proximal", "Intermediate", "Distal"].get(joint.parse::<usize>().ok()?)?;
            return HumanBone::from_name(&format!("{side}{finger}{joint}"));
        }
    };
    HumanBone::from_name(&format!("{side}{limb}"))
}

/// A bone in the rest pose of the hero, in inches, with X forward, Y left and Z up.
#[derive(Clone)]
pub struct Bone {
    pub name: String,
    pub parent: Option<usize>,
    pub world: Mat4,
}

/// The hero's model as Source 2 Viewer takes it apart.
pub struct Model {
    pub document: Document,
    pub bones: Vec<Bone>,
    pub meshes: Vec<Mesh>,
}

pub struct Mesh {
    pub file: String,
    /// Where the model names the file.
    pub place: Range<usize>,
    pub role: Role,
}

#[derive(Clone, PartialEq, Debug)]
pub enum Role {
    /// A weapon, a pet or a tool.
    Keep,
    /// A piece of the hero that the avatar replaces.
    Hide,
    /// Becomes the avatar, with a shape of its face if one is named.
    Avatar(Option<String>),
}

impl Model {
    /// `mesh` reads a mesh by its path.
    pub fn read(text: String, hero: &Hero, mesh: impl Fn(&str) -> Result<Dmx>) -> Result<Self> {
        let document = Document::parse(text)?;
        let bones = skeleton(&document.root)?;
        ensure!(bones.iter().any(|bone| bone.name == "head"), "{} has no human skeleton", hero.name);

        let nodes = || document.root.of_class("RenderMeshFile").map(|node| (node.string("name"), node));
        let mut body = Vec::new();
        for (name, node) in nodes().filter(|(name, _)| base(name) == *name) {
            let is_named = |list: &[String]| list.iter().any(|entry| entry == name);
            let (on_body, has_face, size) = inspect(&mesh(node.string("filename"))?);
            if is_named(&hero.hide) || on_body && !is_named(&hero.keep) {
                body.push((name, (has_face, size)));
            }
        }
        let wearers = wearers(&document.root, &body);
        ensure!(!wearers.is_empty(), "no mesh of {} looks like a body; name it under `hide` in the hero's file", hero.name);
        let meshes = nodes().map(|(name, node)| {
            let name = base(name);
            let role = if wearers.contains(&name) {
                Role::Avatar(hero.faces.get(name).cloned())
            } else if body.iter().any(|(known, _)| *known == name) {
                Role::Hide
            } else {
                Role::Keep
            };
            let file = node.get("filename").with_context(|| format!("the mesh {name} has no file"))?;
            Ok(Mesh { file: file.text().unwrap_or_default().into(), place: file.span.clone(), role })
        });
        let meshes = meshes.collect::<Result<_>>()?;
        Ok(Self { document, bones, meshes })
    }
}

/// Simpler versions of a mesh for a distance are named after it and follow what happens to it.
fn base(mesh: &str) -> &str {
    mesh.split_once("_lod").map_or(mesh, |(base, _)| base)
}

/// The bones of a model, parents first.
pub fn skeleton(root: &Node) -> Result<Vec<Bone>> {
    let mut bones = Vec::new();
    for node in root.of_class("Skeleton").flat_map(Node::children) {
        add_bones(node, None, &mut bones)?;
    }
    Ok(bones)
}

fn add_bones(node: &Node, parent: Option<usize>, bones: &mut Vec<Bone>) -> Result<()> {
    let name = node.string("name").to_owned();
    let (place, turn) =
        node.numbers("origin").zip(node.numbers("angles")).with_context(|| format!("bone {name} has no place"))?;
    let local = Mat4::from_rotation_translation(turned(turn), place.into());
    let world = parent.map_or(local, |parent: usize| bones[parent].world * local);
    bones.push(Bone { name, parent, world });
    let index = bones.len() - 1;
    node.children().iter().try_for_each(|child| add_bones(child, Some(index), bones))
}

/// Model files give turns as pitch, yaw and roll in degrees.
fn turned([pitch, yaw, roll]: [f32; 3]) -> Quat {
    Quat::from_euler(EulerRot::ZYX, yaw.to_radians(), pitch.to_radians(), roll.to_radians())
}

/// Place and turn of a bone relative to its parent, as model files write them.
pub fn local(bones: &[Bone], bone: &Bone) -> (Vec3, Quat, [f32; 3]) {
    let local = bone.parent.map_or(bone.world, |parent| bones[parent].world.inverse() * bone.world);
    let (_, turn, place) = local.to_scale_rotation_translation();
    let (yaw, pitch, roll) = turn.to_euler(EulerRot::ZYX);
    (place, turn, [pitch, yaw, roll].map(f32::to_degrees))
}

/// Whether a mesh hangs on human bones, whether it has a face that moves, and its size.
fn inspect(dmx: &Dmx) -> (bool, bool, usize) {
    let root = &dmx.elements[0];
    let joints = root.element("model").into_iter().flat_map(|model| dmx.elements[model].elements("jointList"));
    let names = joints.map(|joint| dmx.elements[joint].name.as_str());
    let is_human: Vec<bool> = names.map(|name| human_bone(name).is_some() || name.contains("TWIST")).collect();
    let (mut human, mut all, mut size) = (0.0, 0.0, 0);
    for vertices in dmx.elements.iter().filter(|element| element.class == "DmeVertexData") {
        let joints = vertices.list("blendindices$0", i32::from_le_bytes);
        for (joint, weight) in joints.iter().zip(vertices.list("blendweights$0", f32::from_le_bytes)) {
            all += weight;
            human += if is_human.get(*joint as usize) == Some(&true) { weight } else { 0.0 };
        }
        size += joints.len();
    }
    let is_face = |name: &str| FACE.iter().any(|(shape, ..)| *shape == name);
    let has_face = root.element("combinationOperator").is_some() && dmx.elements.iter().any(|element| is_face(&element.name));
    (human > BODY_SHARE * all, has_face, size)
}

/// Chooses the pieces of the body that become the avatar, so that it shows once with every choice the game makes.
fn wearers<'a>(root: &'a Node, body: &[(&'a str, (bool, usize))]) -> Vec<&'a str> {
    let piece = |name: &str| body.iter().find(|(known, _)| *known == name).copied();
    // Each group shows one of its options, and meshes without a group always show.
    let mut groups: Vec<Vec<Vec<_>>> = Vec::new();
    for group in root.of_class("BodyGroup") {
        let pieces = |option: &'a Node| option.list("meshes").iter().filter_map(|mesh| piece(mesh.text()?)).collect();
        groups.push(group.children().iter().map(pieces).collect());
    }
    let is_grouped = |piece: &(&str, _)| groups.iter().flatten().flatten().any(|grouped| grouped == piece);
    groups.push(vec![body.iter().filter(|piece| !is_grouped(piece)).copied().collect()]);

    // The group with the moving face, or else with the largest piece.
    let rank = |(_, rank): &(&str, (bool, usize))| *rank;
    let options = groups.into_iter().max_by_key(|options| options.iter().flatten().map(rank).max());
    let mut wearers = Vec::new();
    for option in options.unwrap_or_default() {
        if !option.iter().any(|(name, _)| wearers.contains(name)) {
            wearers.extend(option.iter().max_by_key(|piece| rank(piece)).map(|(name, _)| *name));
        }
    }
    wearers
}

#[cfg(test)]
mod tests {
    use super::{Hero, human_bone, read_list};
    use sona::HumanBone::*;

    #[test]
    fn every_hero_file_is_readable() {
        let heroes = Hero::all().unwrap();
        assert!(heroes.iter().all(|hero| hero.model.ends_with(".vmdl")));
        assert_eq!(Hero::find(heroes.clone(), "Mo & Krill").map(|hero| hero.id).ok(), None);
        assert_eq!(Hero::find(heroes, "the doorman").unwrap().id, "doorman");
    }

    #[test]
    fn reads_who_can_be_played() {
        let hero = |code: &str, disabled: bool, kind: &str| {
            format!(
                r#"hero_{code} = {{ m_bDisabled = {disabled} m_bInDevelopment = false m_strModelName = resource_name:"models/{code}.vmdl"
                m_strIconHeroCard = panorama:"file://{{images}}/heroes/{code}_card.psd" {kind} }}"#
            )
        };
        const KIND: &str = r#"m_eHeroType = "ECitadelHeroType_Mystic""#;
        let heroes = [hero("haze", false, KIND), hero("krill", false, KIND), hero("dummy", false, ""), hero("old", true, KIND)];
        let text = format!("<!-- kv3 -->\n{{ generic_data_type = \"CitadelHeroData_t\" {} }}", heroes.join("\n"));
        let found = read_list(&text, &[("haze".to_owned(), "Haze".to_owned())].into()).unwrap();
        let found: Vec<_> =
            found.iter().map(|hero| [&hero.code, &hero.name, &hero.portrait, &hero.model].map(String::as_str)).collect();
        assert_eq!(found, [["haze", "Haze", "haze_card", "models/haze.vmdl"]]);
    }

    #[test]
    fn knows_the_bones_of_the_game() {
        for (name, bone) in [("pelvis", Hips), ("arm_upper_L", LeftUpperArm), ("finger_pinky_1_R", RightLittleIntermediate)] {
            assert_eq!(human_bone(name), Some(bone));
        }
        assert_eq!(human_bone("arm_upper_L_TWIST"), None);
        assert_eq!(human_bone("weapon_hand_R"), None);
    }
}
