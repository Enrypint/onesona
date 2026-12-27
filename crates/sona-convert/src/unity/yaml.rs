//! Unity's text files: a list of objects, each a small YAML document with a class and a number.

use yaml_rust2::Event;
use yaml_rust2::parser::{EventReceiver, Parser};

#[derive(Clone, Debug, PartialEq)]
pub enum Value {
    Text(String),
    List(Vec<Value>),
    Map(Vec<(String, Value)>),
}

/// Entries of a list that a change may ask for.
const LONGEST: usize = 1000;
static NOTHING: Value = Value::Text(String::new());

impl Value {
    pub fn nothing() -> &'static Self {
        &NOTHING
    }

    /// An entry of a map, or an empty text.
    pub fn get(&self, key: &str) -> &Value {
        let Value::Map(entries) = self else { return &NOTHING };
        entries.iter().find(|(name, _)| name == key).map_or(&NOTHING, |(_, value)| value)
    }

    pub fn has(&self, key: &str) -> bool {
        matches!(self, Value::Map(entries) if entries.iter().any(|(name, _)| name == key))
    }

    /// Changes what a path such as `curve.m_Curve.Array.data[1].value` leads to.
    pub fn set(&mut self, path: &str, value: Value) {
        let (key, rest) = path.split_once('.').unwrap_or((path, ""));
        let next = match self {
            Value::Map(entries) => {
                if !entries.iter().any(|(name, _)| name == key) {
                    entries.push((key.to_owned(), Value::Map(Vec::new())));
                }
                entries.iter_mut().find(|(name, _)| name == key).map(|(_, value)| value)
            }
            Value::List(list) if key == "Array" => {
                if let Some(size) = rest.strip_prefix("size").and_then(|_| value.number()) {
                    list.resize((size as usize).min(LONGEST), Value::Map(Vec::new()));
                    return;
                }
                let Some((index, rest)) = rest.strip_prefix("data[").and_then(|rest| rest.split_once(']')) else { return };
                let item = index.parse().ok().and_then(|index: usize| list.get_mut(index));
                return match (item, rest.strip_prefix('.')) {
                    (Some(item), Some(rest)) => item.set(rest, value),
                    (Some(item), None) => *item = value,
                    _ => {}
                };
            }
            _ => None,
        };
        match next {
            Some(next) if rest.is_empty() => *next = value,
            Some(next) => next.set(rest, value),
            None => {}
        }
    }

    pub fn text(&self) -> &str {
        if let Value::Text(text) = self { text } else { "" }
    }

    pub fn number(&self) -> Option<f64> {
        self.text().parse().ok()
    }

    pub fn list(&self) -> &[Value] {
        if let Value::List(list) = self { list } else { &[] }
    }

    pub fn entries(&self) -> &[(String, Value)] {
        if let Value::Map(entries) = self { entries } else { &[] }
    }

    /// The number of the object that a reference names, and 0 for none.
    pub fn id(&self) -> i64 {
        self.get("fileID").text().parse().unwrap_or_default()
    }

    /// The file that a reference names. Empty for the same file.
    pub fn guid(&self) -> &str {
        self.get("guid").text()
    }
}

pub struct Object {
    /// Unity's number for the kind of the object.
    pub class: u32,
    pub id: i64,
    pub body: Value,
}

pub fn objects(text: &str) -> Vec<Object> {
    let mut objects = Vec::new();
    // Every object starts with a line such as `--- !u!4 &123 stripped`, which is not quite YAML.
    for part in text.split("\n--- !u!").skip(1) {
        let (head, body) = part.split_once('\n').unwrap_or((part, ""));
        let mut words = head.split_whitespace();
        let class = words.next().and_then(|class| class.parse().ok());
        let id = words.next().and_then(|id| id.strip_prefix('&')?.parse().ok());
        if let (Some(class), Some(id), Some(Value::Map(mut entries))) = (class, id, parse(body)) {
            // The body has one entry, named like the class.
            let body = if entries.len() == 1 { entries.remove(0).1 } else { Value::Map(entries) };
            objects.push(Object { class, id, body });
        }
    }
    objects
}

pub fn parse(text: &str) -> Option<Value> {
    let mut builder = Builder::default();
    Parser::new_from_str(text).load(&mut builder, false).ok()?;
    builder.done
}

/// Puts values together out of the parser's events. All that is not a list or a map stays text: a bone may be named `1` or `No`.
#[derive(Default)]
struct Builder {
    open: Vec<(Value, Option<String>)>,
    done: Option<Value>,
}

impl Builder {
    fn put(&mut self, value: Value) {
        match self.open.last_mut() {
            Some((Value::List(list), _)) => list.push(value),
            Some((Value::Map(entries), key)) => match key.take() {
                Some(name) => entries.push((name, value)),
                None => *key = Some(value.text().to_owned()),
            },
            _ => self.done = Some(value),
        }
    }
}

impl EventReceiver for Builder {
    fn on_event(&mut self, event: Event) {
        match event {
            Event::Scalar(text, ..) => self.put(Value::Text(text)),
            Event::SequenceStart(..) => self.open.push((Value::List(Vec::new()), None)),
            Event::MappingStart(..) => self.open.push((Value::Map(Vec::new()), None)),
            Event::SequenceEnd | Event::MappingEnd => {
                if let Some((value, _)) = self.open.pop() {
                    self.put(value);
                }
            }
            _ => {}
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_what_unity_writes() {
        let text = "%YAML 1.1\n%TAG !u! tag:unity3d.com,2011:\n--- !u!4 &-12 stripped\nTransform:\n  m_Name: 01\n  \
            m_Father: {fileID: -8679921383154817045, guid: b4c6544d9eb780144bf7712d21ec2dbf,\n    type: 3}\n  m_Children:\n  \
            - {fileID: 5}\n  - {fileID: 6}\n  m_Empty: \n  m_Last: []\n--- !u!1 &7\nGameObject:\n  m_IsActive: 0\n";
        let objects = objects(text);
        assert_eq!(objects.iter().map(|object| (object.class, object.id)).collect::<Vec<_>>(), [(4, -12), (1, 7)]);
        let body = &objects[0].body;
        assert_eq!(body.get("m_Name").text(), "01");
        assert_eq!(body.get("m_Father").id(), -8679921383154817045);
        assert_eq!(body.get("m_Father").guid(), "b4c6544d9eb780144bf7712d21ec2dbf");
        assert_eq!(body.get("m_Children").list().iter().map(Value::id).collect::<Vec<_>>(), [5, 6]);
        assert!(body.has("m_Empty") && body.get("m_Last").list().is_empty());

        let mut body = body.clone();
        body.set("m_Children.Array.size", Value::Text("3".into()));
        body.set("m_Children.Array.data[2]", Value::Text("new".into()));
        body.set("m_Children.Array.data[1].fileID", Value::Text("7".into()));
        body.set("m_Offset.x", Value::Text("0.5".into()));
        assert_eq!(body.get("m_Children").list().iter().map(Value::id).collect::<Vec<_>>(), [5, 7, 0]);
        assert_eq!((body.get("m_Children").list()[2].text(), body.get("m_Offset").get("x").number()), ("new", Some(0.5)));
    }
}
