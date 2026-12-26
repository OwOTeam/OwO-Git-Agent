//! Letters that nobody can see, or that change how the text around them looks.
//! What somebody decides about must not contain any without a sign.

/// Letters without a shape. Some of them turn the direction of the text, and
/// the ones of Korean and Braille only look like a space.
pub fn is_hidden(letter: char) -> bool {
    matches!(
        letter,
        '\u{ad}' | '\u{61c}' | '\u{180e}' | '\u{200b}'..='\u{200f}' | '\u{202a}'..='\u{202e}'
            | '\u{2060}'..='\u{206f}' | '\u{feff}' | '\u{fff9}'..='\u{fffb}' | '\u{e0000}'..='\u{e007f}'
            | '\u{115f}' | '\u{1160}' | '\u{2800}' | '\u{3164}' | '\u{ffa0}'
    )
}

/// With a sign such as `⟨U+202E⟩` where there is such a letter. Lines and tabs
/// stay: the message of a commit has them.
pub fn revealed(text: &str) -> String {
    let odd =
        |letter: char| is_hidden(letter) || (letter.is_control() && !matches!(letter, '\n' | '\t'));
    if !text.contains(odd) {
        return text.to_owned();
    }
    let mut shown = String::with_capacity(text.len() + 16);
    for letter in text.chars() {
        if odd(letter) {
            shown.push_str(&format!("⟨U+{:04X}⟩", u32::from(letter)));
        } else {
            shown.push(letter);
        }
    }
    shown
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn shows_what_cannot_be_seen() {
        assert_eq!(revealed("a\u{202e}b"), "a⟨U+202E⟩b");
        assert_eq!(
            revealed("a\u{200b}\r\u{1b}[1m"),
            "a⟨U+200B⟩⟨U+000D⟩⟨U+001B⟩[1m"
        );
        assert_eq!(revealed("a\u{3164}b\u{2800}"), "a⟨U+3164⟩b⟨U+2800⟩");
        for plain in ["fix: x\n\n\tmore", "é 长 ß 🙂", ""] {
            assert_eq!(revealed(plain), plain);
        }
    }
}
