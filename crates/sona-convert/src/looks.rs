//! Finds out what the buttons of VRChat's menu and the gestures of the hands change about an avatar, by playing its animator.

use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};
use std::iter;
use std::rc::Rc;

use glam::DVec3;
use sona::manifest::{Look, Manifest, Toggle};

use crate::Files;
use crate::scene::{Material, Mesh, Node, Scene};
use crate::unity::animator::{self, Animator, Changes, Parameters, Property, Rest, SIZE, Written};
use crate::unity::fury::{self, Fury};
use crate::unity::material;
use crate::unity::yaml::{Value, objects};

/// The buttons that are worth a try. No menu has more.
const BUTTONS: usize = 500;
/// VRChat's numbers for the animators of an avatar that can show and hide things: for gestures, and for effects.
const LAYERS: [&str; 2] = ["3", "5"];
/// Things that are smaller than this, compared to their own size, are hidden.
const TINY: f64 = 0.01;
const GESTURES: [&str; 2] = ["GestureLeft", "GestureRight"];
/// What VRChat says about somebody who stands still at a keyboard. Everything else is zero.
const USUAL: [(&str, f64); 8] = [
    ("IsLocal", 1.0),
    ("Grounded", 1.0),
    ("Upright", 1.0),
    ("TrackingType", 3.0),
    ("AvatarVersion", 3.0),
    ("ScaleFactor", 1.0),
    ("ScaleFactorInverse", 1.0),
    ("EyeHeightAsPercent", 1.0),
];
/// Words in the names of clips that say what they are and not what they show.
const EMPTY: [&str; 11] = ["f", "face", "facial", "faceemote", "emo", "emote", "emotion", "exp", "expression", "anim", "gesture"];
/// The group of faces that come from gestures.
const FACES: &str = "Emotions";

/// An avatar as VRChat's component describes it, on its node.
pub struct Descriptor {
    pub node: usize,
    pub settings: Value,
    /// All nodes by their paths from it.
    pub nodes: HashMap<String, usize>,
}

/// Something that can be switched, and what is different then.
pub struct Switch {
    name: String,
    on: bool,
    group: String,
    change: Change,
}

#[derive(Clone, Default, PartialEq)]
struct Change {
    /// Meshes.
    show: Vec<usize>,
    hide: Vec<usize>,
    /// How far a blend shape of a mesh is moved, and how far it was before.
    shapes: Vec<(usize, usize, [f32; 2])>,
    /// A material and the one that takes its place.
    materials: Vec<(usize, usize)>,
}

/// Something that was tried, and what the animators made of it.
struct Try {
    switch: Switch,
    /// Of switches with the same rival only one can be on.
    rival: String,
    played: Played,
}

/// A button of the menu.
#[derive(Default)]
struct Button {
    name: String,
    /// The menu that it is in.
    menu: String,
    parameter: String,
    value: f64,
    /// What VRCFury does when it is pressed, seen from which path, and which others it switches off.
    actions: Vec<Value>,
    home: String,
    tag: String,
}

/// How an avatar looks: which meshes are visible, how far their shapes are moved, and what they wear.
#[derive(Clone, PartialEq)]
struct View {
    visible: Vec<bool>,
    weights: Vec<Vec<f32>>,
    materials: Vec<Vec<usize>>,
}

struct Wardrobe<'a> {
    files: &'a mut Files,
    scene: &'a mut Scene,
    known: HashMap<String, Option<usize>>,
    /// Nodes by their path from the avatar.
    nodes: &'a HashMap<String, usize>,
    /// The paths from which the animators see things.
    homes: &'a [String],
    /// Every mesh with the nodes that hold it.
    holders: Vec<Vec<usize>>,
    /// Nodes that are tiny from the beginning and that something makes larger.
    grown: BTreeMap<usize, f64>,
}

/// All animators of an avatar, and what they have come to. What happens without an animator stands at the end.
struct Players(Vec<Animator>);
type Played = Vec<(Rest, Changes)>;

