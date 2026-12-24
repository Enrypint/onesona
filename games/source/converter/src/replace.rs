//! Puts an avatar in the place of a model of the game. Skeleton, animations, attachments, hit boxes and the ragdoll stay the
//! original's, so everything the game does with that model still fits. Only what one sees is new.

use std::collections::{BTreeMap, HashMap, HashSet};
use std::fmt::Write as _;
use std::fs;
use std::path::Path;
use std::sync::Arc;

use anyhow::{Context, Result, anyhow, ensure};
use glam::Vec3;
use sona::Avatar;
use sona::HumanBone::{
    self, Head, Hips, LeftHand, LeftLowerLeg, LeftUpperArm, LeftUpperLeg, RightHand, RightLowerLeg, RightUpperArm, RightUpperLeg,
};
use sona::model::Alpha;
use sona_native::settings::Height;

use crate::body::{Arms, Body, Slim, Triangle, Vertex, simplify};
use crate::compiler::Compiler;
use crate::gloves::Grip;
use crate::mdl::{self, Mdl, angles};
use crate::mesh::Meshes;
use crate::skeleton::{Fitted, fit};
use crate::smd::{self, numbers};
use crate::vpk::Files;

/// Where our archive keeps the originals, for the animations inside them.
const ORIGINALS: &str = "sona/original";
/// Without these an avatar has nothing to stand on.
const NEEDED: [HumanBone; 8] =
    [Hips, Head, LeftUpperArm, RightUpperArm, LeftUpperLeg, RightUpperLeg, LeftLowerLeg, RightLowerLeg];
/// How the faces of these games say what an avatar's shapes say. The parts add up to one at most.
const FACES: [(&str, &[(&str, f32)]); 7] = [
    ("aa", &[("jaw_drop", 1.0), ("right_part", 0.25), ("left_part", 0.25)]),
    ("ou", &[("right_puckerer", 0.5), ("left_puckerer", 0.5)]),
    ("blink", &[("blink", 1.0), ("right_lid_closer", 0.5), ("left_lid_closer", 0.5)]),
    ("happy", &[("smile", 1.0), ("right_corner_puller", 0.5), ("left_corner_puller", 0.5)]),
    ("sad", &[("right_corner_depressor", 0.5), ("left_corner_depressor", 0.5)]),
    ("angry", &[("right_lowerer", 0.5), ("left_lowerer", 0.5)]),
    ("surprised", &[("right_outer_raiser", 0.5), ("left_outer_raiser", 0.5)]),
];

/// A model of the player's copy of the game.
pub struct Original {
    /// Its path below `models`, without the extension.
    path: String,
    mdl: Mdl,
    ragdoll: Option<Vec<u8>>,
    /// Every animation it can play, also those of the models it includes, in the order in which the game counts them.
    /// Servers send the number of an animation and not its name.
    order: Vec<String>,
}

impl Original {
    /// None if the game has no such model. `corrections` names bones that their names do not tell, by human bone.
    pub fn read(files: &Files, path: &str, corrections: &BTreeMap<String, String>) -> Result<Option<Self>> {
        let Some(bytes) = files.read(&format!("models/{path}.mdl"))? else { return Ok(None) };
        let mut mdl = Mdl::read(bytes).with_context(|| format!("cannot read the game's model {path}"))?;
        for (human, bone) in corrections {
            let human = HumanBone::from_name(human).with_context(|| format!("no human bone is called {human}"))?;
            mdl.biped.human.iter_mut().filter(|known| **known == Some(human)).for_each(|known| *known = None);
            if let Some(place) = mdl.biped.bones.iter().position(|known| known.name == *bone) {
                mdl.biped.human[place] = Some(human);
            }
        }
        let (mut order, mut seen) = (Vec::new(), HashSet::new());
        list_sequences(files, &mdl, &mut order, &mut seen, 0)?;
        let ragdoll = files.read(&format!("models/{path}.phy"))?;
        Ok(Some(Self { path: path.into(), mdl, ragdoll, order }))
    }

