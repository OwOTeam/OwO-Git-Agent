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

/// The last line of a text, if it asks something. Many add at once what they
/// would do: "Shall I push? I would wait." Of 663 last lines with a question on
/// a real computer, 71 went on like this (2026-12-27). Whether somebody has to
/// answer it, nobody can say.
pub fn question(text: &str) -> Option<String> {
    let last = text.lines().map(str::trim).rfind(|line| !line.is_empty())?;
    let last = last.trim_start_matches(['>', '#', '!', ' ']);
    let end = last.trim_end_matches(['*', '_', '`', '"', '\'', '”', '’', '」', ')', '）', ' ']);
    let from = match end.ends_with(['?', '？']) {
        true => 0,
        false => asked_at(last)?,
    };
    // What comes before a long line goes, and the question stays.
    let is_long = last.chars().count() > QUESTION;
    let shown = if is_long { &last[from..] } else { last };
    Some(short(&shown.replace("**", ""), QUESTION))
}

/// Where the sentence begins that asks something in the middle of a line. A
/// question in quotation marks, in brackets or in code is somebody else's.
fn asked_at(line: &str) -> Option<usize> {
    let (mut depth, mut is_apart, mut from) = (0_usize, false, 0);
    let mut last = ' ';
    for (at, sign) in line.char_indices() {
        let rest = &line[at + sign.len_utf8()..];
        let next = rest.trim_start_matches(['*', '_']).chars().next();
        // In "a?b=c" or "v1.0" nothing ends.
        let ends = next.is_none_or(|next| next.is_whitespace() || !next.is_ascii());
        let is_ours = depth == 0 && !is_apart;
        match sign {
            '“' | '「' | '『' | '(' | '（' | '《' => depth += 1,
            '”' | '」' | '』' | ')' | '）' | '》' => depth = depth.saturating_sub(1),
            '`' | '"' => is_apart = !is_apart,
            '？' if is_ours => return Some(from),
            '?' if is_ours && ends && !last.is_whitespace() => return Some(from),
            '。' | '！' | '；' if is_ours => from = at + sign.len_utf8(),
            '.' | '!' | ';' if is_ours && ends => from = at + 1,
            _ => {}
        }
        last = sign;
    }
    None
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
            ("Is it done?\nYes.", None),
            ("", None),
        ] {
            assert_eq!(question(text).as_deref(), found, "{text}");
        }
    }

    #[test]
    fn a_question_can_go_on_with_a_recommendation() {
        for text in [
            "Which size? I would take A4.",
            "A4 还是 A5？推荐 A4。",
            "**A4 oder A5?** Ich würde A4 nehmen.",
            "Send it to print now? (The paper is there.)",
        ] {
            let plain = text.replace("**", "");
            assert_eq!(question(text), Some(plain), "{text}");
        }
        let marked = question("Done.\n\n>>> !!! [REPLY] A4 or A5? I would take A4.");
        assert_eq!(marked.unwrap(), "[REPLY] A4 or A5? I would take A4.");
        // The end of a long line is what matters.
        let long = format!("{}A4 还是 A5？推荐 A4。", "都做好了。".repeat(40));
        assert_eq!(question(&long).unwrap(), "A4 还是 A5？推荐 A4。");
    }

    #[test]
    fn a_question_of_somebody_else_is_none() {
        for text in [
            "The button says “Go on?” now.",
            "按钮现在写“要继续吗？”，点了才做。",
            "It asks \"Go on?\" before it prints.",
            "The page is at `/list?page=2` now.",
            "Open https://example.com/list?page=2 to see it.",
            "The window (really closed?) is gone.",
            "The sign ? stands for any letter.",
        ] {
            assert_eq!(question(text), None, "{text}");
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