impl Players {
    fn start(&mut self, parameters: &Parameters, files: &mut Files) -> Played {
        let play = self.0.iter_mut().map(|animator| {
            let rest = animator.settle(parameters.clone());
            let changes = animator.changes(&rest, None, files);
            (rest, changes)
        });
        play.collect()
    }

    fn change(&mut self, before: &Played, changed: &[(&str, f64)], files: &mut Files) -> Played {
        let play = self.0.iter_mut().zip(before).map(|(animator, (old, written))| {
            let rest = animator.change(old, changed);
            let changes = animator.changes(&rest, Some((old, written)), files);
            (rest, changes)
        });
        play.collect()
    }

    /// The name of the clip that writes the most among those that are new. Others move an ear or a hand.
    fn face(&mut self, last: usize, played: &Played, before: &Played, files: &mut Files) -> Option<String> {
        let clips = self.0[last].new_clips(&played[last].0, &before[last].0, files);
        clips.into_iter().rev().max_by_key(|(_, count)| *count).map(|(name, _)| title(&name)).filter(|name| !name.is_empty())
    }
}

/// Reads all switches, and leaves the scene as it is when none of them is on.
pub fn read(scene: &mut Scene, descriptor: &Descriptor, furies: &[Fury], files: &mut Files) -> Vec<Switch> {
    let layers = descriptor.settings.get("baseAnimationLayers").list();
    let of_kind = |kind: &&str| layers.iter().find(|layer| layer.get("type").text() == *kind);
    let controllers = LAYERS.iter().filter_map(of_kind).map(|layer| layer.get("animatorController").guid());
    let controllers: Vec<String> = controllers.filter_map(|guid| files.by_guid(guid)).collect();
    let mut players = Players(controllers.iter().filter_map(|path| Animator::read(path, files)).collect());
    let mut homes = vec![String::new(); players.0.len()];
    let faces = players.0.len().checked_sub(1);
    let mut buttons = Vec::new();
    let mut seen = HashSet::new();
    menu(files, descriptor.settings.get("expressionsMenu").guid(), "", &mut seen, &mut buttons);
    let mut chosen = starts(files, descriptor.settings.get("expressionParameters").guid());

    let paths: HashMap<usize, &String> = descriptor.nodes.iter().map(|(path, node)| (*node, path)).collect();
    for (i, fury) in furies.iter().enumerate() {
        let home = paths.get(&fury.node).map(|path| path.to_string()).unwrap_or_default();
        let list = |name: &str| fury.settings.get(name).list();
        match &*fury.kind {
            "FullController" => {
                for guid in list("controllers").iter().map(|entry| fury::file(entry.get("controller")).guid()) {
                    if let Some(animator) = files.by_guid(guid).and_then(|path| Animator::read(&path, files)) {
                        players.0.push(animator);
                        homes.push(home.clone());
                    }
                }
                for entry in list("prms") {
                    chosen.extend(starts(files, fury::file(entry.get("parameters")).guid()));
                }
                for entry in list("menus") {
                    let name = last(entry.get("prefix").text()).0;
                    menu(files, fury::file(entry.get("menu")).guid(), name, &mut seen, &mut buttons);
                }
            }
            "Toggle" if !fury.settings.get("name").text().is_empty() && buttons.len() < BUTTONS => {
                let (name, menu) = last(fury.settings.get("name").text());
                let own = fury.settings.get("globalParam").text();
                let parameter = if fury.is("useGlobalParam") { own.to_owned() } else { format!("VRCFury {i}") };
                let tag = fury.settings.get("exclusiveTag").text().split(',').next().unwrap_or_default().trim();
                let start =
                    if fury.is("slider") { fury.settings.get("defaultSliderValue") } else { fury.settings.get("defaultOn") };
                chosen.insert(parameter.clone(), start.number().unwrap_or_default());
                buttons.push(Button {
                    name: plain(name),
                    menu: plain(menu),
                    parameter,
                    value: 1.0,
                    actions: fury.settings.get("state").get("actions").list().to_vec(),
                    home,
                    tag: if fury.is("enableExclusiveTag") { tag.to_owned() } else { String::new() },
                });
            }
            _ => {}
        }
    }
    if players.0.is_empty() && buttons.is_empty() {
        return Vec::new();
    }
    let mut usual: Parameters = players.0.iter().flat_map(|animator| animator.parameters.clone()).collect();
    usual.extend(USUAL.map(|(name, value)| (name.to_owned(), value)));
    usual.extend(chosen);
    let start = |button: &Button| usual.get(&button.parameter).copied().unwrap_or_default();
    // Everything that is on from the beginning is taken off, so that it can become a switch as well.
    let mut plain = usual.clone();
    for button in buttons.iter().filter(|button| start(button) == button.value) {
        plain.insert(button.parameter.clone(), 0.0);
    }

    let mut dressed = Changes::new();
    for fury in furies.iter().filter(|fury| fury.kind == "ApplyDuringUpload") {
        let home = paths.get(&fury.node).map_or("", |path| path.as_str());
        for action in fury.settings.get("action").get("actions").list() {
            dressed.extend(act(action, home, scene, &descriptor.nodes, files));
        }
    }
    // What a button of VRCFury shows is not there before, whatever the scene says, and the other way around.
    for action in buttons.iter().flat_map(|button| &button.actions).filter(|action| is_sure(action)) {
        for (property, written) in act(action, "", scene, &descriptor.nodes, files) {
            if let Written::Number(shown, share) = written {
                dressed.insert(property, Written::Number(1.0 - shown, share));
            }
        }
    }
    let mut base = players.start(&plain, files);
    base.push((Rest::default(), dressed));
    homes.push(String::new());
    let mut tries: Vec<Try> = Vec::new();
    let mut try_on = |changed: &[(&str, f64)], name: Option<&Button>, files: &mut Files| {
        let mut played = players.change(&base, changed, files);
        let mut done = base[base.len() - 1].1.clone();
        for (action, home) in name.iter().flat_map(|button| button.actions.iter().zip(iter::repeat(&button.home))) {
            done.extend(act(action, home, scene, &descriptor.nodes, files));
        }
        played.push((Rest::default(), done));
        let switch = match name {
            Some(button) => Switch {
                name: button.name.clone(),
                on: start(button) == button.value,
                group: button.menu.clone(),
                change: Change::default(),
            },
            None => Switch {
                name: faces.and_then(|faces| players.face(faces, &played, &base, files)).unwrap_or_else(|| FACES.into()),
                on: false,
                group: FACES.into(),
                change: Change::default(),
            },
        };
        let rival = name.map_or(FACES, |button| if button.tag.is_empty() { &button.parameter } else { &button.tag });
        tries.push(Try { switch, rival: rival.to_owned(), played });
    };
    for button in buttons.iter().filter(|button| !is_tracking(&button.parameter)) {
        try_on(&[(&button.parameter, button.value)], Some(button), files);
    }
    let hands = GESTURES.map(|hand| (hand, format!("{hand}Weight")));
    for gesture in 1..8 {
        for which in [&hands[..1], &hands[1..], &hands[..]] {
            let pressed = which.iter().flat_map(|(hand, weight)| [(*hand, gesture as f64), (weight.as_str(), 1.0)]);
            try_on(&pressed.collect::<Vec<_>>(), None, files);
        }
    }

    let nodes = &descriptor.nodes;
    cut_out(scene, (nodes, &homes), tries.iter().map(|tried| &tried.played).chain([&base]));
    let holders = scene.meshes.iter().map(holders).collect();
    let mut wardrobe = Wardrobe { nodes, homes: &homes, holders, files, scene, known: HashMap::new(), grown: BTreeMap::new() };
    let before = wardrobe.view(&base);
    let mut switches: Vec<Switch> = Vec::new();
    let mut rivals: Vec<String> = Vec::new();
    for Try { mut switch, rival, played } in tries {
        switch.change = wardrobe.view(&played).since(&before);
        let is_seen = if rival == FACES { !switch.change.shapes.is_empty() } else { switch.change != Change::default() };
        if is_seen && switches.iter().all(|known| known.change != switch.change) {
            switches.push(switch);
            rivals.push(rival);
        }
    }
    group(&mut switches, &rivals);
    for (&node, &size) in &wardrobe.grown {
        wardrobe.scene.nodes[node].place.scale = DVec3::splat(size);
    }
    before.put_on(wardrobe.scene);
    switches
}

