//! Lines of a file as the user saw them. Whatever writes into a file of the
//! project goes by this and not by the id of a card: after a change elsewhere,
//! the id can belong to another line with the same words.

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use super::paper::{heading, read, tick_box};
use super::plain::unbracketed;
use super::relabel::relabel;
use super::shelf::Candidate;
use super::{Card, Finding, title};
use crate::diff::fingerprint;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SeenLine {
    pub path: String,
    /// Stands for the whole file, see [`stamp`].
    pub file: String,
    /// Counted from one.
    pub line: usize,
    pub text: String,
    /// No other line of the file had the same words, whatever its marks were.
    pub alone: bool,
}

/// Another one if anything in the file changes.
pub fn stamp(text: &str) -> String {
    fingerprint(text.as_bytes())
}

/// What a line says without its box and its marks.
fn words(line: &str) -> String {
    let start = line.trim_start_matches('\u{feff}').trim_start();
    let words = tick_box(start).map_or(start.trim_start_matches('#'), |(_, words)| words);
    unbracketed(title::read(words.trim()).name)
}

/// The lines with these numbers, which count from one.
pub(super) fn seen_lines(path: &str, text: &str, numbers: &[usize]) -> Vec<SeenLine> {
    let file = stamp(text);
    let lines: Vec<&str> = text.lines().collect();
    let mut count: BTreeMap<String, usize> = BTreeMap::new();
    for line in &lines {
        *count.entry(words(line)).or_default() += 1;
    }
    let seen = |line: &usize| {
        let text = *lines.get(line.checked_sub(1)?)?;
        Some(SeenLine {
            path: path.to_owned(),
            file: file.clone(),
            line: *line,
            text: text.to_owned(),
            alone: count.get(&words(text)) == Some(&1),
        })
    };
    numbers.iter().filter_map(seen).collect()
}

impl SeenLine {
    /// Where it is in the file now. `None` if that is not certain.
    ///
    /// The same text is not enough: of `[WIP] Tests` and `Tests`, the first one
    /// can be ticked while the second one gets the mark.
    pub fn find_in(&self, text: &str) -> Option<usize> {
        if self.file == stamp(text) {
            let line = text.lines().nth(self.line.checked_sub(1)?)?;
            return (line == self.text).then_some(self.line);
        }
        let own = words(&self.text);
        let lines = text.lines().enumerate();
        let mut same = lines.filter(|(_, line)| words(line) == own);
        let (index, line) = same.next().filter(|_| self.alone)?;
        (line == self.text && same.next().is_none()).then_some(index + 1)
    }

    /// The same line right after this program wrote `new` there. If the file is
    /// another one again, it is found nowhere.
    pub fn written(path: &str, text: &str, line: usize, new: &str) -> Self {
        let seen = seen_lines(path, text, &[line]).pop();
        seen.filter(|seen| seen.text == new)
            .unwrap_or_else(|| SeenLine {
                path: path.to_owned(),
                file: String::new(),
                line,
                text: new.to_owned(),
                alone: false,
            })
    }
}

/// The same line with its box ticked or cleared. `None` if it has none.
pub fn tick(line: &str, ticked: bool) -> Option<String> {
    let start = line.trim_start();
    tick_box(start)?;
    let at = line.len() - start.len() + start.find('[')?;
    let sign = if ticked { 'x' } else { ' ' };
    Some(format!("{}[{sign}]{}", &line[..at], &line[at + 3..]))
}

/// A line with other labels, and what that means for the board.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Labelled {
    pub new: String,
    /// What the file says before the change.
    pub before: Vec<Finding>,
    /// The id that the line has there.
    pub id: String,
    /// All cards of the file that get another id by it, from the old one to the
    /// new one.
    pub moved: BTreeMap<String, String>,
}

/// Writes labels into the line of a card. For a plan, that is its heading.
/// `None` if no card stands for this line.
pub fn labelled(file: &Candidate, text: &str, line: usize, labels: &[String]) -> Option<Labelled> {
    let ids = |text: &str| read(file, text, |_| String::new());
    let before = ids(text);
    let is_it = |finding: &Finding| match finding.file.as_ref().and_then(|file| file.line) {
        Some(own) => own == line,
        None => heading(text).is_some_and(|(own, _)| own == line),
    };
    let finding = before.iter().find(|finding| is_it(finding))?.clone();
    let id = finding.id.clone();
    let mut card = Card::found(finding);
    card.set_labels(labels);
    let old = text.lines().nth(line - 1)?;
    // The words of a box begin behind the box, those of a heading behind `# `.
    let words = match tick_box(old.trim_start()) {
        Some((_, words)) => words,
        None => old.strip_prefix("# ")?,
    };
    let (words, end) = (words.trim(), old.trim_end().len());
    let relabelled = relabel(words, &card.labels);
    let new = format!("{}{relabelled}{}", &old[..end - words.len()], &old[end..]);
    let lines = text.lines().enumerate();
    let lines = lines.map(|(index, other)| if index + 1 == line { &new } else { other });
    let after = lines.collect::<Vec<&str>>().join("\n");
    // Lines with the same words are told apart by their order, so the others
    // can get another id, too.
    let later = ids(&after);
    let moved = before.iter().zip(&later);
    let moved = moved.filter(|(before, after)| before.id != after.id);
    let moved = moved.map(|(before, after)| (before.id.clone(), after.id.clone()));
    let moved = moved.collect();
    Some(Labelled {
        new,
        before,
        id,
        moved,
    })
}

#[cfg(test)]
mod tests;
