//! Changes a part of a file the way the user asks.

use crate::prompt::{DATA_RULE, Prompt, ReplyKind, SECRET_RULE, push_section};

/// The lines the user has selected, and what is around them.
pub struct Around<'a> {
    pub path: &'a str,
    pub before: &'a str,
    pub text: &'a str,
    pub after: &'a str,
}

const NOTHING: &str = "[[DELETE]]";

pub fn rewrite(around: &Around, wish: &str) -> Prompt {
    let system = format!(
        "You change a part of a file the way the developer asks. Reply with the new text of the part inside \
         <selected>, and nothing else: no code fence, no explanation, no tags, and nothing of what is around it. \
         Change only what is needed, and keep the indentation and the style of the file. \
         If the part should disappear, reply with {NOTHING}.\n{DATA_RULE}\n{SECRET_RULE}"
    );
    let mut user = format!("File: {}\n", around.path);
    push_section(&mut user, "before", around.before);
    push_section(&mut user, "selected", around.text);
    push_section(&mut user, "after", around.after);
    user.push_str(&format!("What to change in <selected>:\n{wish}"));
    Prompt {
        system,
        user,
        reply: ReplyKind::Text,
    }
}

/// The reply without what models add although told not to. It ends the way the
/// old text did, so that the next line stays where it is.
pub fn rewritten(reply: &str, old: &str) -> String {
    let mut text = reply.trim_matches(['\n', '\r']);
    let inner = text
        .strip_prefix("<selected>")
        .and_then(|rest| rest.trim_end().strip_suffix("</selected>"));
    text = inner.unwrap_or(text).trim_matches(['\n', '\r']);
    if let Some(inner) = text
        .strip_prefix("```")
        .and_then(|rest| rest.trim_end().strip_suffix("```"))
        .and_then(|rest| rest.split_once('\n'))
        && !old.trim_start().starts_with("```")
    {
        text = inner.1.trim_end_matches(['\n', '\r']);
    }
    if text.trim() == NOTHING {
        return String::new();
    }
    let mut text = text.replace("\r\n", "\n");
    if old.contains("\r\n") {
        text = text.replace('\n', "\r\n");
    }
    let end = &old[old.trim_end_matches(['\n', '\r']).len()..];
    format!("{}{end}", text.trim_end_matches(['\n', '\r']))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_rewritten_part_fits_where_the_old_one_was() {
        let old = "    let a = 1;\n";
        for reply in [
            "    let a = 2;",
            "    let a = 2;\n\n",
            "```rust\n    let a = 2;\n```",
            "<selected>\n    let a = 2;\n</selected>",
        ] {
            assert_eq!(rewritten(reply, old), "    let a = 2;\n", "{reply}");
        }
        assert_eq!(rewritten("[[DELETE]]", old), "");
        assert_eq!(rewritten("b\nc", "a\r\nb\r\n"), "b\r\nc\r\n");
        // The user changes a code block, so the fence belongs to it.
        let block = "```js\nb\n```";
        assert_eq!(rewritten(block, "```js\na\n```"), block);
        assert_eq!(rewritten("x", "y"), "x");
    }
}