/// Makes meshes of their own out of what hangs on a bone that shrinks to nothing and grows again.
fn cut_out<'a>(
    scene: &mut Scene,
    (nodes, homes): (&HashMap<String, usize>, &[String]),
    played: impl Iterator<Item = &'a Played>,
) {
    let mut sizes: BTreeMap<usize, (bool, bool)> = BTreeMap::new();
    let written = played
        .flat_map(|played| played.iter().zip(homes))
        .flat_map(|((_, changes), home)| changes.iter().zip(iter::repeat(home)));
    for ((Property { path, name }, written), home) in written {
        if let (SIZE, Some(node), Written::Number(size, _)) = (name.as_str(), find(nodes, home, path), written) {
            let (is_tiny, is_large) = sizes.entry(node).or_default();
            *(if *size < TINY { is_tiny } else { is_large }) = true;
        }
    }
    for node in sizes.into_iter().filter(|(_, both)| *both == (true, true)).map(|(node, _)| node) {
        for i in 0..scene.meshes.len() {
            let mesh = &scene.meshes[i];
            let hangs = |held: usize| {
                let mut above = std::iter::successors(Some(held), |&held| scene.nodes[held].parent).take(scene.nodes.len());
                above.any(|held| held == node)
            };
            let hanging: Vec<bool> = mesh.joints.iter().map(|(joint, _)| hangs(*joint)).collect();
            let is_out = |point: u32| {
                let skin = mesh.shape.skin.get(point as usize).into_iter().flatten();
                let mut held = skin.filter(|(_, weight)| *weight > 0.0).peekable();
                held.peek().is_some() && held.all(|(joint, _)| hanging.get(*joint as usize) == Some(&true))
            };
            let Some([rest, out]) = mesh.shape.split(is_out) else { continue };
            let piece = Mesh { name: scene.nodes[node].name.clone(), shape: Rc::new(out), ..mesh.clone() };
            scene.meshes[i].shape = Rc::new(rest);
            scene.meshes.push(piece);
        }
    }
}

