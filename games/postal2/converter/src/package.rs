//! Reads and writes Unreal Engine 2 packages, the container of everything the game loads.

use std::path::Path;

use anyhow::{Context, Result, ensure};
use glam::{Quat, Vec3};

const TAG: u32 = 0x9E2A_83C1;
/// File and licensee version of POSTAL 2.
const VERSION: [u16; 2] = [118, 2];
/// Public, standalone, and loaded for client, server and editor.
const OBJECT_FLAGS: u32 = 0x000F_0004;
const NAME_FLAGS: u32 = 0x0007_0010;

/// An object: 0 is none, 1 the first export, -1 the first import.
pub type Ref = i32;

pub struct Package {
    pub name: String,
    data: Vec<u8>,
    names: Vec<String>,
    imports: Vec<(Ref, usize)>,
    pub exports: Vec<Export>,
}

pub struct Export {
    pub class: String,
    pub name: String,
    outer: Ref,
    offset: usize,
    size: usize,
}

impl Package {
    pub fn open(path: &Path) -> Result<Self> {
        let data = std::fs::read(path).with_context(|| format!("cannot read {}", path.display()))?;
        let name = path.file_stem().unwrap_or_default().to_string_lossy().into_owned();
        Self::parse(name, data).with_context(|| format!("{} is not a POSTAL 2 package", path.display()))
    }

    fn parse(name: String, data: Vec<u8>) -> Result<Self> {
        let mut r = Reader { data: &data, at: 0, names: &[] };
        ensure!(r.u32()? == TAG, "wrong signature");
        r.skip(8)?;
        let [name_count, name_at, export_count, export_at, import_count, import_at] = r.ints()?;

        r.at = name_at as usize;
        let mut names = Vec::new();
        for _ in 0..name_count {
            let length = r.index()? as usize;
            names.push(r.take(length)?.iter().take_while(|c| **c != 0).map(|c| *c as char).collect::<String>());
            r.skip(4)?;
        }
        r.at = import_at as usize;
        let mut imports = Vec::new();
        for _ in 0..import_count {
            let (_package, _class) = (r.index()?, r.index()?);
            imports.push((r.i32()?, r.index()? as usize));
        }
        r.at = export_at as usize;
        let mut exports = Vec::new();
        for _ in 0..export_count {
            let class = r.index()?;
            r.index()?;
            let outer = r.i32()?;
            let name = r.index()? as usize;
            r.skip(4)?;
            let size = r.index()? as usize;
            let offset = if size > 0 { r.index()? as usize } else { 0 };
            let class =
                usize::try_from(-class - 1).ok().and_then(|i| imports.get(i)).map_or("Class", |(_, class)| &names[*class]);
            exports.push(Export { class: class.to_owned(), name: names[name].clone(), outer, offset, size });
        }
        Ok(Self { name, data, names, imports, exports })
    }

    pub fn of_class(&self, class: &str) -> impl Iterator<Item = &Export> {
        self.exports.iter().filter(move |export| export.class == class)
    }

    /// The data of an object after its script properties.
    pub fn object(&self, export: &Export) -> Result<Reader<'_>> {
        let data = self.data.get(..export.offset + export.size).context("an object lies outside the file")?;
        let mut reader = Reader { data, at: export.offset, names: &self.names };
        reader.skip_properties()?;
        Ok(reader)
    }

    /// `Package.Group.Name` of an object.
    pub fn path(&self, object: Ref) -> Option<String> {
        let (outer, name) = match object {
            0 => return None,
            1.. => self.exports.get(object as usize - 1).map(|export| (export.outer, export.name.as_str()))?,
            _ => self.imports.get((-object - 1) as usize).map(|(outer, name)| (*outer, self.names[*name].as_str()))?,
        };
        let parent = if outer == 0 && object > 0 { Some(self.name.clone()) } else { self.path(outer) };
        Some(parent.map_or_else(|| name.to_owned(), |parent| format!("{parent}.{name}")))
    }
}

pub struct Reader<'a> {
    data: &'a [u8],
    at: usize,
    names: &'a [String],
}

