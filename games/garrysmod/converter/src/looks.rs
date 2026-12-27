//! Tells the addon how to dress a compiled model: which bodygroups, materials and shapes make up every toggle and
//! reaction. `addon/lua/sona/looks.lua` reads it.

use serde_json::{Map, Value, json};
use sona::Avatar;
use sona::look::Change;

use sona_source::body::{Body, PieceKind, Switch};

use crate::skeleton::reference;

pub fn describe(avatar: &Avatar, body: &Body, has_hands: bool, has_npcs: bool) -> Value {
    let manifest = &avatar.manifest;
    let shown = |name: &str| {
        let piece = body.pieces.iter().find(|piece| piece.name == name).expect("switches name pieces");
        // The option that shows the part comes first when the part starts out visible.
        if piece.kind == (PieceKind::Switched { visible: true }) { 0 } else { 1 }
    };
    let switches = body.switches.iter().map(|switch| match switch {
        Some(Switch::Groups(names)) => {
            let groups: Map<String, Value> = names.iter().map(|name| (name.clone(), shown(name).into())).collect();
            json!({ "groups": groups })
        }
        Some(Switch::Slot(name)) => json!({ "slot": name }),
        None => json!({}),
    });
    let slots: Map<String, Value> = body.slots.iter().map(|slot| (slot.name(), slot.material.into())).collect();
    let look = |change: &Change| {
        let shapes = change.shapes.iter().filter_map(|(source, weight)| {
            Some((body.shapes.iter().find(|shape| shape.source == *source)?.name.clone(), json!(weight)))
        });
        json!({
            "show": change.show,
            "hide": change.hide,
            "materials": change.materials,
            "shapes": Value::Object(shapes.collect()),
        })
    };
    let toggles = manifest.toggles.iter().zip(&avatar.toggles).map(
        |((name, toggle), change)| json!({ "name": name, "on": toggle.on, "group": toggle.look.group, "look": look(change) }),
    );
    // Nobody blinks while something else moves the eyelids.
    let is_lid = avatar.model.lids();
    let lids: Vec<&String> = body.shapes.iter().filter(|shape| is_lid[shape.source]).map(|shape| &shape.name).collect();
    let reactions = manifest.reactions.iter().zip(&avatar.reactions).map(|((name, reaction), change)| {
        let sounds: Vec<String> = reaction.play.iter().map(|path| sound_name(path)).collect();
        json!({
            "name": name,
            "on": reaction.on,
            "tier": reaction.tier,
            "seconds": reaction.seconds,
            "sounds": sounds,
            "look": look(change),
        })
    });
    json!({
        "avatar": manifest.id,
        "name": manifest.name,
        "hands": has_hands,
        "npcs": has_npcs,
        "hips": { "avatar": body.bones[body.pelvis].world.w_axis.z, "game": reference().bones[body.pelvis].world.w_axis.z },
        "parts": switches.collect::<Vec<_>>(),
        "hidden": (0..avatar.optional.len()).filter(|&part| avatar.optional[part]).collect::<Vec<_>>(),
        "slots": slots,
        "lids": lids,
        "toggles": toggles.collect::<Vec<_>>(),
        "reactions": reactions.collect::<Vec<_>>(),
    })
}

/// The archive allows few letters in names, so sounds go by the hash of their path.
pub fn sound_name(path: &str) -> String {
    let extension = path.rsplit('.').next().unwrap_or_default().to_lowercase();
    format!("{}.{extension}", &blake3::hash(path.as_bytes()).to_hex()[..12])
}