/// The buttons of a menu and of those inside of it.
fn menu(files: &mut Files, guid: &str, name: &str, seen: &mut HashSet<String>, buttons: &mut Vec<Button>) {
    // Menus can hold each other in a circle.
    if !seen.insert(guid.to_owned()) {
        return;
    }
    let text = files.by_guid(guid).and_then(|path| files.text(&path).ok()).unwrap_or_default();
    for object in objects(&text) {
        for control in object.body.get("controls").list() {
            let title = plain(control.get("name").text());
            let mut add = |parameter: &Value, value: f64| {
                let parameter = parameter.get("name").text();
                if !parameter.is_empty() && buttons.len() < BUTTONS {
                    let (name, menu) = (title.clone(), name.to_owned());
                    buttons.push(Button { name, menu, parameter: parameter.to_owned(), value, ..Button::default() });
                }
            };
            match control.get("type").text() {
                // A button that is held, and one that stays.
                "101" | "102" => add(control.get("parameter"), control.get("value").number().unwrap_or(1.0)),
                // A dial, turned all the way.
                "203" => control.get("subParameters").list().iter().take(1).for_each(|parameter| add(parameter, 1.0)),
                "103" => menu(files, control.get("subMenu").guid(), &title, seen, buttons),
                _ => {}
            }
        }
    }
}

/// The parameters that an avatar begins with.
fn starts(files: &mut Files, guid: &str) -> Parameters {
    let text = files.by_guid(guid).and_then(|path| files.text(&path).ok()).unwrap_or_default();
    let objects = objects(&text);
    let entries = objects.iter().flat_map(|object| object.body.get("parameters").list());
    entries.map(|entry| (entry.get("name").text().to_owned(), entry.get("defaultValue").number().unwrap_or_default())).collect()
}