impl<'a> Reader<'a> {
    pub fn take(&mut self, count: usize) -> Result<&'a [u8]> {
        let bytes = self.data.get(self.at..self.at.saturating_add(count)).context("the file ends early")?;
        self.at += count;
        Ok(bytes)
    }

    pub fn skip(&mut self, count: usize) -> Result<()> {
        self.take(count).map(drop)
    }

    pub fn array<const N: usize>(&mut self) -> Result<[u8; N]> {
        Ok(self.take(N)?.try_into().expect("took N bytes"))
    }

    pub fn u32(&mut self) -> Result<u32> {
        self.array().map(u32::from_le_bytes)
    }

    pub fn i32(&mut self) -> Result<i32> {
        self.array().map(i32::from_le_bytes)
    }

    pub fn f32(&mut self) -> Result<f32> {
        self.array().map(f32::from_le_bytes)
    }

    pub fn ints<const N: usize>(&mut self) -> Result<[i32; N]> {
        let mut ints = [0; N];
        for int in &mut ints {
            *int = self.i32()?;
        }
        Ok(ints)
    }

    pub fn vector(&mut self) -> Result<Vec3> {
        Ok(Vec3::new(self.f32()?, self.f32()?, self.f32()?))
    }

    pub fn quaternion(&mut self) -> Result<Quat> {
        Ok(Quat::from_xyzw(self.f32()?, self.f32()?, self.f32()?, self.f32()?).normalize())
    }

    /// Unreal's packed integer: a sign and six bits, then seven bits per byte.
    pub fn index(&mut self) -> Result<i32> {
        let [first] = self.array()?;
        let mut value = (first & 0x3F) as i32;
        let mut more = first & 0x40 != 0;
        let mut shift = 6;
        while more && shift < 32 {
            let [byte] = self.array()?;
            value |= ((byte & 0x7F) as i32) << shift;
            more = byte & 0x80 != 0;
            shift += 7;
        }
        Ok(if first & 0x80 != 0 { -value } else { value })
    }

    pub fn name(&mut self) -> Result<&'a str> {
        let index = self.index()?;
        self.names.get(index as usize).map(String::as_str).context("unknown name")
    }

    pub fn skip_items(&mut self, size: usize) -> Result<()> {
        let count = self.index()?;
        self.skip(count as usize * size)
    }

    fn skip_properties(&mut self) -> Result<()> {
        while self.name()? != "None" {
            let [info] = self.array()?;
            if info & 0xF == kind::STRUCT {
                self.name()?;
            }
            let size = match info >> 4 & 7 {
                0 => 1,
                1 => 2,
                2 => 4,
                3 => 12,
                4 => 16,
                5 => self.array::<1>()?[0] as usize,
                6 => u16::from_le_bytes(self.array()?) as usize,
                _ => self.u32()? as usize,
            };
            if info & 0xF == kind::BOOL {
                continue;
            }
            if info & 0x80 != 0 {
                let [index] = self.array()?;
                self.skip(if index & 0x80 == 0 {
                    0
                } else if index & 0x40 == 0 {
                    1
                } else {
                    3
                })?;
            }
            self.skip(size)?;
        }
        Ok(())
    }
}

mod kind {
    pub const BYTE: u8 = 1;
    pub const INT: u8 = 2;
    pub const BOOL: u8 = 3;
    pub const FLOAT: u8 = 4;
    pub const OBJECT: u8 = 5;
    pub const ARRAY: u8 = 9;
    pub const STRUCT: u8 = 10;
    pub const TEXT: u8 = 13;
}

