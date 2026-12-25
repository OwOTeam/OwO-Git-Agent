//! Keys such as `a.b.c` in TOML put one table into another. The library limits
//! how deep brackets go, but not how long such a key is. A line with a million
//! dots would then overflow the stack when the tables are cleared away, and
//! that ends the whole program. So nothing like it gets to the library.

/// Real manifests have five, as in `profile.dev.package.sha2.opt-level`.
const LONGEST_KEY: usize = 16;

/// Whether a key has more parts than any real one.
pub(super) fn is_too_deep(text: &str) -> bool {
    let mut dots = 0;
    let mut rest = text;
    let marks = ['.', '"', '\'', '#', '=', ',', '[', ']', '{', '}', '\n'];
    while let Some(at) = rest.find(marks) {
        rest = &rest[at..];
        let length = match rest.as_bytes()[0] {
            b'.' => {
                dots += 1;
                if dots > LONGEST_KEY {
                    return true;
                }
                1
            }
            // Dots in a text or a remark mean nothing.
            quote @ (b'"' | b'\'') => text_length(rest.as_bytes(), quote),
            b'#' => rest.find('\n').unwrap_or(rest.len()),
            _ => {
                dots = 0;
                1
            }
        };
        rest = &rest[length..];
    }
    false
}

/// How long a text is, with its quotes. Three of them begin one that may have
/// several lines. Any other one ends with the line at the latest.
fn text_length(text: &[u8], quote: u8) -> usize {
    let several = text.starts_with(&[quote; 3]);
    let end = if several { 3 } else { 1 };
    let mut at = end;
    while at < text.len() {
        if text[at..].starts_with(&[quote; 3][..end]) {
            return at + end;
        }
        if text[at] == b'\n' && !several {
            return at;
        }
        // `\"` does not end it.
        let escaped = text[at] == b'\\' && quote == b'"' && text.get(at + 1) != Some(&b'\n');
        at += if escaped { 2 } else { 1 };
        // Stay at the beginning of a letter, which can have several bytes.
        while text.get(at).is_some_and(|byte| byte & 0xC0 == 0x80) {
            at += 1;
        }
    }
    text.len()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn lets_real_files_through() {
        let long = ".".repeat(100);
        for text in [
            "profile.dev.package.sha2.opt-level = 3",
            "[target.'cfg(any(windows, target_os = \"macos\"))'.dependencies]",
            &format!("a = \"{long}\""),
            &format!("a = '{long}'"),
            &format!("a = \"\\\"{long}\" # {long}\nb = 1"),
            &format!("a = \"\"\"\n\"{long}\n\"\"\""),
            &format!("a = \"é\\é{long}\""),
            &"a.b.c = 1.5\n".repeat(100),
            "",
        ] {
            assert!(!is_too_deep(text), "{text}");
        }
    }

    #[test]
    fn stops_keys_that_are_made_to_harm() {
        let long = "a.".repeat(20);
        for text in [
            format!("{long}b = 1"),
            format!("[{long}b]"),
            format!("a = {{ {long}b = 1 }}"),
            "\"a\".".repeat(20),
            "'a' . ".repeat(20),
            // A text that never ends must not hide the next line.
            format!("a = \"\n{long}b = 1"),
            format!("a = \"\\\n{long}b = 1"),
            format!("a = '\n{long}b = 1"),
        ] {
            assert!(is_too_deep(&text), "{text}");
        }
    }
}
