//! A [`Look`] with its names resolved to indices of one model.

use crate::Error;
use crate::manifest::Look;
use crate::model::Model;

#[derive(Default)]
pub struct Change {
    pub show: Vec<usize>,
    pub hide: Vec<usize>,
    pub materials: Vec<(usize, usize)>,
    pub shapes: Vec<(usize, f32)>,
}

impl Change {
    /// Leaves out what the model does not have and reports the field, the entry in it and the error.
    pub fn resolve(look: &Look, model: &Model, mut unknown: impl FnMut(&str, &str, Error)) -> Self {
        let mut change = Self::default();
        for (field, names, parts) in [("show", &look.show, &mut change.show), ("hide", &look.hide, &mut change.hide)] {
            for name in names {
                let before = parts.len();
                parts.extend((0..model.parts.len()).filter(|&i| model.parts[i].name == *name));
                if parts.len() == before {
                    unknown(field, name, missing("part", name));
                }
            }
        }
        let material = |name: &str| {
            model.materials.iter().position(|material| material.name == name).ok_or_else(|| missing("material", name))
        };
        for (from, to) in &look.materials {
            match material(from).and_then(|from| Ok((from, material(to)?))) {
                Ok(swap) => change.materials.push(swap),
                Err(error) => unknown("materials", from, error),
            }
        }
        for (name, weight) in &look.shapes {
            match model.shapes.iter().position(|shape| shape.name == *name) {
                Some(shape) => change.shapes.push((shape, *weight)),
                None => unknown("shapes", name, missing("shape", name)),
            }
        }
        change
    }
}

fn missing(kind: &'static str, name: &str) -> Error {
    Error::Unknown { kind, name: name.to_owned() }
}
