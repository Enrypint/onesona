//! Plays Unity's animators as far as it takes to know what a parameter changes.

use std::collections::{BTreeMap, HashMap};
use std::rc::Rc;

use super::yaml::{Object, Value, objects};
use crate::Files;

const TREE: u32 = 206;
const CONTROLLER: u32 = 91;
const CLIP: u32 = 74;
const OBJECT: u32 = 1;
const LOOKS: [u32; 2] = [23, 137];
/// Transitions that every layer may take. Layers that still go on then are loops, such as those that blink.
const STEPS: usize = 64;
const RESTLESS: usize = 48;
/// Trees and machines can hold themselves when somebody edits the files.
const DEEPEST: usize = 16;
const MOTIONS: usize = 10_000;

pub type Parameters = BTreeMap<String, f64>;

/// The name of a property that says how large an object is.
pub const SIZE: &str = "size";

/// Something about an object below the animator that clips change, such as `blendShape.Smile` of `Body`.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct Property {
    pub path: String,
    pub name: String,
}

#[derive(Clone, Debug)]
pub enum Written {
    /// A sum, and the share of all influence that it has. The rest is as the object was before.
    Number(f64, f64),
    /// A reference to a file.
    Thing(Value),
}

pub type Changes = BTreeMap<Property, Written>;

struct Clip {
    name: String,
    numbers: Vec<(Property, f64)>,
    things: Vec<(Property, Value)>,
}

pub struct Animator {
    objects: HashMap<i64, Object>,
    layers: Vec<Layer>,
    pub parameters: Parameters,
    clips: HashMap<String, Option<Rc<Clip>>>,
    /// Motions that were looked at for one state.
    looked: usize,
}

struct Layer {
    machine: i64,
    weight: f64,
    adds: bool,
    /// Transitions from any state, wherever in the layer they are.
    any: Vec<i64>,
    /// The machine that every state and every machine is in.
    home: HashMap<i64, i64>,
}

/// Where an animator comes to rest.
#[derive(Clone, Default)]
pub struct Rest {
    states: Vec<Option<i64>>,
    parameters: Parameters,
    weights: Vec<f64>,
}

impl Animator {
    pub fn read(path: &str, files: &mut Files) -> Option<Self> {
        let objects: HashMap<i64, Object> =
            objects(&files.text(path).ok()?).into_iter().map(|object| (object.id, object)).collect();
        let controller = objects.values().find(|object| object.class == CONTROLLER)?;
        let parameter = |parameter: &Value| {
            let number = |key: &str| parameter.get(key).number().unwrap_or_default();
            let start = match parameter.get("m_Type").text() {
                "1" => number("m_DefaultFloat"),
                "3" => number("m_DefaultInt"),
                _ => number("m_DefaultBool"),
            };
            (parameter.get("m_Name").text().to_owned(), start)
        };
        let parameters = controller.body.get("m_AnimatorParameters").list().iter().map(parameter).collect();
        let layers = controller.body.get("m_AnimatorLayers").list().iter().enumerate();
        let layers = layers.map(|(i, layer)| {
            // The first layer counts in full, whatever is written there.
            let weight = if i == 0 { 1.0 } else { layer.get("m_DefaultWeight").number().unwrap_or(1.0) };
            Layer::read(&objects, layer.get("m_StateMachine").id(), weight, layer.get("m_BlendingMode").text() == "1")
        });
        Some(Self { layers: layers.collect(), parameters, clips: HashMap::new(), looked: 0, objects })
    }

    fn body(&self, id: i64) -> &Value {
        self.objects.get(&id).map_or(Value::nothing(), |object| &object.body)
    }

    /// Lets time pass until nothing changes any more.
    pub fn settle(&self, parameters: Parameters) -> Rest {
        let weights = self.layers.iter().map(|layer| layer.weight).collect();
        self.go_on(Rest { states: vec![None; self.layers.len()], parameters, weights })
    }

