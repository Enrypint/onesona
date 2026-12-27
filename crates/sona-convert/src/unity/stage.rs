//! Puts a prefab together: models, prefabs inside of prefabs, and everything that was changed about them afterwards.

use std::collections::{HashMap, HashSet};
use std::rc::Rc;

use glam::{DQuat, DVec3};
use sona::HumanBone;

use super::fury::{self, Fury};
use super::material;
use super::notes::{self, Notes};
use super::tie::{self, Tie};
use super::yaml::{Object, Value, objects};
use crate::files::{ending, stem};
use crate::looks::Descriptor;
use crate::scene::{Material, Mesh, Node, Place, Scene};
use crate::{Files, Result, fbx, rig};

const OBJECT: u32 = 1;
const PLACE: [u32; 2] = [4, 224];
const RIGID_LOOK: u32 = 23;
const RIGID_MESH: u32 = 33;
const ANIMATOR: u32 = 95;
const SCRIPT: u32 = 114;
const SKINNED_LOOK: u32 = 137;
const INSTANCE: u32 = 1001;
/// Things that a prefab adds to a node stand behind those that are there.
const LAST: usize = usize::MAX;
/// Prefabs can hold each other in a circle when somebody edits the files.
const DEEPEST: usize = 16;
/// Lists of nodes that physics leave out and of what they can hit, in VRChat's component and in the older one.
const SKIPPED: [&str; 2] = ["ignoreTransforms", "m_Exclusions"];
const HIT: [&str; 2] = ["colliders", "m_Colliders"];
/// Entries of such a list that a change may ask for.
const LONGEST: usize = 1000;
/// Where `aa`, the open mouth, is among VRChat's shapes for speech.
const OPEN_MOUTH: usize = 10;

pub struct Stage<'a> {
    files: &'a mut Files,
    pub scene: Scene,
    pub humans: Vec<(HumanBone, usize)>,
    pub swings: Vec<Swing>,
    pub bumpers: Vec<Bumper>,
    pub descriptor: Option<Descriptor>,
    pub furies: Vec<Fury>,
    ties: Vec<Tie>,
    /// Blend shapes that open the mouth and close the eyes, as the avatar's description names them.
    pub mouth: Option<String>,
    pub blink: Option<String>,
    /// How many components of VRCFury there are.
    components: usize,
    models: HashMap<String, Rc<Model>>,
    materials: HashMap<String, Option<usize>>,
    /// Nodes that an avatar leaves behind in the editor or that a prefab removes, and meshes that it removes.
    gone: HashSet<usize>,
    gone_meshes: HashSet<usize>,
    gone_furies: HashSet<usize>,
}

/// Physics for a bone and what hangs on it.
#[derive(Clone)]
pub struct Swing {
    pub node: usize,
    /// The settings as VRChat's or the older Dynamic Bone component has them.
    pub settings: Value,
    /// Nodes that stay out of it, and what it can hit, by the place in [`Stage::bumpers`].
    pub skip: Vec<Option<usize>>,
    pub hits: Vec<Option<usize>>,
    is_off: bool,
}

/// A shape that physics can hit, as either of the two components describes it.
pub struct Bumper {
    pub node: usize,
    pub settings: Value,
    pub is_off: bool,
}

struct Model {
    scene: Scene,
    notes: Notes,
    ids: Ids,
    /// Meshes by the numbers that Unity gives to them as files.
    shapes: HashMap<i64, usize>,
}

type Ids = HashMap<i64, Thing>;

/// What a number in a file stands for.
#[derive(Clone, Copy)]
enum Thing {
    Object(usize),
    Place(usize),
    Look(usize),
    Swing(usize),
    Bumper(usize),
    /// A component of VRCFury.
    Fury(usize),
    Tie(usize),
    Descriptor,
}

#[derive(Default)]
struct Placed {
    ids: Ids,
    root: Option<usize>,
    humans: Vec<(HumanBone, usize)>,
}

