//! What headings and labels in an answer are about. Many only sort what stands
//! below them: "Not done yet", "What you have to decide".

use super::leftover::{LATER_WORDS, has_any};
use super::likeness::{is_wide, parts};
use super::wording;

// MATCHED: words agents use in their answers. Never translate these.
const OPEN_WORDS: &[&str] = &[
    "还没做",
    "还没有做",
    "没做的",
    "没有做的",
    "未做的",
    "未完成",
    "尚未完成",
    "待办",
    "后续计划",
    "后续可",
    "后续工作",
    "后续建议",
    "下一步",
    "以后可以",
    "以后再",
    "留到",
    "留待",
    "暂不",
    "暂未",
    "剩下的",
    "剩余",
    "遗留",
    "搁置",
    "需要你先定",
    "需要你决定",
    "等你决定",
    "你需要决定",
    "not done",
    "not yet done",
    "left to do",
    "still open",
    "still to do",
    "next step",
    "follow-up",
    "for later",
    "deferred",
    "out of scope",
    "remaining work",
    "todo",
    "noch offen",
    "noch nicht",
    "nächste schritte",
    "nächster schritt",
    "für später",
    "ausstehend",
];

// MATCHED: words that say what kind of thing follows, but not what.
const SORTING_WORDS: &[&str] = &[
    "需要决定",
    "需要确认",
    "待确认",
    "待定",
    "由你",
    "可选",
    "可以考虑",
    "其他",
    "其它",
    "your decision",
    "your call",
    "up to you",
    "decide",
    "decision",
    "decisions",
    "optional",
    "other",
    "nice to have",
    "open questions",
    "open points",
    "deine entscheidung",
    "entscheidungen",
    "entscheiden",
    "offene fragen",
    "offene punkte",
    "sonstiges",
    "weiteres",
];

/// Whether a heading or a label announces open work. The name of a file such
/// as `TODO.md` does not.
pub(super) fn has_open(text: &str) -> bool {
    let is_name = |c: char| c.is_ascii_alphanumeric() || "._-/\\".contains(c);
    let mut rest = String::new();
    for part in text.split_inclusive(|c| !is_name(c)) {
        let name = part.trim_end_matches(|c| !is_name(c));
        let inside = name.trim_matches(|c: char| !c.is_ascii_alphanumeric());
        if !inside.contains(['.', '/', '\\', '_']) {
            rest.push_str(name);
        }
        rest.push_str(&part[name.len()..]);
    }
    has_any(&rest, OPEN_WORDS)
}

/// "Wiki" alone says too little. A Chinese character counts for half a word.
pub(super) fn is_name(text: &str) -> bool {
    let wide = text.chars().filter(|c| is_wide(*c)).count();
    let words = parts(text).into_iter();
    let words = words.filter(|part| !part.chars().any(is_wide)).count();
    wide + 2 * words >= 4
}

/// What a heading is about, without the parts that only say that it is open:
/// "Dark icons (for later)" is about dark icons. `None` if nothing is left.
pub(super) fn subject(heading: &str) -> Option<String> {
    let ends = |c: char| "，、；：（）,;:()".contains(c);
    let mut kept: Option<(usize, usize)> = None;
    let mut sorts = false;
    let mut start = 0;
    for part in heading.split_inclusive(ends) {
        let clause = part.trim_end_matches(ends);
        if only_says_open(clause) {
            sorts = true;
        } else if wording::letters(clause) > 0 {
            let first = kept.map_or(start, |(first, _)| first);
            kept = Some((first, start + clause.len()));
        }
        start += part.len();
    }
    let (first, end) = kept?;
    let subject = if sorts { &heading[first..end] } else { heading };
    Some(subject.trim().to_owned())
}

/// Whether nothing is left of a clause without the words for open work.
fn only_says_open(clause: &str) -> bool {
    // MATCHED: small words around them.
    const SMALL: &[&str] = &[
        "what",
        "yet",
        "still",
        "things",
        "points",
        "items",
        "questions",
        "your",
        "have",
        "has",
        "must",
        "need",
        "needs",
        "was",
        "alles",
        "dinge",
        "punkte",
        "fragen",
        "du",
        "wir",
        "noch",
        "musst",
        "müssen",
        "muss",
        "zu",
    ];
    const SMALL_CHARS: &str = "的了做说要你我事项是有还没吧处点两三几一个件条先再";
    let mut rest = clause.to_lowercase();
    let mut is_open = false;
    let mut words: Vec<&str> = [OPEN_WORDS, LATER_WORDS, SORTING_WORDS].concat();
    // "需要你决定" before "你决定".
    words.sort_by_key(|word| std::cmp::Reverse(word.len()));
    for word in words {
        if rest.contains(word) {
            rest = rest.replace(word, " ");
            is_open = true;
        }
    }
    let wide = rest
        .chars()
        .filter(|c| is_wide(*c) && !SMALL_CHARS.contains(*c));
    let says = parts(&rest)
        .iter()
        .any(|part| !part.chars().any(is_wide) && !SMALL.contains(&part.as_str()));
    is_open && wide.count() < 2 && !says
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_heading_is_about_what_is_left_without_the_words_for_open() {
        for (heading, about) in [
            ("你需要决定的", None),
            ("Still open", None),
            ("Offene Punkte", None),
            ("剩下的两件事", None),
            ("Wiki", Some("Wiki")),
            ("深色图标（以后再说）", Some("深色图标")),
            ("以后再说：深色图标", Some("深色图标")),
            ("Next step for the import", Some("Next step for the import")),
            ("登录、导出", Some("登录、导出")),
        ] {
            assert_eq!(subject(heading).as_deref(), about, "{heading}");
        }
        assert!(has_open("Follow-up") && has_open("TODO") && has_open("待办 (docs/x.md)"));
        assert!(!has_open("`TODO.md` 的结构") && !has_open("docs/todo/list"));
    }
}