    /// Changes parameters of an animator that has come to rest, and lets time pass again.
    pub fn change(&self, rest: &Rest, changed: &[(&str, f64)]) -> Rest {
        let mut rest = rest.clone();
        rest.parameters.extend(changed.iter().map(|(name, value)| ((*name).to_owned(), *value)));
        self.go_on(rest)
    }

    fn go_on(&self, mut rest: Rest) -> Rest {
        for (i, layer) in self.layers.iter().enumerate() {
            if rest.states[i].is_none() {
                rest.states[i] = self.enter(layer.machine, &rest.parameters, 0);
                self.arrive(rest.states[i], &mut rest);
            }
        }
        let mut moved = vec![0; self.layers.len()];
        for step in 1..=STEPS {
            for (i, layer) in self.layers.iter().enumerate() {
                if let Some(state) = rest.states[i].and_then(|state| self.leave(layer, state, &rest.parameters)) {
                    rest.states[i] = Some(state);
                    moved[i] = step;
                    self.arrive(Some(state), &mut rest);
                }
            }
            if moved.iter().all(|last| *last < step) {
                break;
            }
        }
        for (state, _) in rest.states.iter_mut().zip(moved).filter(|(_, last)| *last >= RESTLESS) {
            *state = None;
        }
        rest
    }

    /// The state that a machine begins with.
    fn enter(&self, machine: i64, parameters: &Parameters, depth: usize) -> Option<i64> {
        let body = self.body(machine);
        let usual = Some(body.get("m_DefaultState").id()).filter(|state| self.objects.contains_key(state));
        if depth > DEEPEST {
            return usual;
        }
        let entry = body.get("m_EntryTransitions").list().iter().map(|entry| self.body(entry.id()));
        let target = entry.filter(|entry| holds(entry, parameters)).find_map(|entry| self.target(entry, parameters, depth));
        target.or(usual)
    }

    fn target(&self, transition: &Value, parameters: &Parameters, depth: usize) -> Option<i64> {
        let state = transition.get("m_DstState").id();
        if self.objects.contains_key(&state) {
            return Some(state);
        }
        let machine = transition.get("m_DstStateMachine").id();
        self.objects.contains_key(&machine).then(|| self.enter(machine, parameters, depth + 1))?
    }

    /// The state that follows on another one.
    fn leave(&self, layer: &Layer, state: i64, parameters: &Parameters) -> Option<i64> {
        let is_open = |transition: &&Value| {
            let is_timed = transition.get("m_HasExitTime").text() == "1" || !transition.get("m_Conditions").list().is_empty();
            is_timed && transition.get("m_Mute").text() != "1" && holds(transition, parameters)
        };
        let any = layer.any.iter().map(|id| self.body(*id)).filter(is_open);
        if let Some(next) = any.filter_map(|open| self.target(open, parameters, 0)).find(|next| *next != state) {
            return Some(next);
        }
        let mut own = self.body(state).get("m_Transitions").list().iter().map(|own| self.body(own.id()));
        let open = own.find(is_open)?;
        if open.get("m_IsExit").text() != "1" {
            return self.target(open, parameters, 0).filter(|next| *next != state);
        }
        // Out of a machine, the way goes on where the one around it says, or begins there anew.
        let mut inner = *layer.home.get(&state)?;
        for _ in 0..DEEPEST {
            let Some(&outer) = layer.home.get(&inner) else { break };
            let ways = self.body(outer).get("m_StateMachineTransitions").list().iter();
            let ways = ways.filter(|way| way.get("first").id() == inner).flat_map(|way| way.get("second").list());
            let ways = ways.map(|way| self.body(way.id())).filter(|way| holds(way, parameters));
            if let Some(next) = ways.filter_map(|way| self.target(way, parameters, 0)).next() {
                return Some(next);
            }
            inner = outer;
        }
        self.enter(inner, parameters, 0).filter(|next| *next != state)
    }