    /// The human bones that a body needs and this skeleton lacks.
    pub fn missing(&self) -> Vec<&'static str> {
        NEEDED.iter().filter(|bone| self.mdl.biped.find(**bone).is_none()).map(|bone| bone.name()).collect()
    }

    fn has_hands(&self) -> bool {
        [LeftHand, RightHand].iter().any(|hand| self.mdl.biped.find(*hand).is_some())
    }

    /// The meshes of the original, for models of which a part stays.
    pub fn meshes(&self, files: &Files) -> Result<Meshes> {
        let read = |extension: &str| -> Result<Vec<u8>> {
            let path = format!("models/{}.{extension}", self.path);
            files.read(&path)?.with_context(|| format!("the game has no {path}"))
        };
        Meshes::read(self.mdl.bytes(), &read("vvd")?, &read("dx90.vtx")?)
            .with_context(|| format!("cannot read the meshes of {}", self.path))
    }

    /// Everything of the script but the meshes. `model` is the name it is compiled under.
    fn script(&self, model: &str, materials: &str, blends: bool, meshes: &str, springs: &str, bones: &str) -> String {
        let mdl = &self.mdl;
        let name = |bone: usize| &mdl.biped.bones[bone].name;
        // The compiler turns these two places by a quarter, but nothing else.
        let turned = |v: Vec3| numbers(Vec3::new(v.y, -v.x, v.z));
        let pair = |[min, max]: [Vec3; 2]| format!("{} {}", numbers(min), numbers(max));
        let mut text = format!("$modelname '{model}.mdl'\n$cdmaterials '{materials}/'\n$surfaceprop '{}'\n", mdl.surface);
        text += if blends { "$mostlyopaque\n" } else { "" };
        let _ = writeln!(text, "$eyeposition {}\n$illumposition {}", turned(mdl.eyes), turned(mdl.light));
        let _ = writeln!(text, "$bbox {}\n$cbox {}", pair(mdl.hull), pair(mdl.view));
        text += bones;
        // Bones that move nothing of ours are needed all the same: weapons hang on them.
        text.extend(mdl.biped.bones.iter().map(|bone| format!("$bonemerge '{}'\n", bone.name)));
        for attachment in &mdl.attachments {
            let (_, turn, place) = attachment.local.to_scale_rotation_translation();
            let [x, y, z] = angles(turn).to_array();
            let (bone, place) = (name(attachment.bone), numbers(place));
            let _ = writeln!(text, "$attachment '{}' '{bone}' {place} rotate {y:.4} {z:.4} {x:.4}", attachment.name);
        }
        text += meshes;
        text += springs;
        for (set, boxes) in &mdl.hitboxes {
            let _ = writeln!(text, "$hboxset '{set}'");
            for hit in boxes {
                let _ = writeln!(text, "$hbox {} '{}' {}", hit.group, name(hit.bone), pair([hit.min, hit.max]));
            }
        }
        for chain in &mdl.chains {
            let _ = writeln!(text, "$ikchain '{}' '{}' knee {}", chain.name, name(chain.end), numbers(chain.knee));
        }
        for (chain, [place, turn]) in &mdl.locks {
            let _ = writeln!(text, "$ikautoplaylock '{}' {place} {turn}", mdl.chains[*chain].name);
        }
        if let Some((_, inside)) = mdl.key_values.split_once('{') {
            let inside = inside.rsplit_once('}').map_or(inside, |(inside, _)| inside);
            // They have quotes of their own.
            let _ = writeln!(text, "$keyvalues {{{}}}", inside.replace('"', "'"));
        }
        text.extend(self.order.iter().map(|sequence| format!("$declaresequence '{sequence}'\n")));
        // The compiler wants at least one of our own. It comes last, where no game looks for it.
        text += "$sequence 'sona_rest' 'rest.smd' fps 1\n";
        let _ = writeln!(text, "$includemodel '{ORIGINALS}/{}.mdl'", self.path);
        smd::quoted(&text)
    }

    /// Compiles `<name>.qc` and gives the result the original's name, ragdoll and place.
    fn compile(&self, compiler: &Compiler, folder: &Path, name: &str, script: &str) -> Result<BTreeMap<String, Vec<u8>>> {
        fs::write(folder.join(name).with_extension("qc"), script)?;
        fs::write(folder.join("rest.smd"), smd::pose(&self.mdl.biped.bones))?;
        let built = compiler.compile(folder, name, &workshop(name), &["mdl", "vvd", "dx90.vtx"], &|| false);
        let mut built = built.map_err(|error| anyhow!("{error}\nIts whole report is in {}", folder.display()))?;
        let mdl = built.get_mut("mdl").expect("asked for");
        let checksum = mdl::adopt(mdl, &format!("{}.mdl", self.path), &self.mdl)?;
        if let Some(mut ragdoll) = self.ragdoll.clone() {
            ensure!(ragdoll.len() > 16, "the ragdoll of {} is damaged", self.path);
            ragdoll[12..16].copy_from_slice(&checksum);
            built.insert("phy".into(), ragdoll);
        }
        let mut files: BTreeMap<String, Vec<u8>> =
            built.into_iter().map(|(extension, content)| (format!("models/{}.{extension}", self.path), content)).collect();
        let original = format!("{ORIGINALS}/{}.mdl", self.path);
        files.insert(format!("models/{original}"), self.mdl.renamed(&original));
        Ok(files)
    }
}

