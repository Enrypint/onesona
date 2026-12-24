//! Adds one line to a text file of a game and takes it out again. Everything else in the file stays byte for byte.

use crate::game::Line;

impl Line {
    /// The file with the line in it, or None when there is no place for it.
    pub fn add_to(&self, text: &str) -> Option<String> {
        let mark = self.above.as_deref().or(self.below.as_deref())?;
        let start = lines(text).find(|(_, line)| alike(line, mark))?;
        let place = if self.above.is_some() { start.0 } else { start.0 + start.1.len() };
        let (before, after) = text.split_at(place);
        let end = if start.1.ends_with("\r\n") { "\r\n" } else { "\n" };
        // The line gets the indentation of the one that it pushes down.
        let next = after.split_inclusive('\n').next().unwrap_or_default();
        let indent = &next[..next.len() - next.trim_start_matches([' ', '\t']).len()];
        Some(format!("{before}{indent}{}{end}{after}", self.text))
    }

    pub fn is_in(&self, text: &str) -> bool {
        lines(text).any(|(_, line)| alike(line, &self.text))
    }

    pub fn take_from(&self, text: &str) -> String {
        match lines(text).find(|(_, line)| alike(line, &self.text)) {
            Some((start, line)) => [&text[..start], &text[start + line.len()..]].concat(),
            None => text.to_owned(),
        }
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

/// Whether two lines have the same words. Other programs align them differently and leave out quotes or the last comma.
fn alike(a: &str, b: &str) -> bool {
    let words = |line: &'_ str| line.split_whitespace().map(|word| word.trim_matches(['"', ',']).to_owned()).collect::<Vec<_>>();
    words(a) == words(b)
}

#[cfg(test)]
mod tests {
    use super::Line;

    #[test]
    fn adds_a_line_below_and_keeps_line_ends() {
        let line = Line {
            file: String::new(),
            text: "\"-agentlib:zbNative\",".into(),
            above: None,
            below: Some("\"vmArgs\": [".into()),
        };
        let text = "{\r\n\t\"vmArgs\": [\r\n\t\t\"-Xmx3072m\"\r\n\t],\r\n\t\"windows\": { \"vmArgs\": [ ] }\r\n}\r\n";
        let changed = line.add_to(text).unwrap();
        assert_eq!(changed, text.replacen("[\r\n", "[\r\n\t\t\"-agentlib:zbNative\",\r\n", 1));
        assert!(line.is_in(&changed) && !line.is_in(text));
        assert_eq!(line.take_from(&changed), text);
        assert_eq!(line.add_to("{}"), None);
    }

    #[test]
    fn adds_a_line_above() {
        let line =
            Line { file: String::new(), text: "Game citadel/addons".into(), above: Some("Game citadel".into()), below: None };
        let text = "SearchPaths\n{\n\t\tGame_Language\tcitadel_*\n\t\tGame\t\t\tcitadel\n}";
        let changed = line.add_to(text).unwrap();
        assert_eq!(changed, "SearchPaths\n{\n\t\tGame_Language\tcitadel_*\n\t\tGame citadel/addons\n\t\tGame\t\t\tcitadel\n}");
        // The game's own tools write it with tabs.
        assert!(line.is_in("\t\"Game\"\t\t\tcitadel/addons\n"));
        assert_eq!(line.take_from(&changed), text);
    }
}