    /// What VRChat's behaviours on a state do: they set parameters and the weight of layers.
    fn arrive(&self, state: Option<i64>, rest: &mut Rest) {
        let Some(state) = state else { return };
        for behaviour in self.body(state).get("m_StateMachineBehaviours").list().iter().map(|entry| self.body(entry.id())) {
            for change in behaviour.get("parameters").list() {
                let number = |key: &str| change.get(key).number().unwrap_or_default();
                let name = change.get("name").text();
                let value = match change.get("type").text() {
                    "1" => rest.parameters.get(name).copied().unwrap_or_default() + number("value"),
                    "2" => number("valueMin"),
                    "3" => rest.parameters.get(change.get("source").text()).copied().unwrap_or_default(),
                    _ => number("value"),
                };
                rest.parameters.insert(name.to_owned(), value);
            }
            // The effects are the second of the controllers that such a behaviour can name.
            if behaviour.has("goalWeight") && behaviour.get("playable").text() == "1" {
                let layer = behaviour.get("layer").number().unwrap_or(-1.0);
                if let Some(weight) = rest.weights.get_mut(layer as usize).filter(|_| layer >= 0.0) {
                    *weight = behaviour.get("goalWeight").number().unwrap_or(1.0);
                }
            }
        }
    }

    /// What an animator writes in one state of rest after another one. What was written before stays, unless the states say that
    /// they write everything.
    pub fn changes(&mut self, rest: &Rest, before: Option<(&Rest, &Changes)>, files: &mut Files) -> Changes {
        let mut changes = before.map(|(_, changes)| changes.clone()).unwrap_or_default();
        let count = self.layers.len();
        for i in 0..count {
            let (Some((before, _)), Some(state)) = (before, rest.states[i]) else { continue };
            if self.body(state).get("m_WriteDefaultValues").text() != "1" {
                continue;
            }
            for (clip, _) in before.states[i].map(|old| self.clips_of(old, &before.parameters, files)).unwrap_or_default() {
                clip.properties().for_each(|name| _ = changes.remove(name));
            }
        }
        for i in 0..count {
            if rest.weights[i] <= 0.5 || self.layers[i].adds {
                continue;
            }
            let clips = rest.states[i].map(|state| self.clips_of(state, &rest.parameters, files)).unwrap_or_default();
            let mut sums: BTreeMap<&Property, (f64, f64)> = BTreeMap::new();
            let mut things: BTreeMap<&Property, (&Value, f64)> = BTreeMap::new();
            for (clip, share) in &clips {
                for (name, value) in &clip.numbers {
                    let sum = sums.entry(name).or_default();
                    *sum = (sum.0 + value * share, sum.1 + share);
                }
                for (name, thing) in &clip.things {
                    let most = things.entry(name).or_insert((thing, *share));
                    if *share > most.1 {
                        *most = (thing, *share);
                    }
                }
            }
            changes.extend(sums.into_iter().map(|(name, (sum, share))| (name.clone(), Written::Number(sum, share))));
            let things = things.into_iter().filter(|(_, (_, share))| *share > 0.5);
            changes.extend(things.map(|(name, (thing, _))| (name.clone(), Written::Thing(thing.clone()))));
        }
        changes
    }

    /// The names of the clips that play in one state of rest but not in another, the strongest first, with how much they write.
    pub fn new_clips(&mut self, rest: &Rest, before: &Rest, files: &mut Files) -> Vec<(String, usize)> {
        let mut found: Vec<(Rc<Clip>, f64)> = Vec::new();
        for i in (0..self.layers.len()).filter(|&i| rest.states[i] != before.states[i]) {
            found.extend(rest.states[i].map(|state| self.clips_of(state, &rest.parameters, files)).unwrap_or_default());
        }
        found.sort_by(|a, b| b.1.total_cmp(&a.1));
        found.into_iter().map(|(clip, _)| (clip.name.clone(), clip.properties().count())).collect()
    }

    /// The clips that play in a state, with their shares.
    fn clips_of(&mut self, state: i64, parameters: &Parameters, files: &mut Files) -> Vec<(Rc<Clip>, f64)> {
        let motion = self.body(state).get("m_Motion").clone();
        let mut found = Vec::new();
        self.looked = 0;
        self.gather(&motion, 1.0, parameters, files, 0, &mut found);
        found
    }

