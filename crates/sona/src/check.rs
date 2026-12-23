//! What an author should fix before sharing an avatar.

use serde::Serialize;

use crate::{Avatar, HumanBone};

#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Problem {
    /// Path of the setting in `sona.json`. Problems of the model itself start with `model`.
    pub at: Vec<String>,
    pub message: String,
    /// Games refuse the avatar until this is fixed.
    pub fatal: bool,
}

/// The largest model that a converter in `games/*/converter` can fit into its game's format.
struct Limit {
    game: &'static str,
    title: &'static str,
    bones: usize,
    vertices: usize,
    triangles: usize,
    materials: usize,
}

const LIMITS: [Limit; 2] = [
    Limit { game: "garrysmod", title: "Garry's Mod", bones: 255, vertices: 512_000, triangles: usize::MAX, materials: 32 },
    Limit { game: "postal2", title: "POSTAL 2", bones: 682, vertices: 65_535, triangles: 65_535, materials: usize::MAX },
];

/// Bones without which a limb or the whole avatar stays stiff.
const ESSENTIAL_BONES: [HumanBone; 14] = {
    use HumanBone::*;
    [
        Hips,
        Head,
        LeftUpperArm,
        LeftLowerArm,
        LeftHand,
        RightUpperArm,
        RightLowerArm,
        RightHand,
        LeftUpperLeg,
        LeftLowerLeg,
        LeftFoot,
        RightUpperLeg,
        RightLowerLeg,
        RightFoot,
    ]
};

impl Problem {
    pub fn fatal<const N: usize>(at: [&str; N], message: impl ToString) -> Self {
        Self { at: at.map(str::to_owned).into(), message: message.to_string(), fatal: true }
    }

    fn advice<const N: usize>(at: [&str; N], message: impl ToString) -> Self {
        Self { fatal: false, ..Self::fatal(at, message) }
    }
}

/// Checks a loaded avatar as `game` sees it. Limits of single games stay out when `game` is empty.
pub fn check(avatar: &Avatar, game: &str) -> Vec<Problem> {
    let (manifest, model) = (&avatar.manifest, &avatar.model);
    let mut problems = Vec::new();
    let mut advise = |wrong: bool, field: &str, message: &str| {
        if wrong {
            problems.push(Problem::advice([field], message));
        }
    };
    advise(
        !is_reverse_domain(&manifest.id),
        "id",
        "The id needs lowercase words with dots between them, like com.example.robin.",
    );
    advise(manifest.name.trim().is_empty(), "name", "Players choose the avatar by its name, so give it one.");
    advise(!is_version(&manifest.version), "version", "The version needs numbers with dots between them, like 1.0.0.");
    advise(manifest.authors.iter().all(|author| author.trim().is_empty()), "authors", "Say who made the avatar.");
    advise(manifest.license.trim().is_empty(), "license", "Say what others may do with the avatar, for example CC-BY-4.0.");

    for bone in ESSENTIAL_BONES.iter().filter(|bone| model.human[**bone].is_none()) {
        let name = bone.name();
        let message = format!("No bone was recognised as {name}, so it stays stiff. Name it {name} in the model file.");
        problems.push(Problem::advice(["model", "bones", name], message));
    }
    for limit in LIMITS.iter().filter(|limit| limit.game == game) {
        for (what, count, most) in [
            ("bones", model.bones.len(), limit.bones),
            ("vertices", model.vertices.len(), limit.vertices),
            ("triangles", model.indices.len() / 3, limit.triangles),
            ("materials", model.materials.len(), limit.materials),
        ] {
            if count > most {
                let message =
                    format!("{} takes at most {most} {what} and this has {count}. Give that game a simpler model.", limit.title);
                problems.push(Problem::advice(["model", what], message));
            }
        }
    }
    problems
}

fn is_reverse_domain(id: &str) -> bool {
    let word = |word: &str| !word.is_empty() && word.chars().all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-');
    id.contains('.') && id.split('.').all(word)
}

fn is_version(version: &str) -> bool {
    version.split('.').all(|number| number.parse::<u32>().is_ok())
}
