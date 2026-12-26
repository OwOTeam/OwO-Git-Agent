//! How a command is shown to whoever decides about it.

use crate::hidden::revealed;

/// Whoever decides has to see all of it. This only keeps a file of a million
/// letters from getting into the window.
const SHOWN_LETTERS: usize = 100_000;

/// The command the way people type it, for showing it.
pub fn written(args: &[String]) -> String {
    let words = args.iter().map(|word| {
        let plain = |c: char| c.is_alphanumeric() || "-_./:=@~^+,%".contains(c);
        if !word.is_empty() && word.chars().all(plain) {
            word.clone()
        } else {
            format!("'{}'", word.replace('\'', r"'\''"))
        }
    });
    shown(&format!("git {}", words.collect::<Vec<_>>().join(" ")))
}

/// A whole line as somebody has written it, for showing it.
pub fn shown(line: &str) -> String {
    let mut shown: String = line.chars().take(SHOWN_LETTERS).collect();
    if shown.len() < line.len() {
        shown.push_str(" … [cut off]");
    }
    revealed(&shown)
}