impl<'a> Stage<'a> {
    /// Builds a prefab, a scene or a model.
    pub fn build(files: &'a mut Files, path: &str) -> Result<Self> {
        let mut stage = Self {
            files,
            scene: Scene::default(),
            humans: Vec::new(),
            swings: Vec::new(),
            bumpers: Vec::new(),
            descriptor: None,
            furies: Vec::new(),
            ties: Vec::new(),
            mouth: None,
            blink: None,
            components: 0,
            models: HashMap::new(),
            materials: HashMap::new(),
            gone: HashSet::new(),
            gone_meshes: HashSet::new(),
            gone_furies: HashSet::new(),
        };
        stage.humans = stage.place(path, 0)?.humans;
        stage.clear();
        // Animations know everything by where it was before the clothes went to their places.
        if let Some(descriptor) = &mut stage.descriptor {
            descriptor.nodes = stage.scene.paths(descriptor.node);
        }
        let humans = rig::humans(&stage.scene, &stage.humans);
        for link in stage.furies.iter().filter(|fury| fury.kind == "ArmatureLink") {
            fury::link(link, &mut stage.scene, &humans);
        }
        for tie in &stage.ties {
            let held = Vec::from_iter(stage.scene.above(tie.node));
            if tie.hang(&mut stage.scene, &humans) {
                // Physics go on in what has left the chain.
                let is_part = |swing: &&Swing| {
                    let mut chain = held.iter().take_while(|node| **node != swing.node);
                    held[1..].contains(&swing.node) && chain.all(|node| !swing.skip.contains(&Some(*node)))
                };
                let parts = stage.swings.iter().filter(is_part).map(|swing| Swing { node: tie.node, ..swing.clone() });
                let parts: Vec<Swing> = parts.collect();
                stage.swings.extend(parts);
            }
        }
        Ok(stage)
    }

    fn clear(&mut self) {
        self.furies.retain(|fury| !self.gone_furies.contains(&fury.component));
        self.gone.extend(self.furies.iter().filter(|fury| fury.kind == "DeleteDuringUpload").map(|fury| fury.node));
        let nodes = &self.scene.nodes;
        let is_gone = |node: usize| {
            let above = std::iter::successors(Some(node), |&node| nodes[node].parent);
            above.take(nodes.len()).any(|node| self.gone.contains(&node))
        };
        let mut i = 0;
        self.scene.meshes.retain(|mesh| {
            i += 1;
            !self.gone_meshes.contains(&(i - 1)) && !is_gone(mesh.node)
        });
        self.scene.meshes.iter_mut().for_each(|mesh| mesh.name.clone_from(&nodes[mesh.node].name));
        self.swings.retain(|swing| !swing.is_off && !is_gone(swing.node));
        self.furies.retain(|fury| !is_gone(fury.node));
        self.ties.retain(|tie| !is_gone(tie.node));
        self.bumpers.iter_mut().for_each(|bumper| bumper.is_off |= is_gone(bumper.node));
    }

    fn place(&mut self, path: &str, depth: usize) -> Result<Placed> {
        match &*ending(path) {
            "fbx" => self.model(path),
            "prefab" | "unity" if depth < DEEPEST => self.prefab(path, depth),
            _ => Ok(Placed::default()),
        }
    }

