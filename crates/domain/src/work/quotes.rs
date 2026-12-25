//! What somebody said, as far as it is shown: a few lines, without secrets.

use serde::Serialize;

use crate::board::shorten;
use crate::redact::hidden;

/// Enough to know what it is about. Whoever wants more opens the conversation.
const SHOWN: usize = 300;
const QUESTION: usize = 160;
/// Secrets are looked for in this much of a text, because one that is cut in
/// the middle could no longer be recognised.
const LOOKED_AT: usize = 4_000;

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Quote {
    pub at: String,
    pub text: String,
}

pub fn quoted(text: &str) -> String {
    short(text, SHOWN)
}

/// The last line of a text, if it is a question. Whether somebody has to answer
/// it, nobody can say.
pub fn question(text: &str) -> Option<String> {
    let last = text.lines().map(str::trim).rfind(|line| !line.is_empty())?;
    let end = last.trim_end_matches(['*', '_', '`', '"', '\'', '”', '’', '」', ')', '）', ' ']);
    end.ends_with(['?', '？'])
        .then(|| short(&last.replace("**", ""), QUESTION))
}

fn short(text: &str, chars: usize) -> String {
    shorten(&hidden(&shorten(text, LOOKED_AT)), chars)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_the_last_line_can_be_the_question() {
        for (text, found) in [
            ("Done.\n\nA4 or A5?", Some("A4 or A5?")),
            ("要 A4 还是 A5？\n", Some("要 A4 还是 A5？")),
            ("**Shall I go on?**", Some("Shall I go on?")),
            ("Which size? I take A4.", None),
            ("Is it done?\nYes.", None),
            ("", None),
        ] {
            assert_eq!(question(text).as_deref(), found, "{text}");
        }
    }

    #[test]
    fn a_quote_is_short_and_keeps_secrets() {
        let secret = format!("ghp_{}", "0123456789abcdefghij");
        let text = format!("Use {secret} for it. {}", "a".repeat(400));
        let shown = quoted(&text);
        assert!(
            !shown.contains("0123") && shown.starts_with("Use •••"),
            "{shown}"
        );
        assert_eq!(shown.chars().count(), SHOWN + 1);
        // It would be cut in the middle.
        let late = format!("{} {secret}", "b".repeat(SHOWN - 8));
        assert!(!quoted(&late).contains("ghp_"));
    }
}