/// The name of a model while it is compiled, away from everything of the game.
fn workshop(name: &str) -> String {
    format!("sona/workshop/{name}")
}

/// First its own, then those of every included model with all that it includes. The first of a name counts.
fn list_sequences(files: &Files, mdl: &Mdl, order: &mut Vec<String>, seen: &mut HashSet<String>, depth: usize) -> Result<()> {
    ensure!(depth < 16, "the game's models include each other");
    order.extend(mdl.sequences.iter().filter(|name| seen.insert(name.to_lowercase())).cloned());
    for path in &mdl.includes {
        // A game does without a model that is missing, too.
        if let Some(bytes) = files.read(&path.replace('\\', "/"))? {
            let included = Mdl::read(bytes).with_context(|| format!("cannot read the game's model {path}"))?;
            list_sequences(files, &included, order, seen, depth + 1)?;
        }
    }
    Ok(())
}

/// An avatar on the skeleton of a character. Its materials lie in one folder, `materials`, for all models made of it.
pub struct Dressed<'a> {
    pub avatar: &'a Arc<Avatar>,
    pub body: Body,
    pub materials: &'a str,
}

impl<'a> Dressed<'a> {
    /// Joints go where the character's are, so that animations and weapons fit.
    pub fn new(avatar: &'a Arc<Avatar>, original: &Original, max_bones: usize, materials: &'a str) -> Result<Self> {
        let missing = original.missing();
        let names = || original.mdl.biped.bones.iter().map(|bone| bone.name.as_str()).collect::<Vec<_>>().join(", ");
        ensure!(missing.is_empty(), "{} has no {}. Its bones are: {}", original.path, missing.join(", "), names());
        let game = &original.mdl.biped;
        let fitted = Fitted { bones: game.bones.clone(), ..fit(avatar, game, Height::Game, false) };
        let body = Body::new(avatar, &fitted, max_bones).map_err(|error| anyhow!(error))?;
        Ok(Self { avatar, body, materials })
    }

    /// The names of the materials that the meshes use, with the material of the avatar.
    pub fn slots(&self) -> Vec<(String, usize)> {
        self.body.slots.iter().map(|slot| (slot.name(), slot.material)).collect()
    }

    fn blends(&self) -> bool {
        self.body.slots.iter().any(|slot| self.avatar.model.materials[slot.material].alpha == Alpha::Blend)
    }

    /// The files of the character's model with the avatar in it.
    pub fn body(&self, original: &Original, compiler: &Compiler, folder: &Path) -> Result<BTreeMap<String, Vec<u8>>> {
        fs::create_dir_all(folder)?;
        smd::write_body(folder, &self.body)?;
        let meshes = smd::meshes(&self.body, "body", &self.body.pieces, face(&self.body, &original.mdl));
        let springs: String = self.body.jiggles.iter().map(|jiggle| smd::swing(&self.body, jiggle)).collect();
        let bones = smd::define_bones(&self.body.bones);
        let script = original.script(&workshop("body"), self.materials, self.blends(), &meshes, &springs, &bones);
        original.compile(compiler, folder, "body", &script)
    }