/// The value of a script variable.
pub enum Value<'a> {
    Byte(u8),
    Int(i32),
    Bool(bool),
    Float(f32),
    Object(Ref),
    Text(&'a str),
    Ints(&'a [i32]),
    Floats(&'a [f32]),
    Objects(&'a [Ref]),
    Names(&'a [String]),
    Texts(&'a [String]),
}

/// Builds a package. Objects can refer to those written before them.
pub struct Writer {
    names: Vec<String>,
    imports: Vec<[i32; 4]>,
    exports: Vec<(Ref, i32, Object)>,
}

impl Writer {
    pub fn new() -> Self {
        Self { names: vec!["None".into()], imports: Vec::new(), exports: Vec::new() }
    }

    /// Unreal names ignore case.
    fn name(&mut self, name: &str) -> i32 {
        let known = self.names.iter().position(|known| known.eq_ignore_ascii_case(name));
        known.unwrap_or_else(|| {
            self.names.push(name.to_owned());
            self.names.len() - 1
        }) as i32
    }

    /// Refers to `Package.Group.Name` in another package.
    pub fn import(&mut self, path: &str, class: &str) -> Ref {
        let class_package = if class == "Class" { "Core" } else { "Engine" };
        let parts: Vec<&str> = path.split('.').collect();
        let mut outer = 0;
        for (i, part) in parts.iter().enumerate() {
            let (package, class) = if i + 1 == parts.len() { (class_package, class) } else { ("Core", "Package") };
            let entry = [self.name(package), self.name(class), outer, self.name(part)];
            let known = self.imports.iter().position(|import| *import == entry);
            let index = known.unwrap_or_else(|| {
                self.imports.push(entry);
                self.imports.len() - 1
            });
            outer = -(index as i32) - 1;
        }
        outer
    }

    /// Adds an object of `Package.Class` with everything `write` puts into it.
    pub fn add(&mut self, class: &str, name: &str, write: impl FnOnce(&mut Self, &mut Object)) -> Ref {
        let class = self.import(class, "Class");
        let name = self.name(name);
        let mut object = Object::default();
        write(self, &mut object);
        self.exports.push((class, name, object));
        self.exports.len() as Ref
    }

    pub fn finish(self) -> Vec<u8> {
        let mut out = Object::default();
        out.ints(&[TAG as i32, i32::from_le_bytes([VERSION[0] as u8, 0, VERSION[1] as u8, 0]), 1]);
        out.0.resize(out.0.len() + 24 + 16, 0);
        out.ints(&[1, self.exports.len() as i32, self.names.len() as i32]);
        let mut tables = [self.names.len(), out.0.len(), self.exports.len(), 0, self.imports.len(), 0];
        for name in &self.names {
            out.text(name);
            out.u32(NAME_FLAGS);
        }
        let mut offsets = Vec::new();
        for (_, _, object) in &self.exports {
            let start = out.0.len();
            offsets.push(start);
            out.0.extend(&object.0);
            for &at in &object.1 {
                let end = i32::from_le_bytes(object.0[at..at + 4].try_into().expect("four bytes")) + start as i32;
                out.0[start + at..start + at + 4].copy_from_slice(&end.to_le_bytes());
            }
        }
        tables[5] = out.0.len();
        for [package, class, outer, name] in self.imports {
            out.index(package);
            out.index(class);
            out.i32(outer);
            out.index(name);
        }
        tables[3] = out.0.len();
        for ((class, name, object), offset) in self.exports.iter().zip(offsets) {
            out.index(*class);
            out.index(0);
            out.i32(0);
            out.index(*name);
            out.u32(OBJECT_FLAGS);
            out.index(object.0.len() as i32);
            out.index(offset as i32);
        }
        for (i, value) in tables.iter().enumerate() {
            out.0[12 + i * 4..16 + i * 4].copy_from_slice(&(*value as i32).to_le_bytes());
        }
        out.0
    }
}

/// The bytes of one object, and where in them the ends of lazy arrays are stored.
#[derive(Default)]
pub struct Object(Vec<u8>, Vec<usize>);

impl Object {
    pub fn bytes(&mut self, bytes: &[u8]) {
        self.0.extend(bytes);
    }

    pub fn u32(&mut self, value: u32) {
        self.bytes(&value.to_le_bytes());
    }

    pub fn i32(&mut self, value: i32) {
        self.bytes(&value.to_le_bytes());
    }

    pub fn ints(&mut self, values: &[i32]) {
        values.iter().for_each(|value| self.i32(*value));
    }

    pub fn floats(&mut self, values: &[f32]) {
        values.iter().for_each(|value| self.bytes(&value.to_le_bytes()));
    }

    pub fn index(&mut self, value: i32) {
        let mut rest = value.unsigned_abs();
        let mut byte = (rest & 0x3F) as u8 | if value < 0 { 0x80 } else { 0 };
        rest >>= 6;
        self.0.push(if rest > 0 { byte | 0x40 } else { byte });
        while rest > 0 {
            byte = (rest & 0x7F) as u8;
            rest >>= 7;
            self.0.push(if rest > 0 { byte | 0x80 } else { byte });
        }
    }

    pub fn name(&mut self, package: &mut Writer, name: &str) {
        self.index(package.name(name));
    }

    /// Text outside Latin-1 is stored as UTF-16, marked by a negative length.
    fn text(&mut self, text: &str) {
        if text.chars().all(|c| (c as u32) < 256) {
            self.index(text.chars().count() as i32 + 1);
            self.0.extend(text.chars().map(|c| c as u8));
            self.0.push(0);
        } else {
            let wide: Vec<u16> = text.encode_utf16().chain([0]).collect();
            self.index(-(wide.len() as i32));
            wide.iter().for_each(|unit| self.bytes(&unit.to_le_bytes()));
        }
    }

    pub fn items<T>(&mut self, items: impl ExactSizeIterator<Item = T>, mut write: impl FnMut(&mut Self, T)) {
        self.index(items.len() as i32);
        items.for_each(|item| write(self, item));
    }

    pub fn empty_arrays(&mut self, count: usize) {
        self.0.extend(std::iter::repeat_n(0, count));
    }

    pub fn lazy_empty(&mut self) {
        self.lazy(&[]);
    }

    /// An array that the game can skip, because it starts with where it ends.
    pub fn lazy(&mut self, data: &[u8]) {
        self.1.push(self.0.len());
        self.i32(0);
        self.index(data.len() as i32);
        self.bytes(data);
        let at = self.1[self.1.len() - 1];
        let end = self.0.len() as i32;
        self.0[at..at + 4].copy_from_slice(&end.to_le_bytes());
    }

    /// Script variables come first in every object. Variables that are not set keep their default.
    pub fn properties(&mut self, package: &mut Writer, values: &[(&str, Value)]) {
        for (name, value) in values {
            if let Value::Bool(value) = value {
                self.name(package, name);
                self.0.push(kind::BOOL | if *value { 0x80 } else { 0 });
                continue;
            }
            let mut body = Object::default();
            let (kind, ()) = match value {
                Value::Bool(_) => unreachable!("written above"),
                Value::Byte(value) => (kind::BYTE, body.bytes(&[*value])),
                Value::Int(value) => (kind::INT, body.i32(*value)),
                Value::Float(value) => (kind::FLOAT, body.floats(&[*value])),
                Value::Object(value) => (kind::OBJECT, body.index(*value)),
                Value::Text(value) => (kind::TEXT, body.text(value)),
                Value::Ints(values) => (kind::ARRAY, body.items(values.iter(), |body, value| body.i32(*value))),
                Value::Floats(values) => (kind::ARRAY, body.items(values.iter(), |body, value| body.floats(&[*value]))),
                Value::Objects(values) => (kind::ARRAY, body.items(values.iter(), |body, value| body.index(*value))),
                Value::Names(values) => (kind::ARRAY, body.items(values.iter(), |body, value| body.name(package, value))),
                Value::Texts(values) => (kind::ARRAY, body.items(values.iter(), |body, value| body.text(value))),
            };
            self.name(package, name);
            self.0.push(kind | 7 << 4);
            self.i32(body.0.len() as i32);
            self.bytes(&body.0);
        }
        self.name(package, "None");
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn packed_integers_survive() {
        for value in [0, 1, -1, 63, 64, -64, 8191, 8192, 1 << 20, -(1 << 27), i32::MAX] {
            let mut object = Object::default();
            object.index(value);
            assert_eq!(Reader { data: &object.0, at: 0, names: &[] }.index().unwrap(), value);
        }
    }

    #[test]
    fn a_written_package_reads_back() {
        let mut writer = Writer::new();
        let set = writer.import("Characters.animAvg", "MeshAnimation");
        writer.add("Engine.Shader", "Fur", |package, object| {
            let names = ["Tail".to_owned()];
            let values = [
                ("TwoSided", Value::Bool(true)),
                ("Title", Value::Text("Лиса")),
                ("Diffuse", Value::Object(set)),
                ("Bones", Value::Names(&names)),
            ];
            object.properties(package, &values);
            object.lazy(b"abc");
        });
        let package = Package::parse("Test".into(), writer.finish()).unwrap();
        let fur = package.of_class("Shader").next().unwrap();
        let mut data = package.object(fur).unwrap();
        assert_eq!(package.path(1).unwrap(), "Test.Fur");
        assert_eq!(package.path(set).unwrap(), "Characters.animAvg");
        let end = data.i32().unwrap() as usize;
        assert_eq!((data.index().unwrap(), data.take(3).unwrap()), (3, &b"abc"[..]));
        assert_eq!(data.at, end);
    }
}
