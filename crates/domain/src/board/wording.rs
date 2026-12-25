//! Titles and descriptions that can be understood at a glance. They only use
//! words that were said: what a conversation does not say, its card does not
//! say either.

use super::likeness::is_wide;
use super::plain::plain;
use super::{Ask, shorten};

const TITLE_CHARS: usize = 60;
/// Of each line of a description.
const LINE_CHARS: usize = 140;
/// "OK" or "继续" names nothing.
const MIN_LETTERS: usize = 3;
/// Shorter closing words such as "Done." do not say how far it got.
const MIN_NEWS: usize = 6;

/// Stands before what the agent answered last.
pub(super) const REACHED: &str = "→ ";

pub(super) fn letters(text: &str) -> usize {
    text.chars().filter(|c| c.is_alphanumeric()).count()
}

pub(super) fn says_something(text: &str) -> bool {
    letters(text) >= MIN_LETTERS
}

/// The first sentence that says something, without its end.
pub(super) fn sentence(text: &str) -> &str {
    first_sentence(text, says_something)
}

fn first_sentence(text: &str, fits: fn(&str) -> bool) -> &str {
    let mut rest = text;
    while !rest.is_empty() {
        let end = sentence_end(rest).unwrap_or(rest.len());
        if fits(&rest[..end]) {
            return rest[..end].trim();
        }
        let next = rest[end..].chars().next().map_or(0, char::len_utf8);
        rest = &rest[end + next..];
    }
    ""
}

fn sentence_end(text: &str) -> Option<usize> {
    let ends = |(at, c): (usize, char)| match c {
        '。' | '！' | '？' | '；' => true,
        // These also stand in file names, numbers and abbreviations.
        '.' | '!' | '?' | ';' => {
            let word = text[..at].split_whitespace().next_back();
            text[at + 1..].starts_with(' ') && word.is_some_and(|word| letters(word) > 2)
        }
        _ => false,
    };
    text.char_indices()
        .find(|&found| ends(found))
        .map(|(at, _)| at)
}

/// A title of one line, without the punctuation around it.
pub(super) fn headline(text: &str) -> String {
    cut(text, TITLE_CHARS)
}

/// Shortens between clauses if possible, otherwise between words.
fn cut(text: &str, max_chars: usize) -> String {
    let words: Vec<&str> = text.split_whitespace().collect();
    let text = words.join(" ");
    let text = tidy(&text);
    let Some((end, _)) = text.char_indices().nth(max_chars) else {
        return text.to_owned();
    };
    let head = &text[..end];
    let is_enough = |at: usize| head[..at].chars().count() >= max_chars / 3;
    let last = |fits: &dyn Fn(usize, char) -> bool| {
        let mut places = head.char_indices().rev();
        places.find(|&(at, c)| is_enough(at) && fits(at, c))
    };
    let clause = last(&|at, c| match c {
        '，' | '；' | '：' | '（' | '—' | '–' => true,
        ',' | ';' | ':' => text[at + 1..].starts_with(' '),
        '(' => text[..at].ends_with(' '),
        _ => false,
    });
    if let Some((at, _)) = clause {
        return tidy(closed(&head[..at], max_chars / 3)).to_owned();
    }
    let word = last(&|_, c| c == ' ' || c == '、');
    let head = word.map_or(head, |(at, _)| &head[..at]);
    format!("{}…", tidy(closed(head, max_chars / 3)))
}

/// Without a bracket or quotation that has no end any more.
fn closed(text: &str, least: usize) -> &str {
    const PAIRS: &[(char, char)] = &[
        ('（', '）'),
        ('(', ')'),
        ('“', '”'),
        ('„', '“'),
        ('「', '」'),
        ('《', '》'),
        ('[', ']'),
    ];
    let mut text = text;
    for (open, close) in PAIRS {
        let Some(at) = text.rfind(*open) else {
            continue;
        };
        let is_open = !text[at + open.len_utf8()..].contains(*close);
        if is_open && text[..at].chars().count() >= least {
            text = &text[..at];
        }
    }
    text
}

fn tidy(text: &str) -> &str {
    const BEFORE: &[char] = &[
        '，', '。', '、', '；', '：', ',', ';', ':', '-', '—', '–', '·', '>', ' ',
    ];
    const AFTER: &[char] = &[
        '，', '。', '、', '；', '：', '！', '？', '…', ',', '.', ';', ':', '!', '?', '-', '—', '–',
        '·', ' ',
    ];
    text.trim_start_matches(BEFORE).trim_end_matches(AFTER)
}

