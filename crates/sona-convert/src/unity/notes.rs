//! What Unity notes about a model beside it: which materials it wears, which bones are whose, and how its parts are numbered.

use std::collections::HashMap;

use sona::HumanBone;
use twox_hash::XxHash64;

use super::yaml::{Value, parse};
use crate::Files;

#[derive(Clone, Default)]
pub struct Notes {
    /// Paths of materials by their names in the model.
    pub materials: HashMap<String, String>,
    pub humans: Vec<(HumanBone, String)>,
    /// Names by number, from before Unity made numbers out of names.
    pub names: HashMap<i64, String>,
    pub keeps_root: bool,
    /// Things on one node stand in the order of the file, not of their names.
    pub keeps_order: bool,
}

pub fn read(path: &str, files: &mut Files) -> Notes {
    let text = files.text(&format!("{path}.meta")).unwrap_or_default();
    let Some(value) = parse(&text) else { return Notes::default() };
    let importer = value.get("ModelImporter");
    let meshes = importer.get("meshes");
    let mut notes = Notes {
        keeps_root: meshes.get("preserveHierarchy").text() == "1",
        keeps_order: meshes.get("sortHierarchyByName").text() == "0",
        ..Notes::default()
    };
    for object in importer.get("externalObjects").list() {
        if let Some(material) = files.by_guid(object.get("second").guid()) {
            notes.materials.insert(object.get("first").get("name").text().to_owned(), material);
        }
    }
    for bone in importer.get("humanDescription").get("human").list() {
        if let Some(human) = human(bone.get("humanName").text()) {
            notes.humans.push((human, bone.get("boneName").text().to_owned()));
        }
    }
    for entry in importer.get("internalIDToNameTable").list() {
        let id = entry.get("first").entries().first().and_then(|(_, id)| id.text().parse().ok());
        notes.names.extend(id.map(|id| (id, entry.get("second").text().to_owned())));
    }
    for (id, name) in importer.get("fileIDToRecycleName").entries() {
        notes.names.extend(id.parse().ok().map(|id| (id, name.text().to_owned())));
    }
    notes
}

/// The number that Unity gives to a part of a model.
pub fn id(class: &str, path: &str) -> i64 {
    XxHash64::oneshot(0, format!("Type:{class}->{path}0").as_bytes()) as i64
}

/// Unity's name of a human bone, such as `LeftUpperLeg` or `Left Thumb Proximal`.
pub fn human(name: &str) -> Option<HumanBone> {
    let name: String = name.split(' ').collect();
    let name = match name.split_once("Thumb") {
        Some((side, "Proximal")) => format!("{side}ThumbMetacarpal"),
        Some((side, "Intermediate")) => format!("{side}ThumbProximal"),
        _ => name,
    };
    let (first, rest) = name.split_at_checked(1)?;
    HumanBone::from_name(&(first.to_lowercase() + rest))
}

/// Numbers of blend shapes, which Unity packs into one text of hexadecimal digits.
pub fn numbers(value: &Value) -> Vec<i32> {
    if !value.list().is_empty() {
        return value.list().iter().filter_map(|value| value.text().parse().ok()).collect();
    }
    let digit = |pair: &[u8]| u8::from_str_radix(std::str::from_utf8(pair).unwrap_or_default(), 16).unwrap_or_default();
    let bytes: Vec<u8> = value.text().as_bytes().as_chunks::<2>().0.iter().map(|pair| digit(pair)).collect();
    bytes.as_chunks::<4>().0.iter().map(|bytes| i32::from_le_bytes(*bytes)).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn numbers_parts_like_unity() {
        assert_eq!(id("GameObject", "//RootNode/root"), 919132149155446097);
        assert_eq!(id("Transform", "//RootNode/root/Transform"), -8679921383154817045);
    }

    #[test]
    fn knows_the_bones() {
        assert_eq!(human("Left Thumb Intermediate"), Some(HumanBone::LeftThumbProximal));
        assert_eq!(human("UpperChest"), Some(HumanBone::UpperChest));
        assert_eq!(human(""), None);
    }

    #[test]
    fn unpacks_numbers() {
        assert_eq!(numbers(&Value::Text("0b000000ffffffff".into())), [11, -1]);
    }
}
