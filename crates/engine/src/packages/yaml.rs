//! Reads YAML for pnpm, Yarn and Dart: names with values, lists and texts.
//!
//! The library finds the parts one after the other. What is made of them is
//! decided here, because these files cannot be trusted: a value that stands for
//! another one (`*a`) is refused, as a small file could then become a huge one,
//! and so is one that is too deep. An error is the number of a line.

use saphyr_parser::{Event, Parser, ScalarStyle};

/// How deep values can be inside each other. Real files have about seven.
const DEEPEST: usize = 40;

const NOTHING: &Yaml = &Yaml::Nothing;

#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) enum Yaml {
    /// `name:` without a value.
    Nothing,
    /// Numbers and `true` as well, as they are written.
    Text(String),
    List(Vec<Yaml>),
    /// In the order of the file.
    Map(Vec<(String, Yaml)>),
}

impl Yaml {
    /// `Nothing` if there is no such name.
    pub fn get(&self, name: &str) -> &Yaml {
        let entry = self.entries().iter().find(|(known, _)| known == name);
        entry.map_or(NOTHING, |(_, value)| value)
    }

    pub fn entries(&self) -> &[(String, Yaml)] {
        match self {
            Yaml::Map(entries) => entries,
            _ => &[],
        }
    }

    pub fn items(&self) -> &[Yaml] {
        match self {
            Yaml::List(items) => items,
            _ => &[],
        }
    }

    pub fn text(&self) -> Option<&str> {
        match self {
            Yaml::Text(text) => Some(text),
            _ => None,
        }
    }

    /// All texts of a list.
    pub fn texts(&self) -> Vec<String> {
        let texts = self.items().iter().filter_map(Yaml::text);
        texts.map(str::to_owned).collect()
    }
}

/// All documents of a file. A line with `---` stands between them.
pub(super) fn read(text: &str) -> Result<Vec<Yaml>, usize> {
    let mut documents = Vec::new();
    // Lists and maps that go on, the outer ones first.
    let mut open: Vec<Open> = Vec::new();
    for event in Parser::new_from_str(text) {
        let (event, span) = event.map_err(|error| error.marker().line())?;
        let line = span.start.line();
        let value = match event {
            Event::Scalar(text, style, ..) => {
                let is_name = matches!(open.last(), Some(Open::Map(_, None)));
                let is_plain = style == ScalarStyle::Plain;
                if is_plain && !is_name && matches!(&*text, "" | "~" | "null") {
                    Yaml::Nothing
                } else {
                    Yaml::Text(text.into_owned())
                }
            }
            Event::SequenceStart(..) | Event::MappingStart(..) if open.len() >= DEEPEST => {
                return Err(line);
            }
            Event::SequenceStart(..) => {
                open.push(Open::List(Vec::new()));
                continue;
            }
            Event::MappingStart(..) => {
                open.push(Open::Map(Vec::new(), None));
                continue;
            }
            Event::SequenceEnd | Event::MappingEnd => match open.pop() {
                Some(Open::List(items)) => Yaml::List(items),
                Some(Open::Map(entries, _)) => Yaml::Map(entries),
                None => return Err(line),
            },
            Event::Alias(_) => return Err(line),
            // Where the file and its documents begin and end.
            _ => continue,
        };
        match open.last_mut() {
            Some(outer) => outer.add(value).ok_or(line)?,
            None => documents.push(value),
        }
    }
    Ok(documents)
}

/// Something whose end is still to come.
enum Open {
    List(Vec<Yaml>),
    /// With the name that has no value yet.
    Map(Vec<(String, Yaml)>, Option<String>),
}

impl Open {
    /// `None` if a list or a map is used as a name.
    fn add(&mut self, value: Yaml) -> Option<()> {
        match self {
            Open::List(items) => items.push(value),
            Open::Map(entries, name) => match (name.take(), value) {
                (Some(name), value) => entries.push((name, value)),
                (None, Yaml::Text(text)) => *name = Some(text),
                (None, _) => return None,
            },
        }
        Some(())
    }
}

#[cfg(test)]
mod tests;