/// What an item says besides its title, in its own words.
pub(super) fn beyond(title: &str, whole: &str) -> String {
    let start = title.trim_end_matches('…');
    let rest = match whole.strip_prefix(start) {
        // The title is not complete, so the whole text belongs here.
        Some(rest) if start.len() < title.len() => {
            if rest.is_empty() {
                ""
            } else {
                whole
            }
        }
        Some(rest) => tidy(rest),
        None => whole,
    };
    if says_something(rest) {
        cut_lines(rest)
    } else {
        String::new()
    }
}

/// For a description: as much of the text as a card has room for.
fn cut_lines(text: &str) -> String {
    let text = tidy(text);
    if text.chars().count() <= LINE_CHARS {
        return text.to_owned();
    }
    let short = cut(text, LINE_CHARS);
    format!("{}…", short.trim_end_matches('…'))
}

fn is_no_greeting(sentence: &str) -> bool {
    // MATCHED: how people begin.
    const GREETINGS: &[&str] = &[
        "hello",
        "hey",
        "hallo",
        "good morning",
        "guten morgen",
        "guten tag",
        "moin",
        "okay",
        "thanks",
        "thank you",
        "danke",
        "你好啊",
        "早上好",
        "下午好",
        "晚上好",
        "谢谢你",
    ];
    let text = tidy(sentence).to_lowercase();
    says_something(&text) && !GREETINGS.contains(&text.as_str())
}

/// The first sentence in which the user says what they want.
pub(super) fn wish(request: &str) -> String {
    let mut in_code = false;
    for line in request.lines().map(str::trim) {
        if line.starts_with("```") {
            in_code = !in_code;
        }
        // Quotes are the words of the agent.
        if in_code || line.starts_with(['>', '`', '|']) {
            continue;
        }
        let line = plain(line);
        let said = first_sentence(&line, is_no_greeting);
        if !said.is_empty() {
            return said.to_owned();
        }
    }
    String::new()
}

/// What a conversation is about, and how far it got. Empty if its title says
/// as much.
pub(super) fn story(title: &str, first: &Ask, requests: &[Ask]) -> String {
    let wish = wish(&first.text);
    let is_new = !squeezed(title).contains(&squeezed(&wish));
    let mut lines = Vec::new();
    if says_something(&wish) && is_new {
        lines.push(cut_lines(&wish));
    }
    let last = requests.iter().rev().find(|ask| !ask.reply.is_empty());
    let reached = last.map(|ask| conclusion(&ask.reply)).unwrap_or_default();
    if !reached.is_empty() {
        lines.push(format!("{REACHED}{}", cut_lines(&reached)));
    }
    lines.join("\n")
}

/// The first sentence of an answer that is no heading and no announcement.
fn conclusion(reply: &str) -> String {
    let mut in_code = false;
    for line in reply.lines().map(str::trim) {
        if line.starts_with("```") {
            in_code = !in_code;
            continue;
        }
        let is_list = super::reply::list_item(line).is_some();
        if in_code || is_list || line.starts_with(['#', '|', '>', '<']) {
            continue;
        }
        let line = plain(line);
        let said = sentence(&line);
        let is_lead = said.len() == line.len() && line.ends_with([':', '：']);
        if letters(said) >= MIN_NEWS && !is_lead {
            return said.to_owned();
        }
    }
    String::new()
}

/// Text without Markdown signs and spaces, to find a quote again.
pub fn squeezed(text: &str) -> String {
    let text = plain(text);
    let letters = text.chars().filter(|c| c.is_alphanumeric());
    letters.collect::<String>().to_lowercase()
}

/// The languages in which agents list the same things twice.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Tongue {
    Chinese,
    German,
    English,
}

