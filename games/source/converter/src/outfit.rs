//! Toggles that are chosen before the build become part of the avatar, because these games cannot switch anything.

use anyhow::{Result, ensure};
use sona::Avatar;
use sona::manifest::Manifest;

/// Which toggles are on. `named` lists them; None takes the avatar's own choice.
pub fn choose(manifest: &Manifest, named: Option<&[String]>) -> Result<Vec<bool>> {
    let Some(named) = named else { return Ok(manifest.toggles.values().map(|toggle| toggle.on).collect()) };
    let known: Vec<&str> = manifest.toggles.keys().map(String::as_str).collect();
    for name in named {
        ensure!(known.contains(&name.as_str()), "the avatar has no toggle `{name}`; it has: {}", known.join(", "));
    }
    Ok(known.iter().map(|known| named.iter().any(|name| name == known)).collect())
}

/// The avatar with these toggles put on for good, and nothing left to switch.
pub fn wear(mut avatar: Avatar, toggles: &[bool]) -> Avatar {
    let mut is_hidden = std::mem::take(&mut avatar.optional);
    let mut materials: Vec<usize> = (0..avatar.model.materials.len()).collect();
    let mut shapes: Vec<(usize, f32)> = Vec::new();
    // Later toggles win, as everywhere.
    for (change, _) in avatar.toggles.iter().zip(toggles).filter(|(_, on)| **on) {
        change.show.iter().for_each(|&part| is_hidden[part] = false);
        change.hide.iter().for_each(|&part| is_hidden[part] = true);
        change.materials.iter().for_each(|&(from, to)| materials[from] = to);
        for &(shape, weight) in &change.shapes {
            shapes.retain(|(known, _)| *known != shape);
            shapes.push((shape, weight));
        }
    }
    let model = &mut avatar.model;
    for (shape, weight) in shapes {
        for delta in &model.shapes[shape].deltas {
            let vertex = &mut model.vertices[delta.vertex as usize];
            vertex.position += delta.position * weight;
            vertex.normal += delta.normal * weight;
        }
        // What is worn for good cannot be put on a second time.
        model.shapes[shape].deltas.clear();
    }
    let mut hidden = is_hidden.into_iter();
    model.parts.retain(|_| !hidden.next().unwrap_or(false));
    model.parts.iter_mut().for_each(|part| part.material = materials[part.material]);
    avatar.optional = vec![false; model.parts.len()];
    (avatar.toggles, avatar.reactions) = (Vec::new(), Vec::new());
    avatar
}
