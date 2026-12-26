//! Finds words in what was said in a conversation.

use super::transcript::Said;

/// So much around the first word is enough to recognise the place.
const BEFORE: usize = 40;
const AFTER: usize = 120;

/// The words around the place where the conversation is about all of `wanted`,
/// or `None` if one of them was never said. `wanted` is in small letters.
pub fn mention(said: &[Said], wanted: &[String]) -> Option<String> {
    let texts: Vec<String> = said.iter().map(|one| one.text.to_lowercase()).collect();
    let is_there = |word: &String| texts.iter().any(|text| text.contains(word.as_str()));
    if wanted.is_empty() || !wanted.iter().all(is_there) {
        return None;
    }
    // Where most of the words stand together, the latest of them.
    let together = |text: &String| {
        let words = wanted.iter();
        words.filter(|word| text.contains(word.as_str())).count()
    };
    let (index, text) = texts
        .iter()
        .enumerate()
        .max_by_key(|(_, text)| together(text))?;
    let word = wanted.iter().find(|word| text.contains(word.as_str()))?;
    Some(around(&said[index].text, text, word))
}

/// Small letters can be longer than large ones, so letters are counted and not bytes.
fn around(text: &str, small: &str, word: &str) -> String {
    let at = small.find(word).unwrap_or_default();
    let at = small[..at].chars().count();
    let start = at.saturating_sub(BEFORE);
    let length = BEFORE.min(at) + word.chars().count() + AFTER;
    let piece: String = text.chars().skip(start).take(length).collect();
    let words: Vec<&str> = piece.split_whitespace().collect();
    let begin = if start > 0 { "…" } else { "" };
    let end = if start + length < text.chars().count() {
        "…"
    } else {
        ""
    };
    format!("{begin}{}{end}", words.join(" "))
}

#[cfg(test)]
mod tests {
    use super::super::transcript::Role;
    use super::*;

    fn said(texts: &[&str]) -> Vec<Said> {
        let said = texts.iter().map(|text| Said {
            role: Role::User,
            at: String::new(),
            text: (*text).to_owned(),
            tools: Vec::new(),
            new_file: false,
        });
        said.collect()
    }

    fn find(texts: &[&str], words: &[&str]) -> Option<String> {
        let words: Vec<String> = words.iter().map(|word| (*word).to_owned()).collect();
        mention(&said(texts), &words)
    }

    #[test]
    fn every_word_has_to_be_said_somewhere() {
        let texts = [
            "Print the invoice",
            "The Invoice has a wrong\n total",
            "Fine",
        ];
        assert_eq!(
            find(&texts, &["invoice", "wrong"]).as_deref(),
            Some("The Invoice has a wrong total")
        );
        assert!(find(&texts, &["invoice", "fine"]).is_some());
        assert_eq!(find(&texts, &["invoice", "right"]), None);
        assert_eq!(find(&texts, &[]), None);
    }

    #[test]
    fn a_long_text_is_cut_around_the_word() {
        let text = format!("{} 登录 {}", "前".repeat(100), "后".repeat(300));
        let quote = find(&[&text], &["登录"]).unwrap();
        assert!(quote.starts_with("…前") && quote.ends_with("后…") && quote.contains(" 登录 "));
        assert_eq!(quote.chars().filter(|c| *c == '前').count(), 39);
        // `İ` has two small letters.
        assert_eq!(find(&["İİİ word"], &["word"]).as_deref(), Some("İİİ word"));
    }
}