/// The last name of a path such as `Clothes/Hats/Beret`, and the one before it.
fn last(path: &str) -> (&str, &str) {
    let (above, name) = path.trim_matches('/').rsplit_once('/').unwrap_or(("", path));
    (name, above.rsplit('/').next().unwrap_or_default())
}

/// Whether an action shows or hides something for good. The first version only knew how to turn things around.
fn is_sure(action: &Value) -> bool {
    action.get("class").text() == "ObjectToggleAction" && action.get("version").text() != "0" && action.get("mode").text() != "2"
}

/// What an action of VRCFury changes.
fn act(action: &Value, home: &str, scene: &Scene, nodes: &HashMap<String, usize>, files: &mut Files) -> Vec<(Property, Written)> {
    let property = |node: usize, name: String| Property { path: format!("#{node}"), name };
    let number = |key: &str| action.get(key).number().unwrap_or_default();
    let things = ["renderer", "obj"].iter().find_map(|key| fury::node(action.get(key)));
    match (action.get("class").text(), things) {
        ("ObjectToggleAction", Some(node)) => {
            let is_on = if is_sure(action) { action.get("mode").text() != "1" } else { scene.nodes[node].is_hidden };
            vec![(property(node, "m_IsActive".into()), Written::Number(if is_on { 1.0 } else { 0.0 }, 1.0))]
        }
        ("BlendShapeAction", only) => {
            let shape = action.get("blendShape").text();
            let only = only.filter(|_| action.get("allRenderers").text() != "1");
            let is_meant = |mesh: &&Mesh| only.is_none_or(|node| mesh.node == node);
            let meshes = scene.meshes.iter().filter(is_meant);
            let meshes = meshes.filter(|mesh| mesh.shape.shapes.iter().any(|known| known.name == shape));
            let written = |mesh: &Mesh| {
                (property(mesh.node, format!("blendShape.{shape}")), Written::Number(number("blendShapeValue"), 1.0))
            };
            meshes.map(written).collect()
        }
        ("MaterialAction", Some(node)) => {
            let name = format!("m_Materials.Array.data[{}]", number("materialIndex"));
            vec![(property(node, name), Written::Thing(fury::file(action.get("mat")).clone()))]
        }
        ("AnimationClipAction", _) => {
            let written = animator::written(fury::file(action.get("clip")), files).into_iter();
            written
                .filter_map(|(Property { path, name }, value)| Some((property(find(nodes, home, &path)?, name), value)))
                .collect()
        }
        _ => Vec::new(),
    }
}

/// A text without the marks that colour it in VRChat's menu.
fn plain(text: &str) -> String {
    let mut plain = text.to_owned();
    while let Some(mark) = plain.find('<').and_then(|start| Some(start..start + plain[start..].find('>')? + 1)) {
        plain.replace_range(mark, "");
    }
    plain.split_whitespace().collect::<Vec<_>>().join(" ")
}

/// The name of a clip such as `F_big_smile` as people would write it.
fn title(clip: &str) -> String {
    let mut words: Vec<&str> = clip.split(['_', ' ', '-']).filter(|word| !word.is_empty()).collect();
    // A number alone says less than the word before it.
    let is_number = |word: &str| word.chars().all(|letter| letter.is_ascii_digit());
    while words.len() > 1 && EMPTY.contains(&&*words[0].to_lowercase()) && !(words.len() == 2 && is_number(words[1])) {
        words.remove(0);
    }
    let words = words.join(" ");
    let mut letters = words.chars();
    letters.next().map(|first| first.to_uppercase().chain(letters).collect()).unwrap_or_default()
}

