//! Reads and writes DMX, Valve's binary format for meshes: a list of elements that refer to each other.

use anyhow::{Context, Result, bail, ensure};

const HEADER: &str = "<!-- dmx encoding binary 9 format model 22 -->\n";
const ELEMENT: u8 = 1;
const TEXT: u8 = 5;
const INT: u8 = 2;
const FLOAT: u8 = 3;
const BOOL: u8 = 4;
const QUATERNION: u8 = 13;
const ARRAY: u8 = 32;
/// Bytes of one value of every other type. Blobs, type 6, do not appear in models.
const SIZES: [usize; 17] = [0, 0, 4, 4, 1, 0, 0, 4, 4, 8, 12, 16, 12, 16, 64, 8, 1];

pub struct Dmx {
    /// The first one is the root.
    pub elements: Vec<Element>,
}

#[derive(Clone, Default)]
pub struct Element {
    pub class: String,
    pub name: String,
    id: [u8; 16],
    pub attributes: Vec<(String, Value)>,
}

#[derive(Clone, PartialEq, Debug)]
pub enum Value {
    Element(Option<usize>),
    Elements(Vec<Option<usize>>),
    Text(String),
    Texts(Vec<String>),
    /// Numbers and vectors by the type's number, as they are in the file.
    Plain(u8, Vec<u8>),
    List(u8, Vec<u8>),
}

impl Value {
    pub fn bool(value: bool) -> Self {
        Self::Plain(BOOL, vec![value.into()])
    }

    pub fn elements(elements: Vec<usize>) -> Self {
        Self::Elements(elements.into_iter().map(Some).collect())
    }

    pub fn ints(values: impl IntoIterator<Item = i32>) -> Self {
        Self::List(INT, values.into_iter().flat_map(i32::to_le_bytes).collect())
    }

    /// Lists of numbers, or of vectors with up to four.
    pub fn vectors<const N: usize>(values: impl IntoIterator<Item = [f32; N]>) -> Self {
        let kind = [FLOAT, 9, 10, 11][N - 1];
        Self::List(kind, values.into_iter().flatten().flat_map(f32::to_le_bytes).collect())
    }

    /// Makes a list of one value that value.
    pub fn single(self) -> Self {
        if let Self::List(kind, bytes) = self { Self::Plain(kind, bytes) } else { self }
    }

    pub fn vector(value: [f32; 3]) -> Self {
        Self::vectors([value]).single()
    }

    pub fn quaternion(value: [f32; 4]) -> Self {
        Self::Plain(QUATERNION, value.into_iter().flat_map(f32::to_le_bytes).collect())
    }
}

impl Element {
    pub fn get(&self, name: &str) -> Option<&Value> {
        self.attributes.iter().find(|(known, _)| known == name).map(|(_, value)| value)
    }

    pub fn set(&mut self, name: &str, value: Value) {
        match self.attributes.iter_mut().find(|(known, _)| known == name) {
            Some((_, old)) => *old = value,
            None => self.attributes.push((name.into(), value)),
        }
    }

    pub fn element(&self, name: &str) -> Option<usize> {
        if let Value::Element(element) = self.get(name)? { *element } else { None }
    }

    pub fn elements(&self, name: &str) -> impl Iterator<Item = usize> {
        let elements = if let Some(Value::Elements(elements)) = self.get(name) { elements.as_slice() } else { &[] };
        elements.iter().copied().flatten()
    }

    /// The numbers of a list, read as four bytes each.
    pub fn list<T>(&self, name: &str, read: fn([u8; 4]) -> T) -> Vec<T> {
        let Some(Value::List(_, bytes)) = self.get(name) else { return Vec::new() };
        bytes.as_chunks::<4>().0.iter().map(|bytes| read(*bytes)).collect()
    }
}

impl Dmx {
    pub fn read(bytes: &[u8]) -> Result<Self> {
        let rest = bytes.strip_prefix(HEADER.as_bytes()).context("this DMX file has an unknown version")?;
        let mut reader = Reader(rest.get(1..).context("the file is cut off")?);
        ensure!(reader.count()? == 0, "this DMX file has a prefix");
        let words: Vec<String> = (0..reader.count()?).map(|_| reader.text()).collect::<Result<_>>()?;
        let word = |index: i32| words.get(index as usize).cloned().unwrap_or_default();
        let mut elements = Vec::new();
        for _ in 0..reader.count()? {
            let (class, name) = (word(reader.int()?), word(reader.int()?));
            elements.push(Element { class, name, id: reader.take(16)?.try_into()?, attributes: Vec::new() });
        }
        for element in &mut elements {
            for _ in 0..reader.count()? {
                let name = word(reader.int()?);
                let kind = reader.take(1)?[0];
                let value = match kind {
                    ELEMENT => Value::Element(usize::try_from(reader.int()?).ok()),
                    TEXT => Value::Text(word(reader.int()?)),
                    _ if kind < ARRAY => Value::Plain(kind, reader.take(size(kind)?)?.to_vec()),
                    _ => {
                        let (kind, count) = (kind - ARRAY, reader.count()?);
                        match kind {
                            ELEMENT => Value::Elements(
                                (0..count).map(|_| Ok(usize::try_from(reader.int()?).ok())).collect::<Result<_>>()?,
                            ),
                            TEXT => Value::Texts((0..count).map(|_| reader.text()).collect::<Result<_>>()?),
                            _ => Value::List(kind, reader.take(count * size(kind)?)?.to_vec()),
                        }
                    }
                };
                element.attributes.push((name, value));
            }
        }
        Ok(Self { elements })
    }

