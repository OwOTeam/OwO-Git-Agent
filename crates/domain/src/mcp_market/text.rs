//! Words of strangers, made harmless before anybody reads them.

use crate::hidden::is_hidden;

/// On one line, without letters that nobody can see, and no longer than
/// `most`. Says whether something of it is missing.
pub fn plain(text: &str, most: usize) -> (String, bool) {
    let visible =
        |letter: &char| !is_hidden(*letter) && (!letter.is_control() || letter.is_whitespace());
    // Nobody has to read megabytes to find the first words.
    let start: String = text.chars().take(most * 8).filter(visible).collect();
    let words = start.split_whitespace().collect::<Vec<_>>().join(" ");
    let cut = words.chars().count() > most || text.chars().nth(most * 8).is_some();
    if !cut {
        return (words, false);
    }
    let short: String = words.chars().take(most).collect();
    (format!("{} …", short.trim_end()), true)
}

/// Whether a text can stand in a command, a header or a variable as it is.
pub(super) fn is_plain(text: &str) -> bool {
    !text.chars().any(|c| c.is_control() || is_hidden(c))
}