/// The nodes that hold a mesh: the joints of its skin, or its own.
fn holders(mesh: &Mesh) -> Vec<usize> {
    let points: BTreeSet<u32> = mesh.shape.corners.iter().map(|corner| corner.point).collect();
    let skin = points.into_iter().filter_map(|point| mesh.shape.skin.get(point as usize));
    let held = skin.flatten().filter(|(_, weight)| *weight > 0.0);
    let joints: BTreeSet<usize> = held.filter_map(|(joint, _)| Some(mesh.joints.get(*joint as usize)?.0)).collect();
    if joints.is_empty() { vec![mesh.node] } else { joints.into_iter().collect() }
}

/// Whether a parameter belongs to the tracking of a face, which moves shapes in ways that make no sense without it.
fn is_tracking(parameter: &str) -> bool {
    let is_short = parameter.match_indices("FT").any(|(at, _)| !parameter[..at].ends_with(char::is_uppercase));
    is_short || parameter.to_lowercase().contains("tracking")
}

/// A node by its path from `home` or from what is above it, up to the avatar. `#7` is the node with this number.
fn find(nodes: &HashMap<String, usize>, home: &str, path: &str) -> Option<usize> {
    if let Some(number) = path.strip_prefix('#').and_then(|number| number.parse().ok()) {
        return Some(number);
    }
    let mut home = Some(home).filter(|home| !home.is_empty());
    while let Some(above) = home {
        let near = if path.is_empty() { nodes.get(above) } else { nodes.get(&format!("{above}/{path}")) };
        if near.is_some() {
            return near.copied();
        }
        home = above.rsplit_once('/').map(|(above, _)| above);
    }
    nodes.get(path).copied()
}

impl Wardrobe<'_> {
    /// How the avatar looks with what its animators have written.
    fn view(&mut self, played: &Played) -> View {
        let own = |node: &Node| node.place.scale.abs().max_element();
        let mut sizes: Vec<f64> = self.scene.nodes.iter().map(own).collect();
        let mut nodes: Vec<bool> = self.scene.nodes.iter().map(|node| node.is_hidden).collect();
        let mut view = View {
            visible: self.scene.meshes.iter().map(|mesh| !mesh.is_hidden).collect(),
            weights: self.scene.meshes.iter().map(|mesh| filled(&mesh.weights, mesh.shape.shapes.len())).collect(),
            materials: self.scene.meshes.iter().map(|mesh| mesh.materials.clone()).collect(),
        };
        let all = played.iter().zip(self.homes).flat_map(|((_, changes), home)| changes.iter().zip(iter::repeat(home)));
        for ((Property { path, name }, written), home) in all {
            let Some(node) = find(self.nodes, home, path) else { continue };
            let meshes: Vec<usize> = (0..self.scene.meshes.len()).filter(|&i| self.scene.meshes[i].node == node).collect();
            match written {
                Written::Number(sum, share) => {
                    // Where the clips do not say everything, the rest is as it was.
                    let mixed = |usual: f64| (sum + (1.0 - share).max(0.0) * usual) as f32;
                    let number = |is_on: bool| if is_on { 1.0 } else { 0.0 };
                    match name.as_str() {
                        "m_IsActive" => nodes[node] = mixed(number(!nodes[node])) < 0.5,
                        SIZE => {
                            let size = mixed(sizes[node]) as f64;
                            if sizes[node] < TINY && size >= TINY {
                                self.grown.insert(node, size);
                            }
                            sizes[node] = size;
                        }
                        "m_Enabled" => {
                            meshes.iter().for_each(|&mesh| view.visible[mesh] = mixed(number(view.visible[mesh])) >= 0.5);
                        }
                        _ => {
                            let shape = name.trim_start_matches("blendShape.");
                            for &mesh in &meshes {
                                let shapes = &self.scene.meshes[mesh].shape.shapes;
                                if let Some(shape) = shapes.iter().position(|known| known.name == shape) {
                                    let weight = &mut view.weights[mesh][shape];
                                    *weight = mixed(*weight as f64 * 100.0) / 100.0;
                                }
                            }
                        }
                    }
                }
                Written::Thing(thing) => {
                    let place = name.split_once(".data[").and_then(|(_, rest)| rest.strip_suffix(']')?.parse::<usize>().ok());
                    let (Some(place), Some(material)) = (place, self.material(thing)) else { continue };
                    for &mesh in &meshes {
                        view.materials[mesh].get_mut(place).into_iter().for_each(|worn| *worn = material);
                    }
                }
            }
        }
        for ((visible, mesh), holders) in view.visible.iter_mut().zip(&self.scene.meshes).zip(&self.holders) {
            let mut all = holders.iter().map(|&holder| self.scene.above(holder).chain(self.scene.owners(holder)));
            let is_tiny = all.all(|mut above| above.any(|node| sizes[node] < TINY));
            *visible &= !is_tiny && !self.scene.owners(mesh.node).any(|node| nodes[node]);
        }
        view
    }

    fn material(&mut self, thing: &Value) -> Option<usize> {
        let path = self.files.by_guid(thing.guid())?;
        if let Some(known) = self.known.get(&path) {
            return *known;
        }
        let read = material::read(&path, self.files).map(|read| {
            // Most are worn already.
            let is_same =
                |known: &Material| known.name == read.name && known.texture == read.texture && known.color == read.color;
            self.scene.materials.iter().position(is_same).unwrap_or_else(|| {
                self.scene.materials.push(read);
                self.scene.materials.len() - 1
            })
        });
        self.known.insert(path, read);
        read
    }
}

