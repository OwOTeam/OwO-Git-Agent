//! Reads YAML for pnpm, Yarn and Dart: names with values, lists and texts.
//!
//! The library finds the parts one after the other. What is made of them is
//! decided here, because these files cannot be trusted: a value that stands for
//! another one (`*a`) is refused, as a small file could then become a huge one,
//! and so are values that are too deep or too many.

use owo_git_domain::packages::Trouble;
use saphyr_parser::{Event, Parser, ScalarStyle};

use super::{Paper, too_large, unreadable};

/// Ends of lines and commas. YAML also takes a single `\r` as the end of a line.
pub(super) const MARKS: &[u8] = b"\n\r,";
/// Between two marks there are about two values in real files. Counted are
/// names, texts, lists and maps.
const VALUES_FOR_MARK: usize = 3;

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

/// All documents of a file. A line with `---` stands between them. `marks` is how
/// many of them the largest file of this kind may have.
pub(super) fn read(paper: &Paper, text: &str, marks: usize) -> Result<Vec<Yaml>, Trouble> {
    parse(text, marks * VALUES_FOR_MARK).map_err(|wrong| match wrong {
        Wrong::Line(line) => unreadable(&paper.path, line),
        Wrong::TooMany => too_large(&paper.path),
    })
}

/// Why a text cannot be used.
#[derive(Debug, PartialEq, Eq)]
enum Wrong {
    Line(usize),
    TooMany,
}

fn parse(text: &str, most: usize) -> Result<Vec<Yaml>, Wrong> {
    let mut documents = Vec::new();
    let mut values = 0;
    // Lists and maps that go on, the outer ones first.
    let mut open: Vec<Open> = Vec::new();
    for event in Parser::new_from_str(text) {
        let (event, span) = event.map_err(|error| Wrong::Line(error.marker().line()))?;
        let wrong = Wrong::Line(span.start.line());
        // What the library takes for a value counts, and no guess about signs.
        if let Event::Scalar(..) | Event::SequenceStart(..) | Event::MappingStart(..) = &event {
            values += 1;
        }
        if values > most {
            return Err(Wrong::TooMany);
        }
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
                return Err(wrong);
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
                None => return Err(wrong),
            },
            Event::Alias(_) => return Err(wrong),
            // Where the file and its documents begin and end.
            _ => continue,
        };
        match open.last_mut() {
            Some(outer) => outer.add(value).ok_or(wrong)?,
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
