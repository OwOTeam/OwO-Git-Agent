//! Text without the signs of Markdown.

/// Removes bold, code, headings and what a link leads to.
pub fn plain(text: &str) -> String {
    let text = text.trim().trim_start_matches(['#', '-', '*', ' ']);
    let mut result = String::with_capacity(text.len());
    let mut rest = text;
    while let Some(at) = rest.find("](") {
        let Some(end) = rest[at..].find(')') else {
            break;
        };
        result.push_str(&rest[..at]);
        if let Some(begin) = result.rfind('[') {
            result.remove(begin);
        }
        rest = &rest[at + end + 1..];
    }
    result.push_str(rest);
    result.replace(['*', '`'], "").trim().to_owned()
}

/// For telling cards apart. Without any `[`, because the first versions worked
/// like that, and a card that gets another name loses what the user changed.
pub fn unbracketed(text: &str) -> String {
    plain(text).replace('[', "").trim().to_owned()
}

/// How many letters to keep, if each `[` among them is one more.
pub fn room(text: &str, letters: usize) -> usize {
    let mut left = letters;
    let fits = |c: &char| {
        let free = *c == '[' || left > 0;
        left -= usize::from(*c != '[' && left > 0);
        free
    };
    text.chars().take_while(fits).count()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_links_lose_their_brackets() {
        for (text, shown, name) in [
            (
                "**Read** the [docs](a.md) now",
                "Read the docs now",
                "Read the docs now",
            ),
            (
                "write `[review]` or [x]",
                "write [review] or [x]",
                "write review] or x]",
            ),
            ("a[0] and [b](c) [d](e)", "a[0] and b d", "a0] and b d"),
            ("## [ ] open", "[ ] open", "] open"),
            ("[no end](a", "[no end](a", "no end](a"),
            ("x](y) z", "x z", "x z"),
        ] {
            assert_eq!(plain(text), shown);
            assert_eq!(unbracketed(text), name);
        }
    }

    #[test]
    fn brackets_do_not_take_the_room_of_letters() {
        assert_eq!(room("a[b[c", 2), 4);
        assert_eq!(room("abc", 2), 2);
        assert_eq!(room("[ab", 5), 3);
    }
}