    fn read_model(&mut self, path: &str) -> Result<Rc<Model>> {
        if let Some(model) = self.models.get(path) {
            return Ok(model.clone());
        }
        let mut scene = fbx::read(path, self.files)?;
        let notes = notes::read(path, self.files);
        let tops: Vec<usize> = (0..scene.nodes.len()).filter(|&i| scene.nodes[i].parent.is_none()).collect();
        // Unity hangs everything on an object with the name of the file, unless a single node can take that place.
        let root = match tops[..] {
            [only] if !notes.keeps_root => only,
            _ => {
                scene.nodes.push(Node { name: stem(path).to_owned(), ..Node::default() });
                let root = scene.nodes.len() - 1;
                tops.iter().for_each(|&top| scene.nodes[top].parent = Some(root));
                root
            }
        };
        if !notes.keeps_order {
            let mut by_name: Vec<usize> = (0..scene.nodes.len()).collect();
            by_name.sort_by_key(|&node| scene.nodes[node].name.to_lowercase());
            by_name.into_iter().enumerate().for_each(|(order, node)| scene.nodes[node].order = order);
        }
        let place_of = |node: usize| {
            let mut names: Vec<&str> = std::iter::successors(Some(node), |&node| scene.nodes[node].parent)
                .take_while(|node| *node != root)
                .map(|node| scene.nodes[node].name.as_str())
                .collect();
            names.push("//RootNode/root");
            names.reverse();
            names.join("/")
        };
        let (mut ids, mut shapes) = (Ids::new(), HashMap::new());
        for node in 0..scene.nodes.len() {
            let place = place_of(node);
            ids.insert(notes::id("GameObject", &place), Thing::Object(node));
            ids.insert(notes::id("Transform", &format!("{place}/Transform")), Thing::Place(node));
        }
        for (i, mesh) in scene.meshes.iter().enumerate() {
            for class in ["SkinnedMeshRenderer", "MeshRenderer"] {
                ids.insert(notes::id(class, &format!("{}/{class}", place_of(mesh.node))), Thing::Look(i));
            }
            shapes.insert(notes::id("Mesh", &mesh.name), i);
        }
        for (&id, name) in &notes.names {
            let node = if name == "//RootNode" { Some(root) } else { scene.nodes.iter().position(|node| node.name == *name) };
            let mesh = scene.meshes.iter().position(|mesh| Some(mesh.node) == node || mesh.name == *name);
            let thing = match (id / 100_000) as u32 {
                OBJECT => node.map(Thing::Object),
                4 => node.map(Thing::Place),
                RIGID_LOOK | SKINNED_LOOK => mesh.map(Thing::Look),
                43 => {
                    shapes.extend(mesh.map(|mesh| (id, mesh)));
                    None
                }
                _ => None,
            };
            ids.extend(thing.map(|thing| (id, thing)));
        }
        // The root comes from the end of the list, so it is found by its number.
        ids.insert(ROOT, Thing::Object(root));
        let model = Rc::new(Model { scene, notes, ids, shapes });
        self.models.insert(path.to_owned(), model.clone());
        Ok(model)
    }

    /// Adds a copy of a model.
    fn model(&mut self, path: &str) -> Result<Placed> {
        let model = self.read_model(path)?;
        let (nodes, meshes) = (self.scene.nodes.len(), self.scene.meshes.len());
        self.scene.nodes.extend(model.scene.nodes.iter().cloned().map(|mut node| {
            node.parent = node.parent.map(|parent| parent + nodes);
            node
        }));
        let materials: Vec<usize> = model.scene.materials.iter().map(|own| self.material_of(path, &model.notes, own)).collect();
        self.scene.meshes.extend(model.scene.meshes.iter().cloned().map(|mut mesh| {
            mesh.node += nodes;
            mesh.joints.iter_mut().for_each(|(node, _)| *node += nodes);
            mesh.materials.iter_mut().for_each(|material| *material = materials[*material]);
            mesh
        }));
        let ids: Ids = model
            .ids
            .iter()
            .map(|(&id, &thing)| match thing {
                Thing::Object(node) => (id, Thing::Object(node + nodes)),
                Thing::Place(node) => (id, Thing::Place(node + nodes)),
                Thing::Look(mesh) => (id, Thing::Look(mesh + meshes)),
                same => (id, same),
            })
            .collect();
        let humans = self.humans_in(&model.notes, nodes);
        Ok(Placed { root: node_of(ids.get(&ROOT)), ids, humans })
    }

    /// The bones that the notes about a model name, among the nodes from `first` on.
    fn humans_in(&self, notes: &Notes, first: usize) -> Vec<(HumanBone, usize)> {
        let find = |name: &str| self.scene.nodes[first..].iter().position(|node| node.name == name).map(|node| node + first);
        // People often leave the jaw to Unity, which picks some bone of the hair.
        let is_sure = |human: HumanBone, name: &str| human != HumanBone::Jaw || name.to_lowercase().contains("jaw");
        let sure = notes.humans.iter().filter(|(human, name)| is_sure(*human, name));
        sure.filter_map(|(human, name)| Some((*human, find(name)?))).collect()
    }