fn filled(weights: &[f32], count: usize) -> Vec<f32> {
    (0..count).map(|i| weights.get(i).copied().unwrap_or_default()).collect()
}

impl Switch {
    /// Whether it only moves shapes and is off at first, as faces are.
    fn is_face(&self) -> bool {
        let Change { show, hide, materials, shapes } = &self.change;
        !self.on && !shapes.is_empty() && show.is_empty() && hide.is_empty() && materials.is_empty()
    }
}

impl View {
    fn since(&self, before: &View) -> Change {
        let mut change = Change::default();
        for (mesh, (now, _)) in self.visible.iter().zip(&before.visible).enumerate().filter(|(_, (now, old))| now != old) {
            if *now { &mut change.show } else { &mut change.hide }.push(mesh);
        }
        for (mesh, (now, old)) in self.weights.iter().zip(&before.weights).enumerate() {
            let moved = now.iter().zip(old).enumerate().filter(|(_, (now, old))| (*now - *old).abs() > 0.005);
            change.shapes.extend(moved.map(|(shape, (now, old))| (mesh, shape, [*now, *old])));
        }
        let mut swaps = BTreeSet::new();
        for (now, old) in self.materials.iter().zip(&before.materials) {
            swaps.extend(old.iter().copied().zip(now.iter().copied()).filter(|(old, now)| old != now));
        }
        // One material can have only one other in its place.
        let swaps: BTreeMap<usize, usize> = swaps.into_iter().collect();
        change.materials = swaps.into_iter().collect();
        change
    }

    fn put_on(self, scene: &mut Scene) {
        scene.nodes.iter_mut().for_each(|node| node.is_hidden = false);
        let looks = self.visible.into_iter().zip(self.weights).zip(self.materials);
        for (mesh, ((visible, weights), materials)) in scene.meshes.iter_mut().zip(looks) {
            (mesh.is_hidden, mesh.weights, mesh.materials) = (!visible, weights, materials);
        }
    }
}

