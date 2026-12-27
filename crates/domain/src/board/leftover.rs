//! What a conversation left open, the words that show it, and sentences in
//! which the user puts something off. The answers are read in `reply`.

use super::heading::{has_open, is_name, subject};
use super::likeness::parts;
use super::plain::{plain, room};
use super::reply::labelled;
use super::{Stage, shorten, wording};

/// Something that was mentioned but not done.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Leftover {
    /// The heading above it, such as "Not done yet".
    pub lead: String,
    /// An idea, unless a mark such as `[todo]` says something else.
    pub stage: Stage,
    pub labels: Vec<String>,
    pub weight: u8,
    pub title: String,
    /// What the sentence or item says besides that.
    pub note: String,
    /// The whole sentence or list item.
    pub quote: String,
    /// The displayed quote keeps the original markup when it contains code.
    pub(super) display_quote: Option<String>,
    /// The words that tell it from others. A card that gets another name loses
    /// what the user changed, so these stay as in version 0.1.0.
    pub(super) key: String,
    pub(super) former: String,
}

const TITLE_CHARS: usize = 60;
const QUOTE_CHARS: usize = 400;

// MATCHED: words with which people put something off.
pub(super) const LATER_WORDS: &[&str] = &[
    "以后再",
    "下次再",
    "回头再",
    "有空再",
    "晚点再",
    "先搁置",
    "先不做",
    "先别做",
    "暂时不做",
    "先放着",
    "后期再",
    "将来可以",
    "以后可以",
    "do it later",
    "do this later",
    "do that later",
    "for later",
    "someday",
    "not now",
    "später machen",
    "machen wir später",
    "irgendwann",
];

pub(super) fn has_any(text: &str, words: &[&str]) -> bool {
    let text = text.to_lowercase();
    words.iter().any(|word| text.contains(word))
}

/// Longer sentences tell a story in which "later" is only one word.
const MAX_SENTENCE: usize = 80;
/// "Not now, go on" does not say what was put off.
const MIN_SUBJECT: usize = 4;

/// Whether a sentence puts something off and says what.
fn puts_off(sentence: &str) -> bool {
    let letters = |text: &str| text.chars().filter(|c| c.is_alphanumeric()).count();
    let mut clauses = sentence.split(['，', ',', '、']);
    sentence.chars().count() <= MAX_SENTENCE
        && clauses.any(|clause| {
            let clause = clause.to_lowercase();
            let marker = LATER_WORDS.iter().find(|word| clause.contains(*word));
            marker.is_some_and(|word| letters(&clause) >= letters(word) + MIN_SUBJECT)
        })
}

/// Sentences in which the user puts something off.
pub fn in_request(request: &str) -> Vec<Leftover> {
    request
        .lines()
        // Quotes are the agent's words.
        .filter(|line| !line.trim_start().starts_with('>'))
        .flat_map(|line| line.split_inclusive(['。', '！', '？', '；', '!', '?']))
        .filter(|sentence| puts_off(sentence))
        .filter_map(|sentence| leftover("", sentence))
        .collect()
}

/// Whether a request only agrees to what was just proposed, such as "好，都做了吧".
pub fn agrees(request: &str) -> bool {
    // MATCHED: short agreement.
    const YES: &[&str] = &[
        "继续",
        "都做",
        "做了吧",
        "帮我做",
        "一起做",
        "可以",
        "好的",
        "没问题",
        "go ahead",
        "do it",
        "do all",
        "continue",
        "yes",
        "please do",
        "mach das",
        "weiter",
        "ja,",
    ];
    let own: String = request
        .lines()
        .filter(|line| !line.trim_start().starts_with('>'))
        .collect();
    let own = own.trim();
    let short = own.chars().count() <= 40;
    short && (has_any(own, YES) || matches!(own, "好" | "行" | "ok" | "OK" | "ja" | "嗯"))
}

