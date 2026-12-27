//! What there is to choose from in files that somebody gave us: packages and the models in them, with a picture of each.

use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::{Arc, Mutex, PoisonError};

use serde::Serialize;
use sona::Package;

use crate::files::{WHOLE, ending, stem};
use crate::portrait::{face, figure};
use crate::{Error, Files, Opened, Result, blender, convert, find, label};

/// Pixels along the side of textures that only have to do for a small picture.
const GLANCE: u32 = 512;
/// Packages up to this size are looked into at once, because small ones are often shaders and tools without any model.
const QUICK: u64 = 32 << 20;
/// Words for models that were made for telephones, and for those that nobody should take first.
const LIGHT: [&str; 4] = ["quest", "android", "mobile", "light"];
const LATER: [&str; 5] = ["adult", "nsfw", "sps", "lewd", "18"];

/// Files that wait for a choice. What was unpacked last stays open.
pub struct Offer {
    files: Files,
    open: Mutex<Option<Open>>,
}

/// A bundle that was unpacked.
#[derive(Clone)]
struct Open {
    path: String,
    files: Arc<Files>,
    models: Vec<Model>,
}

/// A package, a project or a whole model.
#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Bundle {
    pub path: String,
    pub name: String,
    pub kind: Kind,
    pub bytes: Option<u64>,
    /// There is a newer version of the same thing.
    pub is_old: bool,
    /// What most people came for, as far as names and sizes tell.
    pub is_likely: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum Kind {
    Package,
    Project,
    Model,
    Blender,
}

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Model {
    pub path: String,
    pub name: String,
    /// The name without the words that all of them share.
    pub short: String,
    /// It was made for telephones and shows less.
    pub is_light: bool,
}

impl Offer {
    pub fn new(paths: &[PathBuf]) -> Result<Self> {
        Ok(Self { files: Files::gather(paths)?, open: Mutex::default() })
    }

    /// What one has to choose from before the models. Empty if there is only one of them.
    pub fn bundles(&self) -> Vec<Bundle> {
        if self.files.closed() < 2 {
            return Vec::new();
        }
        let is_useful = |(path, bytes): &(&str, Option<u64>)| {
            let is_small = bytes.is_some_and(|bytes| bytes < QUICK) && ending(path) == "unitypackage";
            // A damaged one stays, so that whoever opens it hears about it.
            !is_small || self.files.peek(path).unwrap_or(true)
        };
        let all: Vec<_> = self.files.bundles().into_iter().filter(is_useful).collect();
        let is_whole = |path: &str| WHOLE.contains(&&*ending(path));
        let names = |whole: bool| all.iter().map(|(path, _)| *path).filter(|path| is_whole(path) == whole).collect::<Vec<_>>();
        let (closed, whole) = (names(false), names(true));
        let bundle = |&(path, bytes): &(&str, Option<u64>)| {
            let kind = match &*ending(path) {
                "unitypackage" => Kind::Package,
                "blend" => Kind::Blender,
                "sona" | "vrm" | "glb" => Kind::Model,
                _ => Kind::Project,
            };
            let name = if is_whole(path) { format!("{}.{}", label(path, &whole), ending(path)) } else { label(path, &closed) };
            Bundle { path: path.to_owned(), name, kind, bytes, is_old: false, is_likely: false }
        };
        let mut bundles: Vec<Bundle> = all.iter().map(bundle).collect();
        bundles.sort_by_key(|bundle| bundle.name.to_lowercase());

        let versions: Vec<_> = bundles.iter().map(|bundle| (bundle.kind, version(stem(&bundle.path)))).collect();
        for (bundle, (kind, own)) in bundles.iter_mut().zip(&versions) {
            let is_newer = |(other, version): &(Kind, Option<(String, Vec<u32>)>)| match (version, own) {
                (Some((name, version)), Some((own_name, own))) => other == kind && name == own_name && version > own,
                _ => false,
            };
            bundle.is_old = versions.iter().any(is_newer);
        }
        let rank =
            |bundle: &&mut Bundle| (bundle.is_old, bundle.kind, has(&bundle.name, &LATER), std::cmp::Reverse(bundle.bytes));
        if let Some(likely) = bundles.iter_mut().min_by_key(rank) {
            likely.is_likely = true;
        }
        bundles
    }

    /// The models in one of the bundles, or in everything if nothing has to be chosen before.
    pub fn models(&self, bundle: &str) -> Result<Vec<Model>> {
        Ok(self.open(bundle)?.models)
    }