    /// The material that Unity shows instead of one in a model: the noted one, one with its name, or its own.
    fn material_of(&mut self, model: &str, notes: &Notes, own: &Material) -> usize {
        let named = || {
            let all = self.files.paths().filter(|path| ending(path) == "mat" && stem(path) == own.name);
            all.min_by_key(|path| shared(model, path)).map(str::to_owned)
        };
        let path = notes.materials.get(&own.name).cloned().or_else(named);
        path.and_then(|path| self.material(&path)).unwrap_or_else(|| {
            self.scene.materials.push(own.clone());
            self.scene.materials.len() - 1
        })
    }

    fn material(&mut self, path: &str) -> Option<usize> {
        if let Some(known) = self.materials.get(path) {
            return *known;
        }
        let read = material::read(path, self.files).map(|material| {
            self.scene.materials.push(material);
            self.scene.materials.len() - 1
        });
        self.materials.insert(path.to_owned(), read);
        read
    }

    fn material_at(&mut self, reference: &Value) -> Option<usize> {
        let path = self.files.by_guid(reference.guid())?;
        self.material(&path)
    }

    fn prefab(&mut self, path: &str, depth: usize) -> Result<Placed> {
        let objects = objects(&self.files.text(path)?);
        let of = |class: u32| objects.iter().filter(move |object| object.class == class);
        let first = self.scene.nodes.len();
        let mut ids = Ids::new();
        // Objects of nested prefabs appear here once more, but without anything about them.
        for object in of(OBJECT).filter(|object| object.body.has("m_Name")) {
            let node = self.scene.nodes.len();
            self.scene.nodes.push(Node {
                name: object.body.get("m_Name").text().to_owned(),
                is_hidden: object.body.get("m_IsActive").text() == "0",
                order: LAST,
                ..Node::default()
            });
            if object.body.get("m_TagString").text() == "EditorOnly" {
                self.gone.insert(node);
            }
            ids.insert(object.id, Thing::Object(node));
        }
        let places = objects.iter().filter(|object| PLACE.contains(&object.class));
        for object in places.clone() {
            if let Some(node) = node_of(ids.get(&object.body.get("m_GameObject").id())) {
                self.scene.nodes[node].place = place(&object.body);
                ids.insert(object.id, Thing::Place(node));
            }
        }

        let mut instances = Vec::new();
        for object in of(INSTANCE) {
            let source = ["m_SourcePrefab", "m_ParentPrefab"].map(|key| object.body.get(key).guid());
            let source = source.into_iter().find_map(|guid| self.files.by_guid(guid));
            let Some(source) = source else { continue };
            // A part that cannot be read does not spoil the rest.
            let Ok(placed) = self.place(&source, depth + 1) else { continue };
            ids.extend(placed.ids.iter().map(|(&id, &thing)| ((id ^ object.id) & i64::MAX, thing)));
            for twin in objects.iter().filter(|twin| twin.body.get("m_PrefabInstance").id() == object.id) {
                let source = twin.body.get("m_CorrespondingSourceObject").id();
                ids.extend(placed.ids.get(&source).map(|&thing| (twin.id, thing)));
            }
            instances.push((object, placed));
        }

        for object in places {
            let father = object.body.get("m_Father").id();
            if let (Some(Thing::Place(node)), Some(parent)) = (ids.get(&object.id), node_of(ids.get(&father)))
                && *node >= first
                && object.body.has("m_Father")
            {
                self.scene.nodes[*node].parent = Some(parent).filter(|parent| parent != node);
            }
        }
        let mut humans = Vec::new();
        let mut root = None;
        for (object, placed) in instances {
            let changes = object.body.get("m_Modification");
            self.change(changes, &placed.ids, &ids);
            for list in ["m_RemovedComponents", "m_RemovedGameObjects"] {
                let removed = [changes.get(list), object.body.get(list)];
                for thing in removed.iter().flat_map(|list| list.list()).filter_map(|removed| placed.ids.get(&removed.id())) {
                    match *thing {
                        Thing::Object(node) => _ = self.gone.insert(node),
                        Thing::Look(mesh) => _ = self.gone_meshes.insert(mesh),
                        Thing::Swing(swing) => self.swings[swing].is_off = true,
                        Thing::Bumper(bumper) => self.bumpers[bumper].is_off = true,
                        Thing::Fury(component) => _ = self.gone_furies.insert(component),
                        Thing::Tie(tie) => self.ties[tie].settings.set("m_Enabled", Value::Text("0".into())),
                        Thing::Place(_) | Thing::Descriptor => {}
                    }
                }
            }
            let parent = node_of(ids.get(&changes.get("m_TransformParent").id()));
            if let Some(own) = placed.root {
                self.scene.nodes[own].parent = parent.filter(|parent| *parent != own);
                self.scene.nodes[own].order = LAST;
            }
            if parent.is_none() {
                root = root.or(placed.root);
            }
            if humans.is_empty() || (parent.is_none() && !placed.humans.is_empty()) {
                humans = placed.humans;
            }
        }
        // Components name each other, so all of them have to be known first.
        for object in &objects {
            self.component(object, &objects, &mut ids);
        }
        for object in &objects {
            if let Some(Thing::Swing(swing)) = ids.get(&object.id) {
                let list = |keys: [&'static str; 2]| -> Vec<Option<&Thing>> {
                    keys.iter().flat_map(|key| object.body.get(key).list()).map(|thing| ids.get(&thing.id())).collect()
                };
                self.swings[*swing].skip = list(SKIPPED).into_iter().map(node_of).collect();
                self.swings[*swing].hits = list(HIT).into_iter().map(bumper_of).collect();
            }
            if let Some(Thing::Tie(tie)) = ids.get(&object.id) {
                let settings = fury::with_nodes(&object.body, &|id| node_of(ids.get(&id)));
                let node = fury::node(settings.get("TargetTransform")).unwrap_or(self.ties[*tie].node);
                self.ties[*tie] = Tie { node, settings };
            }
            if let Some(Thing::Fury(component)) = ids.get(&object.id) {
                let node = |id: i64| match ids.get(&id) {
                    Some(Thing::Look(mesh)) => Some(self.scene.meshes[*mesh].node),
                    thing => node_of(thing),
                };
                let Some(own) = node(object.body.get("m_GameObject").id()) else { continue };
                self.furies.extend(fury::read(&object.body, *component, own, &node));
            }
        }
        if humans.is_empty() {
            let avatar = of(ANIMATOR).find_map(|object| self.files.by_guid(object.body.get("m_Avatar").guid()));
            let notes = avatar.map(|model| notes::read(&model, self.files)).unwrap_or_default();
            humans = self.humans_in(&notes, first);
        }
        let own_root =
            ids.values().filter_map(|thing| node_of(Some(thing))).find(|&node| self.scene.nodes[node].parent.is_none());
        Ok(Placed { root: root.or(own_root), ids, humans })
    }