    /// The files of a weapon with new hands. None if no hands are on it. `gloves` are its old ones with all their bones, for
    /// weapons that lack some.
    pub fn weapon(
        &self,
        original: &Original,
        gloves: Option<&(Original, Meshes)>,
        meshes: &Meshes,
        compiler: &Compiler,
        folder: &Path,
    ) -> Result<Option<BTreeMap<String, Vec<u8>>>> {
        let grip = match gloves {
            Some((rig, glove)) => Grip::find(&rig.mdl.biped, glove, meshes),
            None => Grip::by_bones(&original.mdl.biped, meshes),
        };
        if grip.seen.is_empty() {
            return Ok(None);
        }
        fs::create_dir_all(folder)?;
        let held = Arms::new(&self.body, &grip.hands, &grip.seen, None, &Slim::GLOVES);
        // The hands are stood on bones of their own, but bones of the weapon carry them.
        let carried = held.vertices.into_iter().map(|vertex| {
            let weights = vertex.weights.iter().map(|&(bone, weight)| (grip.carriers[grip.seen[bone]], weight));
            Vertex { weights: simplify(weights, 0), ..vertex }
        });
        let bones = &original.mdl.biped.bones;
        let arms = Arms { bones: bones.clone(), vertices: carried.collect(), pieces: held.pieces };
        smd::write_arms(folder, &self.body, &arms)?;

        let stays = (0..meshes.groups.len()).filter(|group| !grip.gloves.contains(group));
        let of_group = |slot: usize| meshes.groups[slot].triangles.iter().map(move |&corners| Triangle { slot, corners });
        let triangles: Vec<Triangle> = stays.flat_map(of_group).collect();
        let material = |triangle: &Triangle| meshes.groups[triangle.slot].material.clone();
        fs::write(folder.join("weapon.smd"), smd::mesh(bones, &meshes.vertices, &triangles, &HashMap::new(), material))?;

        let mut lines: String = meshes.folders.iter().map(|folder| format!("$cdmaterials '{folder}'\n")).collect();
        lines += &smd::meshes(&self.body, "arms", &arms.pieces, String::new());
        lines += if triangles.is_empty() { "" } else { "$body 'weapon' 'weapon.smd'\n" };
        let script = original.script(&workshop("weapon"), self.materials, self.blends(), &lines, "", &smd::define_bones(bones));
        original.compile(compiler, folder, "weapon", &script).map(Some)
    }

    /// The files of first-person arms.
    pub fn arms(&self, original: &Original, compiler: &Compiler, folder: &Path) -> Result<BTreeMap<String, Vec<u8>>> {
        ensure!(original.has_hands(), "{} has no hands", original.path);
        fs::create_dir_all(folder)?;
        let game = &original.mdl.biped;
        let arms = Arms::new(&self.body, game, &(0..game.bones.len()).collect::<Vec<_>>(), None, &Slim::GLOVES);
        ensure!(!arms.pieces.is_empty(), "the avatar has no arms for {}", original.path);
        smd::write_arms(folder, &self.body, &arms)?;
        let meshes = smd::meshes(&self.body, "arms", &arms.pieces, String::new());
        let bones = smd::define_bones(&arms.bones);
        let script = original.script(&workshop("arms"), self.materials, self.blends(), &meshes, "", &bones);
        original.compile(compiler, folder, "arms", &script)
    }
}

/// Everything that moves the original's face, so that scenes and speech find it, and what it means for the avatar's.
fn face(body: &Body, original: &Mdl) -> String {
    let shapes = smd::shape_names(body);
    let mut text = String::new();
    for slider in &original.sliders {
        let _ = writeln!(text, "\tflexcontroller {} range {} {} '{}'", slider.kind, slider.min, slider.max, slider.name);
    }
    for shape in shapes {
        let known = FACES.iter().find(|(name, _)| *name == shape).map_or(&[][..], |(_, parts)| parts);
        let has = |name: &str| original.sliders.iter().any(|slider| slider.name == name);
        let parts: Vec<String> =
            known.iter().filter(|(name, _)| has(name)).map(|(name, share)| format!("{name} * {share}")).collect();
        let sum = if parts.is_empty() { "0".to_owned() } else { format!("min( 1, {} )", parts.join(" + ")) };
        let _ = writeln!(text, "\t%{shape} = {sum}");
    }
    text
}