/// Puts switches together of which only one makes sense at a time: other values of the same parameter, and faces that move the
/// same shapes.
fn group(switches: &mut [Switch], rivals: &[String]) {
    let mut group_of: Vec<usize> = (0..switches.len()).collect();
    for i in 0..switches.len() {
        for k in 0..i {
            let touches = |shape: &(usize, usize, [f32; 2])| {
                switches[k].change.shapes.iter().any(|other| (other.0, other.1) == (shape.0, shape.1))
            };
            let is_rival = switches[i].is_face() && switches[k].is_face() && switches[i].change.shapes.iter().any(touches);
            if rivals[i] == rivals[k] || is_rival {
                let (from, to) = (group_of[i], group_of[k]);
                group_of.iter_mut().filter(|group| **group == from).for_each(|group| *group = to);
            }
        }
    }
    let sizes = group_of.iter().fold(HashMap::new(), |mut sizes: HashMap<usize, usize>, group| {
        *sizes.entry(*group).or_default() += 1;
        sizes
    });
    // The first member names the group after its menu, or after its parameter if the menu has no name.
    let names: HashMap<usize, String> = (0..switches.len())
        .rev()
        .map(|i| (group_of[i], if switches[i].group.is_empty() { rivals[i].clone() } else { switches[i].group.clone() }))
        .collect();
    for (switch, group) in switches.iter_mut().zip(&group_of) {
        switch.group = if sizes[group] > 1 { names[group].clone() } else { String::new() };
    }
}

/// Materials that something wears only after a switch, with those in whose place they come.
pub fn swaps(switches: &[Switch]) -> Vec<(usize, usize)> {
    switches.iter().flat_map(|switch| switch.change.materials.iter().copied()).collect()
}

/// Shapes that a switch takes back from where they were at the beginning.
pub fn taken_back(switches: &[Switch]) -> HashSet<(usize, usize)> {
    let shapes = switches.iter().flat_map(|switch| &switch.change.shapes);
    shapes.filter(|(.., [now, old])| now < old).map(|(mesh, shape, _)| (*mesh, *shape)).collect()
}

/// Writes toggles, and answers with those that are faces. `parts` are the names that the meshes of the scene have in the model.
pub fn write(switches: Vec<Switch>, scene: &Scene, parts: &[String], manifest: &mut Manifest) -> Vec<(String, Look)> {
    let mut faces = Vec::new();
    for switch in switches {
        let is_face = switch.is_face();
        let Switch { name, on, group, change } = switch;
        let names = |meshes: Vec<usize>| meshes.into_iter().map(|mesh| parts[mesh].clone()).collect();
        let shape = |(mesh, shape, [now, old]): (usize, usize, [f32; 2])| {
            let name = &scene.meshes[mesh].shape.shapes[shape].name;
            // What was there from the beginning is a part of the body, and shapes only do the rest.
            let (name, weight) =
                if now < old { (minus(name), (old - now) / old) } else { (name.clone(), (now - old) / (1.0 - old)) };
            weight.is_finite().then_some((name, (weight * 1000.0).round() / 1000.0))
        };
        let look = Look {
            show: names(change.show),
            hide: names(change.hide),
            materials: change
                .materials
                .into_iter()
                .map(|(from, to)| (scene.materials[from].name.clone(), scene.materials[to].name.clone()))
                .filter(|(from, to)| from != to)
                .collect(),
            shapes: change.shapes.into_iter().filter_map(shape).collect(),
            group,
        };
        if is_face {
            faces.push((name.clone(), look.clone()));
        }
        let mut free = (1..).map(|i| if i == 1 { name.clone() } else { format!("{name} {i}") });
        let free = free.find(|name| !manifest.toggles.contains_key(name)).expect("numbers do not end");
        manifest.toggles.insert(free, Toggle { on, look });
    }
    faces
}

/// The name of a shape that undoes another one.
pub fn minus(shape: &str) -> String {
    format!("−{shape}")
}

#[cfg(test)]
mod tests {
    use super::{is_tracking, plain, title};

    #[test]
    fn names_are_for_people() {
        assert_eq!(plain("<color=#ff0000>Red\n coat</color>"), "Red coat");
        assert_eq!(plain("a < b"), "a < b");
        assert_eq!(
            ["NativeFT_FaceOn", "EyeTrackingActive", "FT On", "LEFT_Glove", "Soft"].map(is_tracking),
            [true, true, true, false, false]
        );
        assert_eq!(
            ["F_bigsmile", "Face", "face_cry_hau", "FaceEmote_Emote 44", ""].map(title),
            ["Bigsmile", "Face", "Cry hau", "Emote 44", ""]
        );
    }
}