    /// Reads a component that the prefab itself describes.
    fn component(&mut self, object: &Object, objects: &[Object], ids: &mut Ids) {
        let body = &object.body;
        let Some(node) = node_of(ids.get(&body.get("m_GameObject").id())) else { return };
        match object.class {
            SKINNED_LOOK => self.look(object, body.get("m_Mesh"), node, ids),
            RIGID_LOOK => {
                let is_beside = |other: &&Object| {
                    other.class == RIGID_MESH && other.body.get("m_GameObject").id() == body.get("m_GameObject").id()
                };
                if let Some(filter) = objects.iter().find(is_beside) {
                    self.look(object, filter.body.get("m_Mesh"), node, ids);
                }
            }
            SCRIPT if body.has("VisemeBlendShapes") => {
                self.descriptor.get_or_insert(Descriptor { node, settings: body.clone(), nodes: HashMap::new() });
                ids.insert(object.id, Thing::Descriptor);
                let mouth = body.get("VisemeBlendShapes").list().get(OPEN_MOUTH);
                self.mouth = mouth.map(|name| name.text().to_owned()).filter(|name| !name.is_empty());
                let eyes = body.get("customEyeLookSettings");
                let mesh = match ids.get(&eyes.get("eyelidsSkinnedMesh").id()) {
                    Some(Thing::Look(mesh)) => self.scene.meshes.get(*mesh),
                    _ => None,
                };
                let blink = notes::numbers(eyes.get("eyelidsBlendshapes")).first().and_then(|&blink| usize::try_from(blink).ok());
                self.blink = mesh.zip(blink).and_then(|(mesh, blink)| Some(mesh.shape.shapes.get(blink)?.name.clone()));
            }
            SCRIPT if (body.has("pull") && body.has("rootTransform")) || (body.has("m_Damping") && body.has("m_Root")) => {
                let root = ["rootTransform", "m_Root"].iter().find_map(|key| node_of(ids.get(&body.get(key).id())));
                let is_off = body.get("m_Enabled").text() == "0";
                let (skip, hits) = (Vec::new(), Vec::new());
                self.swings.push(Swing { node: root.unwrap_or(node), settings: body.clone(), skip, hits, is_off });
                ids.insert(object.id, Thing::Swing(self.swings.len() - 1));
            }
            SCRIPT if body.has("shapeType") || (body.has("m_Bound") && body.has("m_Center")) => {
                let is_off = body.get("m_Enabled").text() == "0";
                let root = node_of(ids.get(&body.get("rootTransform").id()));
                self.bumpers.push(Bumper { node: root.unwrap_or(node), settings: body.clone(), is_off });
                ids.insert(object.id, Thing::Bumper(self.bumpers.len() - 1));
            }
            SCRIPT if body.get("references").has("RefIds") && (body.has("content") || body.has("config")) => {
                self.components += 1;
                ids.insert(object.id, Thing::Fury(self.components));
            }
            tie::CLASS | SCRIPT if object.class == tie::CLASS || tie::is_tie(body) => {
                self.ties.push(Tie { node, settings: Value::nothing().clone() });
                ids.insert(object.id, Thing::Tie(self.ties.len() - 1));
            }
            _ => {}
        }
    }

