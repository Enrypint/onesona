//! Adds one line to a text file of a game and takes it out again. Everything else in the file stays byte for byte.

use crate::game::Line;

/// A text of any encoding, with one letter for each byte. Players write comments in the encoding of their country.
pub fn letters(bytes: &[u8]) -> String {
    bytes.iter().copied().map(char::from).collect()
}

/// The bytes that [`letters`] read.
pub fn bytes(text: &str) -> Vec<u8> {
    text.chars().map(|letter| letter as u8).collect()
}

impl Line {
    /// The file with the line and all of `with` in it, or None when there is no place for them.
    pub fn add_to(&self, text: &str) -> Option<String> {
        // Further down it would be of no use, and nobody needs it twice.
        let text = without(text, &self.text);
        let (before, after) = text.split_at(self.place(&text)?);
        let end = if before.ends_with("\r\n") { "\r\n" } else { "\n" };
        // The new lines get the indentation of the one that they push down.
        let next = after.lines().find(|line| !line.trim().is_empty()).unwrap_or_default();
        let indent = &next[..next.len() - next.trim_start().len()];
        let new: String = self.with.iter().chain([&self.text]).map(|line| format!("{indent}{line}{end}")).collect();
        Some([before, &new, after].concat())
    }

    /// Where new lines go.
    fn place(&self, text: &str) -> Option<usize> {
        let mark = self.first_in.as_ref().or(self.below.as_ref())?;
        let mut lines = lines(text);
        let mut found = lines.find(|(_, line)| alike(line.trim_end().trim_end_matches('{'), mark))?;
        if self.first_in.is_some() && !found.1.contains('{') {
            found = lines.find(|(_, line)| !line.trim().is_empty()).filter(|(_, line)| line.trim_start().starts_with('{'))?;
        }
        Some(found.0 + found.1.len())
    }

    pub fn is_in(&self, text: &str) -> bool {
        let Some(block) = &self.first_in else { return lines(text).any(|(_, line)| alike(line, &self.text)) };
        let inner = lines(text).skip_while(|(_, line)| !alike(line.trim_end().trim_end_matches('{'), block)).skip(1);
        let is_same_kind =
            |line: &str| words(line).next().zip(words(&self.text).next()).is_some_and(|(a, b)| a.eq_ignore_ascii_case(b));
        inner.map(|(_, line)| line).find(|line| is_same_kind(line)).is_some_and(|line| alike(line, &self.text))
    }

    /// Those of `with` that the file does not have.
    pub fn lacks(&self, text: &str) -> Vec<String> {
        self.with.iter().filter(|other| !lines(text).any(|(_, line)| alike(line, other))).cloned().collect()
    }

    pub fn take_from(&self, text: &str) -> String {
        self.with.iter().chain([&self.text]).fold(text.to_owned(), |text, line| without(&text, line))
    }
}

fn without(text: &str, gone: &str) -> String {
    match lines(text).find(|(_, line)| alike(line, gone)) {
        Some((start, line)) => [&text[..start], &text[start + line.len()..]].concat(),
        None => text.to_owned(),
    }
}

/// Every line with where it starts and with its end.
fn lines(text: &str) -> impl Iterator<Item = (usize, &str)> {
    text.split_inclusive('\n').scan(0, |at, line| {
        let start = *at;
        *at += line.len();
        Some((start, line))
    })
}

fn words(line: &str) -> impl Iterator<Item = &str> {
    line.split_whitespace().take_while(|word| !word.starts_with("//")).map(|word| word.trim_matches(['"', ',']))
}

/// Whether two lines have the same words. Other programs align them differently, leave out quotes or the last comma, and add
/// comments.
fn alike(a: &str, b: &str) -> bool {
    words(a).map(str::to_lowercase).eq(words(b).map(str::to_lowercase))
}

#[cfg(test)]
mod tests {
    use super::{Line, bytes, letters};

    #[test]
    fn adds_a_line_below_and_keeps_line_ends() {
        let line = Line { text: "\"-agentlib:zbNative\",".into(), below: Some("\"vmArgs\": [".into()), ..Line::default() };
        let text = "{\r\n\t\"vmArgs\": [\r\n\t\t\"-Xmx3072m\"\r\n\t],\r\n\t\"windows\": { \"vmArgs\": [ ] }\r\n}\r\n";
        let changed = line.add_to(text).unwrap();
        assert_eq!(changed, text.replacen("[\r\n", "[\r\n\t\t\"-agentlib:zbNative\",\r\n", 1));
        assert!(line.is_in(&changed) && !line.is_in(text));
        assert_eq!(line.take_from(&changed), text);
        assert_eq!(line.add_to("{}"), None);
    }

    fn search_path() -> Line {
        let with = ["Mod citadel", "Write citadel"].map(str::to_owned).into();
        Line { text: "Game citadel/onesona".into(), first_in: Some("SearchPaths".into()), with, ..Line::default() }
    }

    #[test]
    fn puts_a_line_first_in_its_block() {
        let line = search_path();
        let text = "game \"citadel\"\r\nSearchPaths\r\n{\r\n\t// Mounted first.\r\n\tGame_Language\tcitadel_*\r\n\tGame\tcitadel\r\n}\r\n";
        assert_eq!(line.lacks(text), line.with);
        let changed = line.add_to(text).unwrap();
        assert_eq!(changed, text.replace("{\r\n", "{\r\n\tMod citadel\r\n\tWrite citadel\r\n\tGame citadel/onesona\r\n"));
        assert!(line.is_in(&changed) && !line.is_in(text));
        assert_eq!(line.take_from(&changed), text);
        assert!(line.is_in(&changed.replace("Game citadel/onesona", "\"Game\"\t\"citadel/onesona\" // avatars")));
        // The name of the block and its brace can share a line.
        assert!(line.add_to("SearchPaths {\n\tGame citadel\n}").unwrap().starts_with("SearchPaths {\n\tMod citadel\n"));
        assert_eq!(line.add_to("SearchPaths\nGame citadel"), None);
    }

    #[test]
    fn moves_a_line_up_when_another_mod_came_before_it() {
        let line = search_path();
        let text = "SearchPaths\n{\n\tMod citadel\n\tGame citadel/addons\n\tGame citadel/onesona\n\tGame citadel\n}";
        assert!(!line.is_in(text));
        assert_eq!(line.lacks(text), ["Write citadel"]);
        let changed = Line { with: Vec::new(), ..line }.add_to(text).unwrap();
        assert_eq!(changed, "SearchPaths\n{\n\tGame citadel/onesona\n\tMod citadel\n\tGame citadel/addons\n\tGame citadel\n}");
    }

    #[test]
    fn keeps_letters_of_every_encoding() {
        let text = b"// \xcc\xee\xe4\xfb\nSearchPaths\n{\n\tGame citadel\n}\n";
        let changed = bytes(&search_path().add_to(&letters(text)).unwrap());
        assert!(changed.starts_with(b"// \xcc\xee\xe4\xfb\nSearchPaths\n{\n\tMod citadel\n"));
    }
}
