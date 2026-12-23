//! What the converter reads from the player's own copy of the game: skeletons, never geometry.

use std::fs;
use std::path::{Path, PathBuf};

use anyhow::{Context, Result};
use glam::{Mat4, Quat, Vec3};

use crate::face::LIP;
use crate::fit::human_bone;
use crate::package::Package;
use crate::skeletal::{Bone, Skeleton};
use sona::HumanBone::*;

const APP: u32 = 223470;
const BODY: [&str; 2] = ["Characters", "Avg_Dude"];
const HEAD: [&str; 2] = ["MoreHeads", "AW_Dude"];
/// Only the arms of the first person view have these bones. Everybody else's fingers have other names, or paws.
const LITTLE_FINGERS: [&str; 2] = ["Bip01 L Finger4", "Bip01 R Finger4"];
/// The kicking leg is a weapon too. The Dude kicks with his left.
const FOOT: &str = "FP_Dude_Foot";
/// Where the mouth of a head is when the game's head does not say.
const USUAL_LIP: Vec3 = Vec3::new(5.4, 0.0, -3.1);
/// Joints that differ by less than this many units, about three millimetres, can share a pair of arms.
const ALIKE: f32 = 0.25;
/// The cosine of half the angle by which grips may differ.
const SAME_GRIP: f32 = 0.999;

pub struct Game {
    pub body: Skeleton,
    /// The first bone of the head, relative to the head's actor. Hats hang from it.
    pub head: Mat4,
    pub lip: Vec3,
    /// Weapons that share a skeleton can share a pair of arms.
    pub weapons: Vec<Weapons>,
}

pub struct Weapons {
    pub skeleton: Skeleton,
    pub names: Vec<String>,
    pub is_foot: bool,
}

/// Finds the game through Steam, or among the programs that Windows can uninstall.
pub fn find() -> Result<PathBuf> {
    from_steam()
        .or_else(installed)
        .context("POSTAL 2 was not found; name the folder that contains its \"Animations\" and \"System\" with --game")
}

fn from_steam() -> Option<PathBuf> {
    let (app, library) = steamlocate::SteamDir::locate().ok()?.find_app(APP).ok()??;
    Some(library.resolve_app_dir(&app))
}

#[cfg(windows)]
fn installed() -> Option<PathBuf> {
    use winreg::{HKCU, HKLM, enums::*};
    let programs = [(HKLM, KEY_WOW64_32KEY), (HKLM, KEY_WOW64_64KEY), (HKCU, 0)].into_iter().filter_map(|(root, view)| {
        root.open_subkey_with_flags(r"Software\Microsoft\Windows\CurrentVersion\Uninstall", KEY_READ | view).ok()
    });
    let folders = programs.flat_map(|programs| {
        let folder = |name: String| programs.open_subkey(name).ok()?.get_value::<String, _>("InstallLocation").ok();
        programs.enum_keys().flatten().filter_map(folder).collect::<Vec<_>>()
    });
    folders.filter(|folder| !folder.is_empty()).find_map(|folder| within(Path::new(&folder)))
}

#[cfg(not(windows))]
fn installed() -> Option<PathBuf> {
    None
}

/// The game in a folder, or one folder further down, where collections keep it.
pub fn within(folder: &Path) -> Option<PathBuf> {
    let is_game = |folder: &PathBuf| folder.join("Animations").join(format!("{}.ukx", BODY[0])).is_file();
    [folder.to_owned()].into_iter().chain(entries(folder)).find(is_game)
}

/// The folders of this name: the game's own first, then those of expansions and big mods, which live beside it.
pub fn folders(game: &Path, name: &str) -> Vec<PathBuf> {
    [game.to_owned()].into_iter().chain(entries(game)).map(|part| part.join(name)).filter(|folder| folder.is_dir()).collect()
}

fn entries(folder: &Path) -> Vec<PathBuf> {
    let mut entries: Vec<PathBuf> = fs::read_dir(folder).into_iter().flatten().flatten().map(|entry| entry.path()).collect();
    entries.sort();
    entries
}

