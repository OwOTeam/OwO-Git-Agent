//! What has to be known about a TOML file before the library gets it, as that
//! one cannot be stopped and has no limit for the memory. Every part of a key
//! such as `a.b.c` puts one table into another and takes about 1 KB there. A
//! line with a million dots would even overflow the stack when the tables are
//! cleared away, and that ends the whole program.

/// Real manifests have five, as in `profile.dev.package.sha2.opt-level`.
const LONGEST_KEY: usize = 8;
/// Parts of all keys and headers together. A lock file has six for a package.
const MOST_PARTS: usize = 50_000;
/// Headers such as `[a.b]`. If `[a]` comes later, the library moves all tables
/// between them, so the time grows with the square of this.
const MOST_INNER_TABLES: usize = 2_000;

/// Whether there is more in it than in any real file.
pub(super) fn is_tangled(text: &str) -> bool {
    let mut dots = 0;
    let mut parts = 0;
    let mut inner_tables = 0;
    let mut is_new_line = true;
    let mut in_header = false;
    let mut rest = text;
    let marks = ['.', '"', '\'', '#', '=', ',', '[', ']', '{', '}', '\n'];
    while let Some(at) = rest.find(marks) {
        is_new_line &= rest[..at].trim().is_empty();
        rest = &rest[at..];
        let mark = rest.as_bytes()[0];
        match mark {
            b'[' if is_new_line => in_header = true,
            b'=' => parts += 1,
            b'\n' => {
                parts += usize::from(in_header);
                in_header = false;
            }
            _ => {}
        }
        is_new_line = mark == b'\n' || (is_new_line && mark == b'[');
        let length = match mark {
            b'.' => {
                dots += 1;
                parts += 1;
                inner_tables += usize::from(in_header && dots == 1);
                if dots >= LONGEST_KEY {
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
        if parts > MOST_PARTS || inner_tables > MOST_INNER_TABLES {
            return true;
        }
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
            "a.b.c.d.e.f.g.h = 1",
            &"[[package]]\nname = \"a\"\nneeds = [\n \"b\",\n]\n".repeat(16_000),
            &"[a.b]\nc = [1.5, 2.5]\n".repeat(2_000),
            "",
        ] {
            assert!(!is_tangled(text), "{text}");
        }
    }

    #[test]
    fn stops_keys_that_are_made_to_harm() {
        let long = "a.".repeat(8);
        for text in [
            format!("{long}b = 1"),
            format!("[{long}b]"),
            format!("a = {{ {long}b = 1 }}"),
            "\"a\".".repeat(8),
            "'a' . ".repeat(8),
            // A text that never ends must not hide the next line.
            format!("a = \"\n{long}b = 1"),
            format!("a = \"\\\n{long}b = 1"),
            format!("a = '\n{long}b = 1"),
            "a = 1\n".repeat(50_001),
            "[a]\n".repeat(50_001),
            "a = { b.c = 1 }\n".repeat(17_000),
            "[a.b]\n".repeat(2_001),
            " [[ a . b ]]\n".repeat(2_001),
        ] {
            assert!(is_tangled(&text), "{text}");
        }
    }
}