    /// Adds a mesh that the prefab describes completely.
    fn look(&mut self, object: &Object, mesh: &Value, node: usize, ids: &mut Ids) {
        let body = &object.body;
        let Some((model, mesh)) = self.mesh_at(mesh) else { return };
        let source = &model.scene.meshes[mesh];
        let bones: Vec<Option<usize>> = body.get("m_Bones").list().iter().map(|bone| node_of(ids.get(&bone.id()))).collect();
        let joints = self.joints(&model, mesh, &bones, node);
        let looks: Vec<usize> = (0..source.materials.len())
            .map(|i| {
                let list = body.get("m_Materials").list();
                list.get(i).or(list.last()).and_then(|material| self.material_at(material)).unwrap_or_else(|| {
                    self.scene.materials.push(Material { color: [1.0; 4], ..Material::default() });
                    self.scene.materials.len() - 1
                })
            })
            .collect();
        let weights = body.get("m_BlendShapeWeights").list().iter().map(percent).collect();
        self.scene.meshes.push(Mesh {
            name: self.scene.nodes[node].name.clone(),
            node,
            shape: source.shape.clone(),
            offset: glam::DAffine3::IDENTITY,
            joints,
            materials: looks,
            weights,
            undone: Vec::new(),
            is_hidden: body.get("m_Enabled").text() == "0",
        });
        ids.insert(object.id, Thing::Look(self.scene.meshes.len() - 1));
    }

    /// Puts a mesh of a model in the place of another one, on the same bones.
    fn swap(&mut self, mesh: usize, other: &Value) {
        let Some((model, i)) = self.mesh_at(other) else { return };
        let source = &model.scene.meshes[i];
        let own = &self.scene.meshes[mesh];
        let bones: Vec<usize> = own.joints.iter().map(|(bone, _)| *bone).collect();
        let joints = self.joints(&model, i, &bones.into_iter().map(Some).collect::<Vec<_>>(), own.node);
        let mesh = &mut self.scene.meshes[mesh];
        (mesh.shape, mesh.joints) = (source.shape.clone(), joints);
        let last = mesh.materials.last().copied().unwrap_or_default();
        mesh.materials.resize(source.materials.len(), last);
    }

    /// The mesh of a model that a component names.
    fn mesh_at(&mut self, mesh: &Value) -> Option<(Rc<Model>, usize)> {
        let path = self.files.by_guid(mesh.guid()).filter(|path| ending(path) == "fbx")?;
        let model = self.read_model(&path).ok()?;
        let only = (model.scene.meshes.len() == 1).then_some(0);
        let mesh = model.shapes.get(&mesh.id()).copied().or(only)?;
        Some((model, mesh))
    }

