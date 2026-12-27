//! Constraints, which hold a thing at another one: VRChat's own and Unity's.

use glam::{DAffine3, DQuat, DVec3, EulerRot};

use super::fury;
use super::yaml::Value;
use crate::scene::{Humans, Place, Scene};

/// Unity's number for a constraint that moves and turns its target.
pub const CLASS: u32 = 1773428102;

/// A constraint that moves and turns `node`. The nodes in its settings are named as those of VRCFury.
pub struct Tie {
    pub node: usize,
    pub settings: Value,
}

/// Whether a component is VRChat's kind of such a constraint. The other kinds have less to say.
pub fn is_tie(body: &Value) -> bool {
    ["Sources", "AffectsPositionX", "AffectsRotationX"].iter().all(|key| body.has(key))
}

impl Tie {
    /// What holds the target, and where the target is, seen from there. None unless it is held as a whole and mostly by one
    /// thing: a bone that turns halfway with another has to stay on its own body.
    fn holder(&self) -> Option<(usize, Place)> {
        let settings = &self.settings;
        let is = |key: &str| settings.get(key).text() == "1";
        let is_off = |key: &str| settings.get(key).text() == "0";
        let axes = ["X", "Y", "Z"].iter().flat_map(|axis| {
            ["AffectsPosition", "AffectsRotation", "m_AffectTranslation", "m_AffectRotation"].map(|key| format!("{key}{axis}"))
        });
        let is_free = ["m_Enabled", "IsActive", "m_Active"].into_iter().any(is_off) || axes.into_iter().any(|key| is_off(&key));
        let weight = ["GlobalWeight", "m_Weight"].iter().find_map(|key| settings.get(key).number()).unwrap_or(1.0);
        if is_free || weight <= 0.5 || is("FreezeToWorld") || is("SolveInLocalSpace") {
            return None;
        }
        let sources = self.sources();
        let all: f64 = sources.iter().map(|source| source.weight).sum();
        let source = sources.into_iter().find(|source| source.weight > all / 2.0)?;
        Some((source.node?, source.place))
    }

    fn sources(&self) -> Vec<Source> {
        let settings = &self.settings;
        let (own, unitys) = (settings.get("Sources"), settings.get("m_Sources").list().iter().enumerate());
        let count = own.get("totalLength").number().map_or(usize::MAX, |count| count as usize);
        let listed = own.entries().iter().map(|(_, source)| source).filter(|source| source.has("SourceTransform"));
        let own = listed.chain(own.get("overflowList").list()).take(count).map(|source| {
            let [moved, turned] = ["ParentPositionOffset", "ParentRotationOffset"].map(|key| source.get(key));
            Source::new(source.get("SourceTransform"), source.get("Weight"), moved, turned)
        });
        let unitys = unitys.map(|(i, source)| {
            let offset = |key: &str| settings.get(key).list().get(i).unwrap_or(Value::nothing());
            let [moved, turned] = ["m_TranslationOffsets", "m_RotationOffsets"].map(offset);
            Source::new(source.get("sourceTransform"), source.get("weight"), moved, turned)
        });
        own.chain(unitys).flatten().collect()
    }

    /// Hangs the target on what holds it, if anything does.
    pub fn hang(&self, scene: &mut Scene, humans: &Humans) -> bool {
        let Some((holder, place)) = self.holder() else { return false };
        let hangs_on = |node: usize, above: usize| scene.above(node).any(|node| node == above);
        // Bones of the body move as the game says, and nothing can hang on itself.
        if hangs_on(holder, self.node) || humans.values().any(|&bone| hangs_on(bone, self.node)) {
            return false;
        }
        let worlds = scene.worlds(false);
        let (_, rotation, position) = worlds[holder].to_scale_rotation_translation();
        let (scale, ..) = worlds[self.node].to_scale_rotation_translation();
        // The size of what holds it does not matter.
        let world = DAffine3::from_rotation_translation(rotation, position) * Place { scale, ..place }.matrix();
        let (scale, rotation, position) = (worlds[holder].inverse() * world).to_scale_rotation_translation();
        let place = Place { position, rotation, scale };
        let is_sane = place.matrix().is_finite();
        if is_sane {
            scene.hang(self.node, holder, place);
        }
        is_sane
    }
}

struct Source {
    /// None for something outside of the avatar.
    node: Option<usize>,
    weight: f64,
    place: Place,
}

impl Source {
    /// None for an empty place in the list, which Unity does not count.
    fn new(thing: &Value, weight: &Value, moved: &Value, turned: &Value) -> Option<Self> {
        let node = fury::node(thing);
        if node.is_none() && thing.guid().is_empty() {
            return None;
        }
        let read = |value: &Value| ["x", "y", "z"].map(|axis| value.get(axis).number().unwrap_or_default());
        let ([x, y, z], [pitch, yaw, roll]) = (read(moved), read(turned).map(f64::to_radians));
        // Unity's X axis points the other way.
        let rotation = DQuat::from_euler(EulerRot::YXZ, -yaw, pitch, -roll);
        let place = Place { position: DVec3::new(-x, y, z), rotation, ..Place::default() };
        Some(Self { node, weight: weight.number().unwrap_or_default().max(0.0), place })
    }
}