    fn gather(
        &mut self,
        motion: &Value,
        share: f64,
        parameters: &Parameters,
        files: &mut Files,
        depth: usize,
        found: &mut Vec<(Rc<Clip>, f64)>,
    ) {
        self.looked += 1;
        if self.looked > MOTIONS {
            return;
        }
        let id = motion.id();
        let tree = self.objects.get(&id).filter(|object| object.class == TREE && motion.guid().is_empty());
        let Some(tree) = tree.filter(|_| depth < DEEPEST) else {
            found.extend(self.clip(motion, files).map(|clip| (clip, share)));
            return;
        };
        let children: Vec<Value> = tree.body.get("m_Childs").list().to_vec();
        for (child, part) in children.iter().zip(shares(&tree.body, parameters)) {
            if part > 0.0 {
                self.gather(child.get("m_Motion"), share * part, parameters, files, depth + 1, found);
            }
        }
    }

    fn clip(&mut self, motion: &Value, files: &mut Files) -> Option<Rc<Clip>> {
        let key = format!("{}/{}", motion.guid(), motion.id());
        if let Some(known) = self.clips.get(&key) {
            return known.clone();
        }
        let clip = if motion.guid().is_empty() {
            self.objects.get(&motion.id()).filter(|object| object.class == CLIP).map(|object| Clip::read(&object.body))
        } else {
            Clip::open(motion, files)
        };
        let clip = clip.map(Rc::new);
        self.clips.insert(key, clip.clone());
        clip
    }
}

impl Layer {
    fn read(objects: &HashMap<i64, Object>, machine: i64, weight: f64, adds: bool) -> Self {
        let mut layer = Self { machine, weight, adds, any: Vec::new(), home: HashMap::new() };
        let mut pending = vec![machine];
        while let Some(machine) = pending.pop() {
            let Some(body) = objects.get(&machine).map(|object| &object.body) else { continue };
            layer.any.extend(body.get("m_AnyStateTransitions").list().iter().map(Value::id));
            for state in body.get("m_ChildStates").list() {
                layer.home.insert(state.get("m_State").id(), machine);
            }
            for inner in body.get("m_ChildStateMachines").list().iter().map(|inner| inner.get("m_StateMachine").id()) {
                if inner != layer.machine && layer.home.insert(inner, machine).is_none() {
                    pending.push(inner);
                }
            }
        }
        layer
    }
}

/// What a clip leaves behind when it is played on its own.
pub fn written(clip: &Value, files: &mut Files) -> Vec<(Property, Written)> {
    let Some(Clip { numbers, things, .. }) = Clip::open(clip, files) else { return Vec::new() };
    let numbers = numbers.into_iter().map(|(name, number)| (name, Written::Number(number, 1.0)));
    numbers.chain(things.into_iter().map(|(name, thing)| (name, Written::Thing(thing)))).collect()
}

impl Clip {
    fn open(reference: &Value, files: &mut Files) -> Option<Self> {
        let path = files.by_guid(reference.guid()).filter(|path| path.ends_with(".anim"))?;
        objects(&files.text(&path).ok()?).iter().find(|object| object.class == CLIP).map(|object| Self::read(&object.body))
    }