    /// The bones of the scene for the joints of a mesh: those with the same names, or in the same order where somebody renamed
    /// them.
    fn joints(&self, model: &Model, mesh: usize, bones: &[Option<usize>], node: usize) -> Vec<(usize, glam::DAffine3)> {
        let joints = &model.scene.meshes[mesh].joints;
        let joints = joints.iter().enumerate().map(|(i, (joint, to_bone))| {
            let name = &model.scene.nodes[*joint].name;
            let named = bones.iter().flatten().find(|&&bone| self.scene.nodes[bone].name == *name);
            let ordered = || bones.get(i).copied().flatten().filter(|_| bones.len() == joints.len());
            (named.copied().or_else(ordered).unwrap_or(node), *to_bone)
        });
        joints.collect()
    }

    /// Applies what a prefab changes about another one inside of it.
    fn change(&mut self, changes: &Value, inner: &Ids, outer: &Ids) {
        // Another mesh first, because the materials are counted by its parts.
        for change in changes.get("m_Modifications").list().iter().filter(|change| change.get("propertyPath").text() == "m_Mesh")
        {
            if let Some(&Thing::Look(mesh)) = inner.get(&change.get("target").id()) {
                self.swap(mesh, change.get("objectReference"));
            }
        }
        // A rotation is changed number by number, and only those that differ are written down.
        let mut turned: HashMap<usize, [Option<f64>; 4]> = HashMap::new();
        for change in changes.get("m_Modifications").list() {
            let Some(&thing) = inner.get(&change.get("target").id()) else { continue };
            let (path, value, reference) =
                (change.get("propertyPath").text(), change.get("value"), change.get("objectReference"));
            let index = || path.split_once(".data[")?.1.strip_suffix(']')?.parse::<usize>().ok();
            match thing {
                Thing::Object(node) => match path {
                    "m_IsActive" => self.scene.nodes[node].is_hidden = value.text() == "0",
                    "m_TagString" if value.text() == "EditorOnly" => _ = self.gone.insert(node),
                    "m_TagString" => _ = self.gone.remove(&node),
                    "m_Name" => self.scene.nodes[node].name = value.text().to_owned(),
                    _ => {}
                },
                Thing::Place(node) => {
                    let (Some((list, axis)), Some(number)) = (path.split_once('.'), value.number()) else { continue };
                    let Some(axis) = ["x", "y", "z", "w"].iter().position(|name| *name == axis) else { continue };
                    let place = &mut self.scene.nodes[node].place;
                    match list {
                        "m_LocalPosition" if axis < 3 => place.position[axis] = if axis == 0 { -number } else { number },
                        "m_LocalScale" if axis < 3 => place.scale[axis] = number,
                        "m_LocalRotation" => turned.entry(node).or_default()[axis] = Some(number),
                        _ => {}
                    }
                }
                Thing::Look(mesh) => match index() {
                    Some(i) if path.starts_with("m_Materials.") => {
                        let material = self.material_at(reference);
                        if let (Some(material), Some(place)) = (material, self.scene.meshes[mesh].materials.get_mut(i)) {
                            *place = material;
                        }
                    }
                    Some(i) if path.starts_with("m_BlendShapeWeights.") && i < self.scene.meshes[mesh].shape.shapes.len() => {
                        let weights = &mut self.scene.meshes[mesh].weights;
                        weights.resize(weights.len().max(i + 1), 0.0);
                        weights[i] = percent(value);
                    }
                    _ if path == "m_Enabled" => self.scene.meshes[mesh].is_hidden = value.text() == "0",
                    _ => {}
                },
                Thing::Swing(swing) => {
                    let swing = &mut self.swings[swing];
                    let thing = outer.get(&reference.id());
                    match path {
                        "rootTransform" | "m_Root" => swing.node = node_of(thing).unwrap_or(swing.node),
                        "m_Enabled" => swing.is_off = value.text() == "0",
                        _ if SKIPPED.iter().any(|list| path.starts_with(list)) => {
                            put(&mut swing.skip, path, value, node_of(thing))
                        }
                        _ if HIT.iter().any(|list| path.starts_with(list)) => put(&mut swing.hits, path, value, bumper_of(thing)),
                        _ => swing.settings.set(path, value.clone()),
                    }
                }
                Thing::Fury(_) => {}
                Thing::Tie(tie) => {
                    let named = fury::with_nodes(reference, &|id| node_of(outer.get(&id)));
                    let tie = &mut self.ties[tie];
                    match path {
                        "TargetTransform" => tie.node = fury::node(&named).unwrap_or(tie.node),
                        _ => tie.settings.set(path, if path.ends_with("Transform") { named } else { value.clone() }),
                    }
                }
                Thing::Descriptor => {
                    let value = if reference.id() == 0 { value } else { reference };
                    self.descriptor.iter_mut().for_each(|descriptor| descriptor.settings.set(path, value.clone()));
                }
                Thing::Bumper(bumper) => {
                    let bumper = &mut self.bumpers[bumper];
                    match path {
                        "rootTransform" => bumper.node = node_of(outer.get(&reference.id())).unwrap_or(bumper.node),
                        "m_Enabled" => bumper.is_off = value.text() == "0",
                        _ => bumper.settings.set(path, value.clone()),
                    }
                }
            }
        }
        for (node, written) in turned {
            let place = &mut self.scene.nodes[node].place;
            let DQuat { x, y, z, w } = place.rotation;
            // The same rotation can be written with all signs turned around. The right one gives a rotation again.
            let [one, other] = [1.0, -1.0].map(|sign| {
                let own = [x, -y, -z, w].map(|number| number * sign);
                let [x, y, z, w]: [f64; 4] = std::array::from_fn(|i| written[i].unwrap_or(own[i]));
                DQuat::from_xyzw(x, -y, -z, w)
            });
            let error = |rotation: DQuat| (rotation.length() - 1.0).abs();
            let best = if error(other) + 1e-6 < error(one) { other } else { one };
            place.rotation = if best.length() > 1e-6 { best.normalize() } else { DQuat::IDENTITY };
        }
    }
}

