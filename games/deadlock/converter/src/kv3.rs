//! Reads a model in Valve's KeyValues3 text and changes it in place, so that everything else stays byte for byte.

use std::ops::Range;

use anyhow::{Context, Result, bail};

/// A value and where it is in the text.
pub struct Node {
    pub span: Range<usize>,
    value: Value,
}

enum Value {
    Object(Vec<(String, Node)>),
    Array(Vec<Node>),
    Text(String),
}

pub struct Document {
    text: String,
    /// The node that everything else hangs on.
    pub root: Node,
}

impl Document {
    pub fn parse(text: String) -> Result<Self> {
        let Value::Object(entries) = Node::parse(&text)?.value else { bail!("this is not a model") };
        let (_, root) = entries.into_iter().find(|(name, _)| name == "rootNode").context("this is not a model")?;
        Ok(Self { text, root })
    }

    /// The text with some places replaced. An empty place inserts.
    pub fn edited(&self, mut edits: Vec<(Range<usize>, String)>) -> String {
        edits.sort_by_key(|(place, _)| place.start);
        let mut text = String::new();
        let mut at = 0;
        for (place, new) in edits {
            text += &self.text[at..place.start];
            text += &new;
            at = place.end;
        }
        text + &self.text[at..]
    }
}

impl Node {
    pub fn parse(text: &str) -> Result<Self> {
        let start = text.find("-->").context("this is not a KeyValues3 text")? + 3;
        let mut parser = Parser { text, at: start };
        parser.value().with_context(|| format!("line {}", text[..parser.at].lines().count()))
    }

    pub fn entries(&self) -> &[(String, Node)] {
        if let Value::Object(entries) = &self.value { entries } else { &[] }
    }

    pub fn get(&self, key: &str) -> Option<&Node> {
        self.entries().iter().find(|(name, _)| name == key).map(|(_, node)| node)
    }

    pub fn text(&self) -> Option<&str> {
        if let Value::Text(text) = &self.value { Some(text) } else { None }
    }

    /// The text behind a key, or nothing.
    pub fn string(&self, key: &str) -> &str {
        self.get(key).and_then(Node::text).unwrap_or_default()
    }

    /// The items of a list behind a key, or nothing.
    pub fn list(&self, key: &str) -> &[Node] {
        if let Some(Node { value: Value::Array(items), .. }) = self.get(key) { items } else { &[] }
    }

    pub fn children(&self) -> &[Node] {
        self.list("children")
    }

    pub fn numbers<const N: usize>(&self, key: &str) -> Option<[f32; N]> {
        let numbers: Vec<f32> = self.list(key).iter().filter_map(|item| item.text()?.parse().ok()).collect();
        numbers.try_into().ok()
    }

    /// Every object of a class below this one, in order.
    pub fn of_class<'a>(&'a self, class: &'a str) -> impl Iterator<Item = &'a Node> {
        let mut pending = vec![self];
        std::iter::from_fn(move || {
            loop {
                let node = pending.pop()?;
                pending.extend(node.children().iter().rev());
                if node.string("_class") == class {
                    return Some(node);
                }
            }
        })
    }

    /// Where a new last item goes.
    pub fn end(&self) -> Range<usize> {
        self.span.end - 1..self.span.end - 1
    }
}

struct Parser<'a> {
    text: &'a str,
    at: usize,
}

impl Parser<'_> {
    fn peek(&mut self) -> Result<u8> {
        let rest = &self.text.as_bytes()[self.at..];
        self.at += rest.iter().take_while(|c| c.is_ascii_whitespace() || **c == b',').count();
        self.text.as_bytes().get(self.at).copied().context("the text ends too early")
    }

    fn value(&mut self) -> Result<Node> {
        let first = self.peek()?;
        let start = self.at;
        let value = match first {
            b'{' => {
                self.at += 1;
                let mut entries = Vec::new();
                while self.peek()? != b'}' {
                    let key = self.word()?;
                    if self.peek()? != b'=' {
                        bail!("`{key}` has no value");
                    }
                    self.at += 1;
                    entries.push((key, self.value()?));
                }
                self.at += 1;
                Value::Object(entries)
            }
            b'[' => {
                self.at += 1;
                let mut items = Vec::new();
                while self.peek()? != b']' {
                    items.push(self.value()?);
                }
                self.at += 1;
                Value::Array(items)
            }
            _ => Value::Text(self.word()?),
        };
        Ok(Node { span: start..self.at, value })
    }

    /// A quoted text, a bare word, or a word with a quoted text such as `resource:"a.vmdl"`.
    fn word(&mut self) -> Result<String> {
        self.peek()?;
        let mut word = String::new();
        let mut is_quoted = false;
        let mut letters = self.text[self.at..].char_indices();
        while let Some((offset, letter)) = letters.next() {
            match letter {
                '"' if is_quoted => {
                    self.at += offset + 1;
                    return Ok(word);
                }
                '"' => is_quoted = true,
                '\\' if is_quoted => word.extend(letters.next().map(|(_, letter)| letter)),
                _ if !is_quoted && (letter.is_whitespace() || ",=[]{}".contains(letter)) => {
                    if offset == 0 {
                        bail!("`{letter}` is out of place");
                    }
                    self.at += offset;
                    return Ok(word);
                }
                _ => word.push(letter),
            }
        }
        bail!("the text ends too early")
    }
}

#[cfg(test)]
mod tests {
    use super::Document;

    const TEXT: &str = r#"<!-- kv3 -->
{
	rootNode = { children =
	[
		{ _class = "Bone" name = "a \"b\"" origin = [ 1.0, -2.5, 3 ] },
		{ _class = "List" children = [ { _class = "Bone" file = resource:"x.vmdl" }, ] },
	] }
}"#;

    #[test]
    fn reads_and_edits_in_place() {
        let document = Document::parse(TEXT.into()).unwrap();
        let bones: Vec<_> = document.root.of_class("Bone").collect();
        assert_eq!(bones[0].string("name"), "a \"b\"");
        assert_eq!(bones[0].numbers("origin"), Some([1.0, -2.5, 3.0]));
        assert_eq!(bones[1].string("file"), "resource:x.vmdl");
        assert_eq!(document.edited(Vec::new()), TEXT);
        let edits = vec![
            (bones[1].get("file").unwrap().span.clone(), "\"y\"".into()),
            (bones[0].span.start..bones[0].span.start, "+".into()),
        ];
        let edited =
            TEXT.replace("{ _class = \"Bone\" name", "+{ _class = \"Bone\" name").replace("resource:\"x.vmdl\"", "\"y\"");
        assert_eq!(document.edited(edits), edited);
    }
}
