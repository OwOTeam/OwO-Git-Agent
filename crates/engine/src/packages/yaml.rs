//! Reads YAML for pnpm, Yarn and Dart: names with values, lists and texts.
//!
//! The library finds the parts one after the other. What is made of them is
//! decided here, because these files cannot be trusted. YAML has things that
//! turn a small file into a huge one, and no package manager writes them: a
//! value that stands for another one (`&a` and `*a`), and short forms for long
//! names (`%TAG`). They are refused, and so are values that are too deep or too
//! many. The library itself gets its letters one by one, so that it cannot go
//! on for longer than the budget allows either.

use std::cell::Cell;
use std::str::Chars;

use owo_git_domain::packages::{Budget, Text, Trouble};
use saphyr_parser::{Event, Parser, ScalarStyle};

use super::{Paper, not_over, too_large, unreadable};

/// Ends of lines, commas and brackets. YAML also takes a single `\r` as the end
/// of a line.
pub(super) const MARKS: &[u8] = b"\n\r,[]{}";
/// Between two marks there are about two values in real files. Counted are
/// names, texts, lists and maps.
const VALUES_FOR_MARK: usize = 3;

/// How deep values can be inside each other. Real files have about seven.
const DEEPEST: usize = 40;
/// Steps for every value. Later, its name is compared with the few that a kind
/// of file has, so this pays for all of these comparisons at once.
const STEPS_FOR_VALUE: usize = 20;
/// Letters that the library may read before it finds a value, until each of the
/// next ones counts more. Until then it keeps everything it read, and goes
/// through it again. Real values have a few hundred letters at most.
const FAR: usize = 256;

const NOTHING: &Yaml = &Yaml::Nothing;

#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) enum Yaml {
    /// `name:` without a value.
    Nothing,
    /// Numbers and `true` as well, as they are written.
    Text(Text),
    List(Vec<Yaml>),
    /// In the order of the file.
    Map(Vec<(Text, Yaml)>),
}

impl Yaml {
    /// Whether it is this text.
    pub fn is(&self, text: &str) -> bool {
        self.text().is_some_and(|own| *own == text)
    }

    /// `Nothing` if there is no such name.
    pub fn get(&self, name: &str) -> &Yaml {
        let entry = self.entries().iter().find(|(known, _)| known == name);
        entry.map_or(NOTHING, |(_, value)| value)
    }

    pub fn entries(&self) -> &[(Text, Yaml)] {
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

    pub fn text(&self) -> Option<&Text> {
        match self {
            Yaml::Text(text) => Some(text),
            _ => None,
        }
    }

    /// All texts of a list.
    pub fn texts(&self) -> impl Iterator<Item = &Text> {
        self.items().iter().filter_map(Yaml::text)
    }
}

/// All documents of a file. A line with `---` stands between them. `marks` is how
/// many of them the largest file of this kind may have.
pub(super) fn read(
    paper: &Paper,
    text: &str,
    marks: usize,
    budget: &Budget,
) -> Result<Vec<Yaml>, Trouble> {
    let documents = parse(text, marks * VALUES_FOR_MARK, budget);
    // Comes first, as a file that ends too early looks like a damaged one.
    not_over(&paper.path, budget)?;
    documents.map_err(|wrong| match wrong {
        Wrong::Line(line) => unreadable(&paper.path, line),
        Wrong::TooMany => too_large(&paper.path),
    })
}

/// The letters of a file on their way to the library. It has no limits of its
/// own, so this ends the text when the budget is used up.
struct Letters<'a> {
    rest: Chars<'a>,
    /// Letters since the last value.
    ahead: &'a Cell<usize>,
    budget: &'a Budget,
}

impl Iterator for Letters<'_> {
    type Item = char;

    fn next(&mut self) -> Option<char> {
        let ahead = self.ahead.get();
        self.ahead.set(ahead + 1);
        let is_paid = self.budget.spend(1 + ahead / FAR);
        self.rest.next().filter(|_| is_paid)
    }
}

/// Why a text cannot be used.
#[derive(Debug, PartialEq, Eq)]
enum Wrong {
    Line(usize),
    TooMany,
}

fn parse(text: &str, most: usize, budget: &Budget) -> Result<Vec<Yaml>, Wrong> {
    let starts_order = |line: &str| line.split('\r').any(|line| line.starts_with('%'));
    if let Some(at) = text.split('\n').position(starts_order) {
        return Err(Wrong::Line(at + 1));
    }
    let ahead = Cell::new(0);
    let letters = Letters {
        rest: text.chars(),
        ahead: &ahead,
        budget,
    };
    let mut documents = Vec::new();
    let mut values = 0;
    // Lists and maps that go on, the outer ones first.
    let mut open: Vec<Open> = Vec::new();
    for event in Parser::new_from_iter(letters) {
        ahead.set(0);
        let (event, span) = event.map_err(|error| Wrong::Line(error.marker().line()))?;
        let wrong = Wrong::Line(span.start.line());
        // What the library takes for a value counts, and no guess about signs.
        if let Event::Scalar(_, _, anchor, _)
        | Event::SequenceStart(anchor, _)
        | Event::MappingStart(anchor, _) = &event
        {
            values += 1;
            budget.spend(STEPS_FOR_VALUE);
            budget.keeps(size_of::<Yaml>());
            // Others could stand for this one.
            if *anchor > 0 {
                return Err(wrong);
            }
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
                    Yaml::Text(budget.whole(&text))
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
    Map(Vec<(Text, Yaml)>, Option<Text>),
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