    /// How a clip leaves things. One that goes on forever counts as it begins.
    fn read(body: &Value) -> Self {
        let is_loop = body.get("m_AnimationClipSettings").get("m_LoopTime").text() == "1";
        let end = |keys: &[Value]| -> Option<Value> {
            if is_loop { keys.first() } else { keys.last() }.map(|key| key.get("value").clone())
        };
        let property = |curve: &Value| {
            let class = curve.get("classID").number().unwrap_or_default() as u32;
            let name = curve.get("attribute").text();
            let is_known = match class {
                OBJECT => name == "m_IsActive",
                _ => {
                    LOOKS.contains(&class)
                        && (name == "m_Enabled" || name.starts_with("blendShape.") || name.starts_with("m_Materials."))
                }
            };
            is_known.then(|| Property { path: curve.get("path").text().to_owned(), name: name.to_owned() })
        };
        let curves = [body.get("m_FloatCurves"), body.get("m_EditorCurves")].map(Value::list);
        let numbers = curves.iter().find(|curves| !curves.is_empty()).into_iter().flat_map(|curves| curves.iter());
        // The largest axis is enough to know whether something is there. People hide things by making them tiny.
        let sizes = body.get("m_ScaleCurves").list().iter().filter_map(|curve| {
            let size = end(curve.get("curve").get("m_Curve").list())?;
            let largest = ["x", "y", "z"].iter().filter_map(|axis| size.get(axis).number()).map(f64::abs).fold(0.0, f64::max);
            Some((Property { path: curve.get("path").text().to_owned(), name: SIZE.to_owned() }, largest))
        });
        let numbers =
            numbers.filter_map(|curve| Some((property(curve)?, end(curve.get("curve").get("m_Curve").list())?.number()?)));
        let things = body.get("m_PPtrCurves").list().iter();
        let things = things.filter_map(|curve| Some((property(curve)?, end(curve.get("curve").list())?)));
        Self { name: body.get("m_Name").text().to_owned(), numbers: numbers.chain(sizes).collect(), things: things.collect() }
    }

    fn properties(&self) -> impl Iterator<Item = &Property> {
        self.numbers.iter().map(|(name, _)| name).chain(self.things.iter().map(|(name, _)| name))
    }
}

fn holds(transition: &Value, parameters: &Parameters) -> bool {
    transition.get("m_Conditions").list().iter().all(|condition| {
        let value = parameters.get(condition.get("m_ConditionEvent").text()).copied().unwrap_or_default();
        let limit = condition.get("m_EventTreshold").number().unwrap_or_default();
        match condition.get("m_ConditionMode").text() {
            "1" => value != 0.0,
            "2" => value == 0.0,
            "3" => value > limit,
            "4" => value < limit,
            "6" => value == limit,
            "7" => value != limit,
            _ => false,
        }
    })
}

/// How much each motion of a blend tree counts.
fn shares(tree: &Value, parameters: &Parameters) -> Vec<f64> {
    let children = tree.get("m_Childs").list();
    let parameter = |name: &Value| parameters.get(name.text()).copied().unwrap_or_default();
    let number = |value: &Value| value.number().unwrap_or_default();
    let x = parameter(tree.get("m_BlendParameter"));
    let one = |place: Option<usize>| (0..children.len()).map(|i| if Some(i) == place { 1.0 } else { 0.0 }).collect();
    match tree.get("m_BlendType").text() {
        "0" => {
            let places: Vec<f64> = children.iter().map(|child| number(child.get("m_Threshold"))).collect();
            let below = (0..places.len()).filter(|&i| places[i] <= x).max_by(|&a, &b| places[a].total_cmp(&places[b]));
            let above = (0..places.len()).filter(|&i| places[i] > x).min_by(|&a, &b| places[a].total_cmp(&places[b]));
            let (Some(below), Some(above)) = (below, above) else { return one(below.or(above)) };
            let share = (x - places[below]) / (places[above] - places[below]);
            (0..places.len())
                .map(|i| {
                    if i == below {
                        1.0 - share
                    } else if i == above {
                        share
                    } else {
                        0.0
                    }
                })
                .collect()
        }
        "4" => children.iter().map(|child| parameter(child.get("m_DirectBlendParameter")).max(0.0)).collect(),
        // The nearest one is enough for what lies on a plane, such as directions of walking.
        _ => {
            let y = parameter(tree.get("m_BlendParameterY"));
            let away = |child: &Value| {
                let place = child.get("m_Position");
                (number(place.get("x")) - x).hypot(number(place.get("y")) - y)
            };
            one((0..children.len()).min_by(|&a, &b| away(&children[a]).total_cmp(&away(&children[b]))))
        }
    }
}
