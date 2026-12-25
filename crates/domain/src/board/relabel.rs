//! Writes labels into the marks of a title, for a line in a file of the user.
//! Everything else in the line stays as they wrote it.

use super::labels::{weigh, write};
use super::title::{self, MAX_MARK, Part, bracket, parts};

/// The same title with exactly these labels: `[WIP-api] Search` and `docs`
/// give `[WIP-docs] Search`.
pub fn relabel(title: &str, labels: &[String]) -> String {
    let mut words: Vec<String> = Vec::new();
    let mut old: Vec<&str> = Vec::new();
    let mut name = title.trim();
    while let Some((mark, rest)) = bracket(name) {
        for part in parts(mark) {
            match part {
                Part::State(text, _) | Part::Weight(text) => words.push(text.to_owned()),
                Part::Label(text) => old.push(text),
            }
        }
        name = rest;
    }
    for label in labels {
        // A long one is shown shorter than it is, so the words of the user stay.
        let written = |text: &&&str| {
            let (weight, name) = weigh(text);
            write(weight, name) == *label
        };
        let known = old.iter().find(written);
        words.push(known.map_or_else(|| label.clone(), |text| (*text).to_owned()));
    }
    let together = write_marks(&words, MAX_MARK, name);
    if title::read(&together).labels == labels {
        return together;
    }
    // `on` and `hold` are two labels, but `[on-hold]` is a state.
    write_marks(&words, 0, name)
}

/// Longer brackets than `most` are not read as a mark.
fn write_marks(words: &[String], most: usize, name: &str) -> String {
    let mut marks: Vec<String> = Vec::new();
    for word in words {
        match marks.last_mut() {
            Some(mark) if mark.chars().count() + 1 + word.chars().count() <= most => {
                mark.push('-');
                mark.push_str(word);
            }
            _ => marks.push(word.clone()),
        }
    }
    if marks.is_empty() {
        return name.to_owned();
    }
    let marks: String = marks.iter().map(|mark| format!("[{mark}]")).collect();
    format!("{marks} {name}")
}

#[cfg(test)]
mod tests {
    use super::super::shorten;
    use super::super::title::LABEL_CHARS;
    use super::*;

    fn list(labels: &str) -> Vec<String> {
        labels.split_whitespace().map(str::to_owned).collect()
    }

    #[test]
    fn only_the_labels_change() {
        for (title, labels, expected) in [
            ("Search", "api", "[api] Search"),
            ("[WIP-api] Search", "docs", "[WIP-docs] Search"),
            ("[WIP-api] Search", "", "[WIP] Search"),
            ("[api] Search", "", "Search"),
            ("【on-hold】【api】查找", "", "[on-hold] 查找"),
            // Two labels that would be a state together.
            ("[x] Pay", "on hold", "[on][hold] Pay"),
            ("[!!review][!!!] Pay", "!api b", "[!!review-!!!-!api-b] Pay"),
            ("[WIP P1] **Pay**: now", "P1 !x", "[WIP-P1-!x] **Pay**: now"),
            ("[API] a [b](c)", "API", "[API] a [b](c)"),
        ] {
            assert_eq!(relabel(title, &list(labels)), expected, "{title}");
        }
    }

    #[test]
    fn what_was_written_is_read_again() {
        let long = "a".repeat(LABEL_CHARS);
        let labels = [&long, "!!b", "c d", &long.replace('a', "e")].map(str::to_owned);
        for title in ["Search", "[needs-review-old] Search", "[!!!] Search"] {
            let (before, new) = (title::read(title), relabel(title, &labels));
            let after = title::read(&new);
            assert_eq!(after.labels, labels, "{new}");
            assert_eq!((after.state, after.weight), (before.state, before.weight));
            assert_eq!(after.name, before.name);
        }
    }

    #[test]
    fn a_long_label_keeps_all_of_its_words() {
        let title = "[a label with far too many words] Search";
        let shown = title::read(title).labels;
        assert_eq!(
            shown[0],
            shorten("a label with far too many words", LABEL_CHARS)
        );
        assert_eq!(relabel(title, &shown), title);
    }
}