/// The parts of a request that quote an earlier answer.
pub fn quotes(request: &str) -> String {
    let quoted = request
        .lines()
        .filter_map(|line| line.trim_start().strip_prefix('>'));
    plain(&quoted.collect::<Vec<_>>().join("\n"))
}

/// Something open, from an item of a list or a sentence. `None` if it does not
/// say what.
pub(super) fn leftover(lead: &str, text: &str) -> Option<Leftover> {
    let whole = plain(text);
    // The bold start of an item is its heading.
    let bold = text.trim().strip_prefix("**");
    let bold = bold.and_then(|rest| rest.split_once("**"));
    let label = labelled(text).filter(|(label, rest)| has_open(label) && !rest.is_empty());
    let name = bold.map(|(name, _)| plain(name)).unwrap_or_default();
    let name = name.trim_end_matches([':', '：']);
    // "Not done yet: the import" is about the import.
    let only_sorts = label.is_some() && subject(name).is_none();
    let body = match label {
        Some((_, rest)) if only_sorts => plain(rest),
        _ => whole.clone(),
    };
    let named = subject(name).filter(|name| !only_sorts && is_name(name));
    let title = named.map(|name| wording::headline(&name));
    let title = title.unwrap_or_else(|| wording::headline(wording::sentence(&body)));
    if !wording::says_something(&title) {
        return None;
    }
    let known = plain(label.map_or(text, |(_, rest)| rest));
    Some(Leftover {
        lead: shorten(&plain(lead), TITLE_CHARS),
        stage: Stage::Idea,
        labels: Vec::new(),
        weight: 0,
        note: wording::beyond(&title, &body),
        title,
        quote: shorten(&whole, room(&whole, QUOTE_CHARS)),
        display_quote: text.contains('`').then(|| shorten(text, QUOTE_CHARS)),
        key: shorten(&known, room(&known, QUOTE_CHARS)),
        former: former_title(label.map_or(text, |(_, rest)| rest)),
    })
}

/// The title that version 0.1.0 gave to the same words. Cards the user moved
/// still have it.
fn former_title(text: &str) -> String {
    let quote = plain(text);
    let bold = text.trim().strip_prefix("**");
    let named = bold
        .and_then(|rest| rest.split_once("**"))
        .map(|(name, _)| plain(name))
        .filter(|name| parts(name).len() >= 4);
    let title = named.unwrap_or_else(|| {
        let end = quote.find(['。', '；', ';', '！', '？']);
        let end = end.or_else(|| quote.find(". "));
        quote[..end.unwrap_or(quote.len())].to_owned()
    });
    shorten(title.trim_end_matches([':', '：', '.', ' ']), TITLE_CHARS)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn titles(found: Vec<Leftover>) -> Vec<String> {
        found.into_iter().map(|item| item.title).collect()
    }

    #[test]
    fn takes_what_the_user_puts_off() {
        let request = "> 以后再做导出\n先修登录。导出功能以后再做！谢谢";
        let found = in_request(request);
        assert_eq!(titles(found), ["导出功能以后再做"]);
        // Says nothing about what, or only names an order.
        assert_eq!(in_request("先不做，继续设计。我们对接完之后再开发"), []);
    }

    #[test]
    fn knows_a_short_yes() {
        for yes in ["继续", "> 方案 A\n\n都做了吧。", "ok", "Yes, go ahead"] {
            assert!(agrees(yes), "{yes}");
        }
        assert!(!agrees(
            "可以，但是先把登录页的布局整个重新设计一遍，然后把所有的按钮都换成新的样式，再检查一遍深色模式"
        ));
        assert!(!agrees("部署完成了，看一下输出"));
    }

    #[test]
    fn finds_quotes_again_without_markdown() {
        let request = "> - 懒加载**没有**反馈；\n做了吧";
        let squeezed = wording::squeezed;
        assert_eq!(squeezed(&quotes(request)), squeezed("懒加载没有反馈"));
    }
}