pub(super) fn tongue(text: &str) -> Tongue {
    // MATCHED: small words that every longer text has.
    const GERMAN: &[&str] = &[
        "der", "die", "das", "den", "dem", "und", "oder", "nicht", "noch", "für", "mit", "von",
        "ein", "eine", "einen", "ist", "sind", "wird", "werden", "auf", "beim", "zum", "zur",
    ];
    const ENGLISH: &[&str] = &[
        "the", "and", "or", "not", "for", "with", "from", "a", "an", "is", "are", "to", "of", "on",
        "it", "be", "by", "when",
    ];
    let all = text.chars().filter(|c| c.is_alphabetic()).count();
    let wide = text.chars().filter(|c| is_wide(*c)).count();
    // A Chinese text can name many files and functions.
    if wide > 0 && wide * 6 >= all {
        return Tongue::Chinese;
    }
    let text = text.to_lowercase();
    let words: Vec<&str> = text.split(|c: char| !c.is_alphabetic()).collect();
    let count = |list: &[&str]| words.iter().filter(|word| list.contains(*word)).count();
    let umlauts = text.chars().filter(|c| "äöüß".contains(*c)).count();
    if count(GERMAN) + umlauts > count(ENGLISH) {
        Tongue::German
    } else {
        Tongue::English
    }
}

/// The title that version 0.1.0 gave to a conversation. Cards the user moved
/// still have it.
pub(super) fn former_title(name: &str, request: &str) -> String {
    let first = || {
        let mut own = request.lines().map(str::trim);
        let line = own.find(|line| !line.is_empty() && !line.starts_with('>'));
        let line = line.unwrap_or_default();
        let end = line.find(['。', '！', '？', '；']).unwrap_or(line.len());
        plain(&line[..end])
    };
    let name = if name.is_empty() {
        first()
    } else {
        name.to_owned()
    };
    shorten(&name, TITLE_CHARS)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_title_ends_between_clauses_or_words() {
        for (text, title) in [
            ("修好登录页。", "修好登录页"),
            ("Export orders:", "Export orders"),
            (".gitignore 更新！", ".gitignore 更新"),
            // Between clauses, nothing seems to be missing.
            (
                "把登录页的布局整个重新设计一遍，让窄屏也放得下所有的按钮，并且把每一个按钮都换成新的样式，再检查一遍深色模式和高对比度下看不看得清",
                "把登录页的布局整个重新设计一遍，让窄屏也放得下所有的按钮，并且把每一个按钮都换成新的样式",
            ),
            (
                "Rework the layout of the sign-in page (all of the buttons, colours and texts of it)",
                "Rework the layout of the sign-in page",
            ),
            (
                "Rework the layout of the sign-in page so that every button fits on a phone",
                "Rework the layout of the sign-in page so that every button…",
            ),
        ] {
            assert_eq!(headline(text), title);
        }
        assert_eq!(headline(&"长".repeat(70)).chars().count(), 61);
    }

    #[test]
    fn a_sentence_does_not_end_in_a_name() {
        assert_eq!(
            sentence("Wire up mail.rs. It needs a key"),
            "Wire up mail.rs"
        );
        assert_eq!(
            sentence("Use a cache, e.g. Redis. Later"),
            "Use a cache, e.g. Redis"
        );
        // The first words alone say nothing.
        assert_eq!(sentence("好。做导出功能！谢谢"), "做导出功能");
        assert_eq!(sentence("…"), "");
    }

    #[test]
    fn a_description_repeats_nothing_and_invents_nothing() {
        let ask = |text: &str, reply: &str| Ask {
            text: text.to_owned(),
            reply: reply.to_owned(),
            ..Ask::default()
        };
        let first = ask("> 旧的回答\n你好啊！给订单加分页。谢谢", "好的。");
        let last = ask(
            "继续",
            "## 结果\n\n好了。\n\n分页已经能用，还差记住每页条数。细节见下。",
        );
        let all = [first.clone(), last, ask("再看看", "")];
        assert_eq!(
            story("订单列表", &first, &all),
            "给订单加分页\n→ 分页已经能用，还差记住每页条数"
        );
        assert_eq!(story("给订单加分页", &first, &all[..1]), "");
        let lead = ask("ok", "Here is the plan:\n- one\n");
        assert_eq!(story("Plan", &lead, std::slice::from_ref(&lead)), "");
    }

    #[test]
    fn what_a_title_leaves_out_is_the_description() {
        assert_eq!(
            beyond("登录页布局", "登录页布局：需要先定方案"),
            "需要先定方案"
        );
        assert_eq!(beyond("Docs", "Docs"), "");
        assert_eq!(beyond("Rework the…", "Rework the page"), "Rework the page");
    }

    #[test]
    fn knows_the_three_languages_apart() {
        assert_eq!(tongue("更新 `workspace/board.rs` 的说明"), Tongue::Chinese);
        assert_eq!(tongue("Anmeldung für die Kunden"), Tongue::German);
        assert_eq!(tongue("Sign-in for the customers"), Tongue::English);
    }
}