    fn open(&self, bundle: &str) -> Result<Open> {
        let mut open = self.open.lock().unwrap_or_else(PoisonError::into_inner);
        if let Some(open) = open.as_ref().filter(|open| open.path == bundle) {
            return Ok(open.clone());
        }
        *open = None;
        let mut files = self.files.clone();
        let only = files.bundles().first().map(|(path, _)| (*path).to_owned()).filter(|_| files.closed() == 1);
        if let Some(path) = Some(bundle).filter(|bundle| !bundle.is_empty()).or(only.as_deref()) {
            files.unpack(path)?;
        }
        let mut found: Vec<(String, String)> = find(&mut files)?;
        // Authors build on some of their prefabs and ask others to leave them alone.
        let is_meant = |(name, _): &(String, String)| !name.to_lowercase().contains("do not use");
        if found.iter().any(is_meant) {
            found.retain(is_meant);
        }
        let short = shorten(&found.iter().map(|(name, _)| name.as_str()).collect::<Vec<_>>());
        let models = found.into_iter().zip(short);
        let mut models: Vec<Model> =
            models.map(|((name, path), short)| Model { path, is_light: has(&name, &LIGHT), name, short }).collect();
        models.sort_by_key(|model| model.is_light);
        Ok(open.insert(Open { path: bundle.to_owned(), files: files.into(), models }).clone())
    }

    /// Makes an avatar of a model.
    pub fn take(&self, bundle: &str, model: &str) -> Result<Opened> {
        let Open { files, models, .. } = self.open(bundle)?;
        // The name of a package with a single model tells more than that of the model, which is often the same in all of them.
        let name = if models.len() == 1 && !bundle.is_empty() { bundle } else { model };
        let name = stem(name).trim_end_matches("Prefab").trim_end_matches("prefab").trim_end_matches([' ', '_']);
        let mut opened = convert(model, if name.is_empty() { stem(model) } else { name }, &mut Files::clone(&files), None)?;
        if !opened.package.files.contains_key("icon.png")
            && let Some(icon) = face(&opened.package)
        {
            opened.package.files.insert("icon.png".into(), icon);
        }
        Ok(opened)
    }

    /// A picture of a model from head to toe.
    pub fn picture(&self, bundle: &str, model: &str, width: u32, height: u32) -> Result<Vec<u8>> {
        let mut files = Files::clone(&self.open(bundle)?.files);
        if ending(model) == "blend" {
            // Blender would take too long. What it saved with the file has to do.
            return blender::thumbnail(&files.begin(model, 1 << 20)?).ok_or(Error::NoModel);
        }
        let package: Package = convert(model, stem(model), &mut files, Some(GLANCE))?.package;
        figure(&package, width, height)
    }
}

fn has(name: &str, words: &[&str]) -> bool {
    name.to_lowercase().split(|letter: char| !letter.is_alphanumeric()).any(|word| words.contains(&word))
}

/// A name without its version, and the version: `Doll v1.2 PC` is `Doll PC` and 1, 2.
fn version(name: &str) -> Option<(String, Vec<u32>)> {
    let words: Vec<&str> = name.split([' ', '_']).collect();
    let numbers = |word: &str| -> Option<Vec<u32>> {
        let plain = word.trim_start_matches(['v', 'V']);
        let numbers: Option<Vec<u32>> = plain.split('.').map(|number| number.parse().ok()).collect();
        numbers.filter(|numbers| numbers.len() > 1 || plain != word)
    };
    let (place, version) = words.iter().enumerate().rev().find_map(|(i, word)| Some((i, numbers(word)?)))?;
    let rest: Vec<&str> = words.iter().enumerate().filter(|(i, _)| *i != place).map(|(_, word)| *word).collect();
    Some((rest.join(" ").to_lowercase(), version))
}

/// Names without the words at the beginning and at the end that all of them have.
fn shorten(names: &[&str]) -> Vec<String> {
    let mut words: Vec<Vec<&str>> =
        names.iter().map(|name| name.split([' ', '_']).filter(|word| !word.is_empty()).collect()).collect();
    if words.len() > 1 {
        for end in [false, true] {
            let last = |words: &Vec<&str>| if end { words.last() } else { words.first() }.map(|word| word.to_string());
            while words.iter().all(|own| own.len() > 1 && last(own) == last(&words[0])) {
                words.iter_mut().for_each(|words| _ = words.remove(if end { words.len() - 1 } else { 0 }));
            }
        }
    }
    let mut seen = HashMap::new();
    words.iter().for_each(|words| *seen.entry(words.join(" ")).or_insert(0) += 1);
    let pick = |(words, name): (&Vec<&str>, &&str)| {
        let short = words.join(" ");
        if short.is_empty() || seen[&short] > 1 { (*name).to_owned() } else { short }
    };
    words.iter().zip(names).map(pick).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn versions_are_understood() {
        assert_eq!(version("VRC Mayu 3.6.3"), Some(("vrc mayu".into(), vec![3, 6, 3])));
        assert_eq!(version("Doll_v2 PC"), Some(("doll pc".into(), vec![2])));
        assert_eq!((version("Doll 2"), version("Doll")), (None, None));
        assert!(version("Doll 1.10") > version("Doll 1.9"));
    }

    #[test]
    fn names_lose_what_they_share() {
        let short = |names: &[&str]| shorten(names);
        assert_eq!(
            short(&["VRC Mayu Tora PC Prefab", "VRC Mayu Tora Quest Prefab", "VRC Mayu Oyama PC Prefab"]),
            ["Tora PC", "Tora Quest", "Oyama PC"]
        );
        assert_eq!(short(&["Doll", "Doll_Light"]), ["Doll", "Doll Light"]);
        assert_eq!(short(&["Only_one"]), ["Only one"]);
    }
}
