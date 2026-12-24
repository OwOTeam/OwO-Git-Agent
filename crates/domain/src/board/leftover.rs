//! Finds what a conversation left open: lists such as "Not done yet" at the end
//! of an answer, and sentences in which the user puts something off.

use super::likeness::parts;
use super::{Reason, Stage, shorten, title};

/// Something that was mentioned but not done.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Leftover {
    /// The heading above it, such as "Not done yet".
    pub lead: String,
    /// An idea, unless a mark such as `[todo]` says something else.
    pub stage: Stage,
    pub labels: Vec<String>,
    pub title: String,
    /// The whole sentence or list item.
    pub quote: String,
}

const TITLE_CHARS: usize = 60;
const QUOTE_CHARS: usize = 400;
/// A list with more items is a report, not a reminder.
const MAX_ITEMS: usize = 12;
const MAX_HEADING: usize = 40;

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

// MATCHED: words with which people put something off.
const LATER_WORDS: &[&str] = &[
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

fn has_any(text: &str, words: &[&str]) -> bool {
    let text = text.to_lowercase();
    words.iter().any(|word| text.contains(word))
}

/// Open points in an answer. Only lists count whose heading or lead says so,
/// because the same words in running text are mostly explanations. A line that
/// begins with a mark such as `[todo]` needs no heading, in any language.
pub fn in_reply(reply: &str) -> Vec<Leftover> {
    let mut found = Vec::new();
    let mut marked = Vec::new();
    let mut open: Option<String> = None;
    let mut in_code = false;
    for line in reply.lines() {
        if line.trim_start().starts_with("```") {
            in_code = !in_code;
            continue;
        }
        let text = line.trim();
        if in_code || text.is_empty() || text.starts_with('|') || text.starts_with('>') {
            continue;
        }
        let own = title::read(list_item(text).unwrap_or(text));
        match own.state {
            Some((stage @ (Stage::Planned | Stage::Idea), Reason::Marked)) => {
                marked.push(Leftover {
                    stage,
                    labels: own.labels,
                    ..leftover("", own.name)
                });
                continue;
            }
            Some((Stage::Done | Stage::Dropped, _)) => continue,
            // `[WIP] Search` is mostly the title of a conversation.
            _ => {}
        }
        let indent = line.len() - line.trim_start().len();
        let Some(item) = list_item(text) else {
            let lead = text.starts_with('#') || plain(text).ends_with([':', '：']);
            // "**Not done:** the import" is heading and content in one.
            if let Some((label, rest)) = labelled(text)
                && has_any(label, OPEN_WORDS)
                && !rest.is_empty()
            {
                found.push(leftover(label, rest));
                open = None;
            } else {
                open = (lead && is_heading(text) && has_any(text, OPEN_WORDS)).then(|| plain(text));
            }
            continue;
        };
        if indent > 1 {
            // Details of the item above.
            continue;
        }
        match labelled(item) {
            Some((label, rest)) if has_any(label, OPEN_WORDS) && !rest.is_empty() => {
                found.push(leftover(label, rest));
            }
            _ => found.extend(open.as_ref().map(|lead| leftover(lead, item))),
        }
    }
    if found.len() > MAX_ITEMS {
        found.clear();
    }
    found.extend(marked);
    found
}

/// Whether a line announces a list and nothing else. "Restarting did not help.
/// Next, please:" introduces instructions for the user instead. Chinese
/// characters say about as much as two letters.
fn is_heading(text: &str) -> bool {
    let text = plain(text);
    let length: usize = text.chars().map(|c| if c.is_ascii() { 1 } else { 2 }).sum();
    length <= MAX_HEADING && !text.contains(['。', '！', '？']) && !text.contains(". ")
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
        .map(|sentence| leftover("", sentence))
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

/// Text without Markdown signs and spaces, to find a quote again.
pub fn squeezed(text: &str) -> String {
    plain(text)
        .chars()
        .filter(|c| c.is_alphanumeric())
        .collect::<String>()
        .to_lowercase()
}

fn leftover(lead: &str, text: &str) -> Leftover {
    let quote = plain(text);
    // The bold start of an item is its heading. "Wiki" alone says too little.
    let named = text
        .trim()
        .strip_prefix("**")
        .and_then(|rest| rest.split_once("**"))
        .map(|(name, _)| plain(name))
        .filter(|name| parts(name).len() >= 4);
    let title = named.unwrap_or_else(|| {
        let end = quote.find(['。', '；', ';', '！', '？']);
        // A dot also ends abbreviations and stands in file names.
        let end = end.or_else(|| quote.find(". "));
        quote[..end.unwrap_or(quote.len())].to_owned()
    });
    Leftover {
        lead: shorten(&plain(lead), TITLE_CHARS),
        stage: Stage::Idea,
        labels: Vec::new(),
        title: shorten(title.trim_end_matches([':', '：', '.', ' ']), TITLE_CHARS),
        quote: shorten(&quote, QUOTE_CHARS),
    }
}

/// `- text`, `* text` or `1. text`.
fn list_item(text: &str) -> Option<&str> {
    if let Some(rest) = ["- ", "* ", "• "]
        .iter()
        .find_map(|sign| text.strip_prefix(sign))
    {
        return Some(rest.trim());
    }
    let digits = text.bytes().take_while(u8::is_ascii_digit).count();
    if digits == 0 || digits > 2 {
        return None;
    }
    let rest = &text[digits..];
    rest.strip_prefix(". ")
        .or_else(|| rest.strip_prefix(") "))
        .map(str::trim)
}

/// Splits `**Label:** rest` or `**Label**: rest`.
fn labelled(text: &str) -> Option<(&str, &str)> {
    let (label, rest) = text.strip_prefix("**")?.split_once("**")?;
    let colon = |c| c == ':' || c == '：';
    if label.ends_with(colon) || rest.starts_with(colon) {
        return Some((label, rest.trim_start_matches([':', '：', ' '])));
    }
    None
}

/// Removes the signs of Markdown: bold, code, headings and link targets.
pub fn plain(text: &str) -> String {
    let text = text.trim().trim_start_matches(['#', '-', '*', ' ']);
    let mut result = String::with_capacity(text.len());
    let mut rest = text;
    while let Some(at) = rest.find("](") {
        let Some(end) = rest[at..].find(')') else {
            break;
        };
        result.push_str(&rest[..at]);
        rest = &rest[at + end + 1..];
    }
    result.push_str(rest);
    result.replace(['*', '`', '['], "").trim().to_owned()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn titles(found: Vec<Leftover>) -> Vec<String> {
        found.into_iter().map(|item| item.title).collect()
    }

    #[test]
    fn takes_lists_whose_heading_says_open() {
        let reply = "都改好了。\n\n## 验证\n- 单元测试通过\n\n## 还没做的\n\
            - **登录页布局**：需要先定方案\n  - 细节\n- 懒加载没有反馈。以后加骨架屏\n\n\
            ## 用法\n1. 打开页面\n";
        assert_eq!(titles(in_reply(reply)), ["登录页布局", "懒加载没有反馈"]);
        let reply =
            "Done.\n\nNext steps:\n1. Wire up `mail.rs`. It needs a key\n2. Docs\n\nBye.\n- x";
        assert_eq!(titles(in_reply(reply)), ["Wire up mail.rs", "Docs"]);
    }

    #[test]
    fn takes_a_label_with_its_own_text() {
        let reply = "- **Tests:** green\n- **Not done yet:** the import of [old files](a.md).\n";
        assert_eq!(titles(in_reply(reply)), ["the import of old files"]);
    }

    #[test]
    fn takes_lines_with_a_mark_in_any_language() {
        let reply = "都好了。\n\n- [todo-UI] 登录页布局\n- [idea] 换个图标\n[next] Zertifikat\n\
            [WIP] 看板 那个会话来问版本\n\
            - [done] 导出\n- `[todo]` 是标记的写法\n- [docs](a.md)\n- [api] 说明\n";
        let found = in_reply(reply);
        assert_eq!(found[0].labels, ["UI"]);
        let stages: Vec<_> = found.iter().map(|item| item.stage).collect();
        assert_eq!(stages, [Stage::Planned, Stage::Idea, Stage::Planned]);
        assert_eq!(titles(found), ["登录页布局", "换个图标", "Zertifikat"]);
    }

    #[test]
    fn ignores_instructions_for_the_user() {
        let reply = "重启意义不大。下一步请他：\n- 关机\n- 拔掉电源\n\n\
            Please enter the password there. It does the remaining work:\n- restart\n";
        assert_eq!(in_reply(reply), []);
    }

    #[test]
    fn ignores_running_text_code_and_tables() {
        let reply = "后续计划不变。\n```\n# TODO\n- a\n```\n| 还没做 | x |\n- 普通的一条\n";
        assert_eq!(in_reply(reply), []);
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
        assert_eq!(squeezed(&quotes(request)), squeezed("懒加载没有反馈"));
    }
}