    /// Adds an element and returns its index.
    pub fn add(&mut self, class: &str, name: &str, attributes: impl IntoIterator<Item = (&'static str, Value)>) -> usize {
        let index = self.elements.len();
        let id = (u128::from_be_bytes(*b"sona's elements ") + index as u128).to_be_bytes();
        let attributes = attributes.into_iter().map(|(name, value)| (name.into(), value)).collect();
        self.elements.push(Element { class: class.into(), name: name.into(), id, attributes });
        index
    }

    /// Writes the elements that the root still leads to.
    pub fn write(&self) -> Vec<u8> {
        let mut order = vec![0];
        let mut places = vec![-1i32; self.elements.len()];
        places[0] = 0;
        let mut next = 0;
        while let Some(&index) = order.get(next) {
            for (_, value) in &self.elements[index].attributes {
                let linked = match value {
                    Value::Element(element) => std::slice::from_ref(element),
                    Value::Elements(elements) => elements,
                    _ => &[],
                };
                for &element in linked.iter().flatten() {
                    if places[element] < 0 {
                        places[element] = order.len() as i32;
                        order.push(element);
                    }
                }
            }
            next += 1;
        }

        let mut words: Vec<&str> = Vec::new();
        for element in order.iter().map(|&index| &self.elements[index]) {
            words.extend([element.class.as_str(), &element.name]);
            for (name, value) in &element.attributes {
                words.push(name);
                words.extend(if let Value::Text(text) = value { Some(text.as_str()) } else { None });
            }
        }
        words.sort_unstable();
        words.dedup();
        let word = |text: &str| (words.binary_search(&text).expect("collected above") as i32).to_le_bytes();
        let count = |length: usize| (length as i32).to_le_bytes();
        let place = |element: &Option<usize>| element.map_or(-1, |element| places[element]).to_le_bytes();

        let mut out = [HEADER.as_bytes(), &[0], &count(0), &count(words.len())].concat();
        words.iter().for_each(|word| out.extend(word.bytes().chain([0])));
        out.extend(count(order.len()));
        for element in order.iter().map(|&index| &self.elements[index]) {
            out.extend([word(&element.class), word(&element.name)].concat());
            out.extend(element.id);
        }
        for element in order.iter().map(|&index| &self.elements[index]) {
            out.extend(count(element.attributes.len()));
            for (name, value) in &element.attributes {
                out.extend(word(name));
                match value {
                    Value::Element(element) => out.extend([&[ELEMENT][..], &place(element)].concat()),
                    Value::Text(text) => out.extend([&[TEXT][..], &word(text)].concat()),
                    Value::Plain(kind, bytes) => out.extend([&[*kind][..], bytes].concat()),
                    Value::Elements(elements) => {
                        out.extend([&[ARRAY + ELEMENT][..], &count(elements.len())].concat());
                        elements.iter().for_each(|element| out.extend(place(element)));
                    }
                    Value::Texts(texts) => {
                        out.extend([&[ARRAY + TEXT][..], &count(texts.len())].concat());
                        texts.iter().for_each(|text| out.extend(text.bytes().chain([0])));
                    }
                    Value::List(kind, bytes) => {
                        out.extend([&[ARRAY + kind][..], &count(bytes.len() / SIZES[*kind as usize])].concat());
                        out.extend(bytes);
                    }
                }
            }
        }
        out
    }
}

fn size(kind: u8) -> Result<usize> {
    match SIZES.get(kind as usize) {
        Some(&size) if size > 0 => Ok(size),
        _ => bail!("the file has values of an unknown type {kind}"),
    }
}

struct Reader<'a>(&'a [u8]);

impl<'a> Reader<'a> {
    fn take(&mut self, count: usize) -> Result<&'a [u8]> {
        let (taken, rest) = self.0.split_at_checked(count).context("the file is cut off")?;
        self.0 = rest;
        Ok(taken)
    }

    fn int(&mut self) -> Result<i32> {
        Ok(i32::from_le_bytes(self.take(4)?.try_into()?))
    }

    fn count(&mut self) -> Result<usize> {
        usize::try_from(self.int()?).context("the file is damaged")
    }

    fn text(&mut self) -> Result<String> {
        let length = self.0.iter().position(|byte| *byte == 0).context("the file is cut off")?;
        let text = String::from_utf8_lossy(self.take(length)?).into_owned();
        self.take(1)?;
        Ok(text)
    }
}

#[cfg(test)]
mod tests {
    use super::{Dmx, Element, Value};

    #[test]
    fn reads_what_it_writes() {
        let mut dmx = Dmx { elements: vec![Element { name: "root".into(), ..Element::default() }] };
        dmx.add("DmeLost", "nobody refers to this", []);
        let mesh =
            dmx.add("DmeMesh", "mesh", [("position$0", Value::vectors([[1.0, 2.0, 3.0]])), ("visible", Value::bool(true))]);
        dmx.elements[mesh].set("self", Value::Element(Some(mesh)));
        dmx.elements[0].set("meshes", Value::Elements(vec![None, Some(mesh)]));
        dmx.elements[0].set("tags", Value::Texts(vec!["a".into(), String::new()]));
        let read = Dmx::read(&dmx.write()).unwrap();
        assert_eq!(read.elements.len(), 2);
        assert_eq!(read.elements[0].elements("meshes").collect::<Vec<_>>(), [1]);
        assert_eq!(read.elements[0].get("tags"), dmx.elements[0].get("tags"));
        assert_eq!(read.elements[1].list("position$0", f32::from_le_bytes), [1.0, 2.0, 3.0]);
        assert_eq!(read.elements[1].element("self"), Some(1));
    }
}
