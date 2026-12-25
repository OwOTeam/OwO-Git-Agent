//! How much two short texts are about the same thing.
//!
//! No model is needed: rare words that both texts share count a lot, words that
//! appear everywhere in the project count little. Chinese has no spaces, so
//! pairs of neighbouring characters take the place of words.

use std::collections::{HashMap, HashSet};

/// Texts with fewer parts say too little to be compared.
const MIN_PARTS: usize = 3;

pub type Parts = HashSet<String>;

const EMPTY_WORDS: &[&str] = &[
    "the", "and", "for", "with", "that", "this", "from", "are", "was", "not", "you", "can", "der",
    "die", "das", "und", "mit", "für", "von", "ein", "eine", "ist", "nicht", "den", "des", "auf",
    "to", "of", "in", "on", "is", "it", "be", "or", "as", "an", "at", "zu", "im",
];

pub fn parts(text: &str) -> Parts {
    let mut parts = Parts::new();
    let mut word = String::new();
    let mut before: Option<char> = None;
    for c in text.chars().flat_map(char::to_lowercase).chain([' ']) {
        let wide = is_wide(c);
        if c.is_alphanumeric() && !wide {
            word.push(c);
        } else if !word.is_empty() {
            let finished = std::mem::take(&mut word);
            if finished.chars().count() > 1 && !EMPTY_WORDS.contains(&finished.as_str()) {
                parts.insert(finished);
            }
        }
        if wide && let Some(before) = before {
            parts.insert([before, c].iter().collect());
        }
        before = wide.then_some(c);
    }
    parts
}

/// Chinese characters and Japanese kana.
pub(super) fn is_wide(c: char) -> bool {
    matches!(c, '\u{3040}'..='\u{30ff}' | '\u{3400}'..='\u{4dbf}' | '\u{4e00}'..='\u{9fff}')
}

/// Knows how common each word is in a project.
#[derive(Debug, Default)]
pub struct Likeness {
    texts: usize,
    seen_in: HashMap<String, usize>,
}

impl Likeness {
    pub fn of<'a>(texts: impl IntoIterator<Item = &'a Parts>) -> Self {
        let mut likeness = Likeness::default();
        for text in texts {
            likeness.texts += 1;
            for part in text {
                *likeness.seen_in.entry(part.clone()).or_default() += 1;
            }
        }
        likeness
    }

    fn weight(&self, part: &str) -> f64 {
        // A word that nobody else used is as rare as one used once. Otherwise
        // the words two texts do not share would always outweigh the others.
        let seen = self.seen_in.get(part).copied().unwrap_or(0).max(1) as f64;
        (1.0 + (1.0 + self.texts as f64) / (1.0 + seen)).ln()
    }

    fn sum<'a>(&self, parts: impl Iterator<Item = &'a String>) -> f64 {
        parts.map(|part| self.weight(part)).sum()
    }

    /// Share of `a` that is also in `b`, from 0 to 1.
    pub fn covered(&self, a: &Parts, b: &Parts) -> f64 {
        if a.len() < MIN_PARTS {
            return 0.0;
        }
        self.sum(a.intersection(b)) / self.sum(a.iter())
    }

    /// The same in both directions. A title inside a longer text counts, but
    /// less than two texts of equal length that agree.
    pub fn score(&self, a: &Parts, b: &Parts) -> f64 {
        let (there, back) = (self.covered(a, b), self.covered(b, a));
        let (high, low) = (there.max(back), there.min(back));
        0.7 * high + 0.3 * low
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn score(a: &str, b: &str) -> f64 {
        let common = ["改一下页面", "看一下页面", "页面不对"].map(parts);
        Likeness::of(&common).score(&parts(a), &parts(b))
    }

    #[test]
    fn splits_words_and_pairs_of_characters() {
        let expected = ["passkey", "删除", "除本", "本地"].map(str::to_owned);
        assert_eq!(parts("删除本地 the Passkey"), HashSet::from(expected));
    }

    #[test]
    fn finds_the_same_wish_in_other_words() {
        assert!(
            score(
                "删除平台上的 passkey 时同步清理本地凭据",
                "清理本地 passkey 凭据"
            ) > 0.6
        );
        assert!(
            score(
                "Sort the user list by last login",
                "user list: sort by login"
            ) > 0.6
        );
    }

    #[test]
    fn keeps_different_wishes_apart() {
        assert!(score("给用户列表增加排序", "给租户页面增加导出按钮") < 0.4);
        assert!(score("Add dark mode to settings", "Add paging to the history") < 0.4);
        // Too short to say anything.
        assert_eq!(score("继续", "继续"), 0.0);
    }
}