/// Our own number for the root of a model. Unity's are never this small.
const ROOT: i64 = 1;

fn node_of(thing: Option<&Thing>) -> Option<usize> {
    match thing {
        Some(Thing::Object(node) | Thing::Place(node)) => Some(*node),
        _ => None,
    }
}

fn bumper_of(thing: Option<&Thing>) -> Option<usize> {
    if let Some(Thing::Bumper(bumper)) = thing { Some(*bumper) } else { None }
}

/// Changes the length of a list of references, or the one at a place in it.
fn put(list: &mut Vec<Option<usize>>, path: &str, value: &Value, thing: Option<usize>) {
    let place = path.split_once("data[").and_then(|(_, rest)| rest.strip_suffix(']')?.parse::<usize>().ok());
    match (place, value.number()) {
        (Some(place), _) if place < LONGEST => {
            list.resize(list.len().max(place + 1), None);
            list[place] = thing;
        }
        (None, Some(size)) => list.resize((size as usize).min(LONGEST), None),
        _ => {}
    }
}

/// Unity's X axis points the other way.
fn place(body: &Value) -> Place {
    let read = |key: &str, usual: [f64; 4]| {
        let value = body.get(key);
        ["x", "y", "z", "w"].iter().zip(usual).map(|(axis, usual)| value.get(axis).number().unwrap_or(usual)).collect::<Vec<_>>()
    };
    let position = read("m_LocalPosition", [0.0; 4]);
    let rotation = read("m_LocalRotation", [0.0, 0.0, 0.0, 1.0]);
    let scale = read("m_LocalScale", [1.0; 4]);
    let rotation = DQuat::from_xyzw(rotation[0], -rotation[1], -rotation[2], rotation[3]);
    Place {
        position: DVec3::new(-position[0], position[1], position[2]),
        rotation: if rotation.length() > 1e-6 { rotation.normalize() } else { DQuat::IDENTITY },
        scale: DVec3::new(scale[0], scale[1], scale[2]),
    }
}

/// Unity counts blend shapes in percent.
fn percent(value: &Value) -> f32 {
    (value.number().unwrap_or_default() / 100.0) as f32
}

/// How far two paths are from each other, for choosing the nearest file.
fn shared(a: &str, b: &str) -> std::cmp::Reverse<usize> {
    std::cmp::Reverse(a.split('/').zip(b.split('/')).take_while(|(a, b)| a == b).count())
}