impl Game {
    pub fn read(folder: &Path) -> Result<Self> {
        let mesh = |[package, name]: [&str; 2]| {
            let package = Package::open(&folder.join("Animations").join(format!("{package}.ukx")))?;
            let export = package.of_class("SkeletalMesh").find(|mesh| mesh.name.eq_ignore_ascii_case(name));
            Skeleton::read(&package, export.with_context(|| format!("{} has no mesh {name}", package.name))?)
        };
        let body = mesh(BODY)?;
        let head = mesh(HEAD)?;
        let of_head = |bone: usize| head.place.matrix() * head.bones[bone].rest;
        let lip = head.find(LIP).map_or(USUAL_LIP, |lip| of_head(lip).w_axis.truncate());
        Ok(Self { body, head: of_head(0), lip, weapons: read_weapons(folder) })
    }
}

/// Finds the first person weapons in all packages. Meshes that cannot be read belong to mods and are left out.
fn read_weapons(folder: &Path) -> Vec<Weapons> {
    let mut found: Vec<(Vec<Joint>, Weapons)> = Vec::new();
    for path in folders(folder, "Animations").iter().flat_map(|folder| entries(folder)) {
        let is_ours = path.file_name().is_some_and(|name| name.to_string_lossy().starts_with("Sona"));
        let Some(package) = Package::open(&path).ok().filter(|_| !is_ours) else { continue };
        for export in package.of_class("SkeletalMesh") {
            let known = found.iter().any(|(_, weapons)| weapons.names.contains(&export.name));
            let Some(skeleton) = Skeleton::read(&package, export).ok().filter(|_| !known) else { continue };
            if LITTLE_FINGERS.iter().any(|finger| skeleton.find(finger).is_none()) {
                continue;
            }
            let is_foot = export.name.eq_ignore_ascii_case(FOOT);
            let animated = skeleton.animated_bones(&package).unwrap_or_default();
            let joints = joints(&skeleton, is_foot, &animated);
            match found.iter_mut().find(|(known, weapons)| weapons.is_foot == is_foot && are_alike(known, &joints)) {
                Some((_, weapons)) => weapons.names.push(export.name.clone()),
                None => found.push((joints, Weapons { skeleton, names: vec![export.name.clone()], is_foot })),
            }
        }
    }
    // Weapons that were installed later get the most common arms.
    found.sort_by_key(|(_, weapons)| (weapons.is_foot, std::cmp::Reverse(weapons.names.len())));
    found.into_iter().map(|(_, weapons)| weapons).collect()
}

/// Whether a bone belongs to the arms, or to the leg that kicks.
pub fn is_limb(name: &str, is_foot: bool) -> bool {
    human_bone(name).is_some_and(|bone| match is_foot {
        true => matches!(bone, LeftUpperLeg | LeftLowerLeg | LeftFoot),
        false => bone as u8 >= LeftShoulder as u8,
    })
}

/// A bone, its parent, and where it sits on the parent. Animations move bones by name, so equal joints move alike. An
/// animation may leave out a hand that holds still; its bones keep the turn that they have in the mesh.
type Joint = (String, String, Vec3, Option<Quat>);

fn joints(skeleton: &Skeleton, is_foot: bool, animated: &[String]) -> Vec<Joint> {
    let place = skeleton.place.matrix();
    let of_limb = skeleton.bones.iter().filter(|bone| is_limb(&bone.name, is_foot));
    let joint = |bone: &Bone| {
        let parent = &skeleton.bones[bone.parent];
        let local = (place * parent.rest).inverse() * (place * bone.rest);
        let offset = local.w_axis.truncate() * place.determinant().abs().cbrt();
        let is_still = !animated.is_empty() && !animated.iter().any(|name| name.eq_ignore_ascii_case(&bone.name));
        let turn = is_still.then(|| local.to_scale_rotation_translation().1);
        (bone.name.to_lowercase(), parent.name.to_lowercase(), offset, turn)
    };
    of_limb.map(joint).collect()
}

fn are_alike(a: &[Joint], b: &[Joint]) -> bool {
    let same_grip = |a: Option<Quat>, b: Option<Quat>| match (a, b) {
        (Some(a), Some(b)) => a.dot(b).abs() > SAME_GRIP,
        _ => a == b,
    };
    let alike = |(a, b): (&Joint, &Joint)| (&a.0, &a.1) == (&b.0, &b.1) && a.2.distance(b.2) < ALIKE && same_grip(a.3, b.3);
    a.len() == b.len() && a.iter().zip(b).all(alike)
}
