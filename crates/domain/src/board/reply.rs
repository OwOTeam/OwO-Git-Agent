//! Finds what the answers of an agent leave open: lists below a heading such as
//! "Not done yet", and lines that begin with a mark.

use super::heading::{has_open, subject};
use super::leftover::{Leftover, leftover};
use super::plain::plain;
use super::wording::{self, Tongue, tongue};
use super::{Reason, Stage, title};

/// A list with more items is a report, not a reminder.
const MAX_ITEMS: usize = 12;
const MAX_HEADING: usize = 40;
/// Details below an item that still belong into its description.
const MAX_DETAILS: usize = 3;

/// Open points in an answer, list by list. Only lists count whose heading or
/// lead says so, because the same words in running text are mostly
/// explanations. A line that begins with a mark such as `[todo]` needs no
/// heading, in any language. `own` is the language of the user.
pub(super) fn in_reply(reply: &str, own: Tongue) -> Vec<Vec<Leftover>> {
    let mut reader = Reader::default();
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
        reader.take(line.len() - line.trim_start().len(), text);
    }
    let mut lists = reader.lists;
    lists.retain(|list| !list.is_empty());
    let kept = in_one_language(&lists, own, 1);
    let mut kept = kept.into_iter();
    lists.retain(|_| kept.next().unwrap_or(true));
    if lists.iter().map(Vec::len).sum::<usize>() > MAX_ITEMS {
        lists.clear();
    }
    if !reader.marked.is_empty() {
        lists.push(reader.marked);
    }
    lists
}

/// Which lists to keep, if some say the same in another language. That is
/// taken for granted if they are equally long. One item alone can be a
/// coincidence, so `least` says from which length on it counts.
pub(super) fn in_one_language(lists: &[Vec<Leftover>], own: Tongue, least: usize) -> Vec<bool> {
    let said = |list: &Vec<Leftover>| {
        let quotes: Vec<&str> = list.iter().map(|item| item.quote.as_str()).collect();
        tongue(&quotes.join("\n"))
    };
    let tongues: Vec<Tongue> = lists.iter().map(said).collect();
    let is_double = |at: usize| {
        let same = |other: &usize| {
            let long = lists[at].len();
            long >= least && lists[*other].len() == long && tongues[*other] != tongues[at]
        };
        let better = |other: usize| tongues[other] == own || (tongues[at] != own && other < at);
        (0..lists.len()).filter(same).any(better)
    };
    (0..lists.len()).map(|at| !is_double(at)).collect()
}

/// An item that only sorts what stands below it.
struct Group {
    indent: usize,
    lead: String,
    /// How far its own items are indented.
    inner: Option<usize>,
}

#[derive(Default)]
struct Reader {
    lists: Vec<Vec<Leftover>>,
    marked: Vec<Leftover>,
    /// The heading that says that the list below it is open.
    open: Option<String>,
    group: Option<Group>,
    /// The last list holds items that each say themselves that they are open.
    is_labelled: bool,
    /// Whether details can follow, and how many did.
    details: Option<usize>,
}

impl Reader {
    fn take(&mut self, indent: usize, text: &str) {
        let item = list_item(text);
        let own = title::read(item.unwrap_or(text));
        match own.state {
            Some((stage @ (Stage::Planned | Stage::Idea), Reason::Marked)) => {
                self.details = None;
                self.marked
                    .extend(leftover("", own.name).map(|found| Leftover {
                        stage,
                        labels: own.labels,
                        weight: own.weight,
                        ..found
                    }));
                return;
            }
            Some((Stage::Done | Stage::Dropped, _)) => return,
            // `[WIP] Search` is mostly the title of a conversation.
            _ => {}
        }
        match item {
            Some(item) => self.item(indent, item),
            // An item can go on in the next line.
            None if indent > 1 && self.open.is_some() => self.detail(text),
            None => self.heading(text),
        }
    }

    fn heading(&mut self, text: &str) {
        self.group = None;
        self.is_labelled = false;
        self.details = None;
        // "**Not done:** the import" is heading and content in one.
        if let Some((label, rest)) = labelled(text)
            && has_open(label)
            && !rest.is_empty()
        {
            self.lists.push(leftover("", text).into_iter().collect());
            self.open = None;
            return;
        }
        let is_lead = text.starts_with('#') || plain(text).ends_with([':', '：']);
        self.open = (is_lead && is_heading(text) && has_open(text)).then(|| plain(text));
        self.lists.push(Vec::new());
    }

    fn item(&mut self, indent: usize, item: &str) {
        if let Some(group) = self.group.as_mut().filter(|group| indent > group.indent) {
            if *group.inner.get_or_insert(indent) == indent {
                let lead = group.lead.clone();
                self.add(&lead, item);
            } else {
                self.detail(item);
            }
            return;
        }
        if indent > 1 {
            return self.detail(item);
        }
        self.group = None;
        self.details = None;
        let label = labelled(item);
        if let Some(label) = sorts(item)
            && (self.open.is_some() || has_open(label))
        {
            self.group = Some(Group {
                indent,
                lead: plain(label),
                inner: None,
            });
            return;
        }
        match (label, self.open.clone()) {
            (Some((label, rest)), None) if has_open(label) && !rest.is_empty() => {
                if !self.is_labelled {
                    self.lists.push(Vec::new());
                    self.is_labelled = true;
                }
                self.add("", item);
            }
            (_, Some(lead)) => self.add(&lead, item),
            _ => {}
        }
    }

    fn add(&mut self, lead: &str, item: &str) {
        self.details = None;
        if describes(item) {
            return;
        }
        if let Some(found) = leftover(lead, item) {
            if self.lists.is_empty() {
                self.lists.push(Vec::new());
            }
            if let Some(list) = self.lists.last_mut() {
                list.push(found);
            }
            self.details = Some(0);
        }
    }

    /// Explains the item above it.
    fn detail(&mut self, text: &str) {
        let last = self.lists.last_mut().and_then(|list| list.last_mut());
        let (Some(last), Some(count)) = (last, self.details.as_mut()) else {
            return;
        };
        let text = wording::beyond("", &plain(text));
        if *count < MAX_DETAILS && !text.is_empty() {
            *count += 1;
            if !last.note.is_empty() {
                last.note.push('\n');
            }
            last.note.push_str(&text);
        }
    }
}

/// The label of an item that has nothing but one, and says only what kind of
/// thing follows: "What you have to decide:".
fn sorts(item: &str) -> Option<&str> {
    let label = match labelled(item) {
        Some((label, "")) => label,
        Some(_) => return None,
        None => item.strip_suffix([':', '：'])?,
    };
    let name = plain(label);
    let name = name.trim_end_matches([':', '：']);
    (subject(name).is_none() || name.ends_with('的')).then_some(label)
}

/// Whether an item says how things are, and not what is to be done: "There is
/// an overview at the top of the plan". In doubt, it is something to do.
fn describes(item: &str) -> bool {
    // MATCHED: words for how things are.
    const THERE_IS: &[&str] = &[
        "有一份",
        "有一张",
        "有一节",
        "there is a",
        "there are",
        "es gibt",
    ];
    const SEE: &[&str] = &["见", "详见", "参见", "see ", "siehe "];
    const OVER: &[&str] = &["已经", "无需", "不用", "already", "bereits"];
    // MATCHED: words for what is missing.
    const MISSING: &[&str] = &[
        "还", "但", "没", "未", "缺", "要", "再", "but", "not ", "no ", "still", "yet", "missing",
        "need", "should", "aber", "nicht", "noch", "fehlt", "kein", "soll",
    ];
    let text = plain(item).to_lowercase();
    let has = |words: &[&str]| words.iter().any(|word| text.contains(word));
    let begins = SEE.iter().any(|word| text.starts_with(word));
    (begins || has(THERE_IS) || has(OVER)) && !has(MISSING)
}

/// Whether a line announces a list and nothing else. "Restarting did not help.
/// Next, please:" introduces instructions for the user instead. Chinese
/// characters say about as much as two letters.
fn is_heading(text: &str) -> bool {
    let text = plain(text);
    let length: usize = text.chars().map(|c| if c.is_ascii() { 1 } else { 2 }).sum();
    length <= MAX_HEADING && !text.contains(['。', '！', '？']) && !text.contains(". ")
}

/// `- text`, `* text` or `1. text`.
pub(super) fn list_item(text: &str) -> Option<&str> {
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
pub(super) fn labelled(text: &str) -> Option<(&str, &str)> {
    let (label, rest) = text.strip_prefix("**")?.split_once("**")?;
    let colon = |c| c == ':' || c == '：';
    if label.ends_with(colon) || rest.starts_with(colon) {
        return Some((label, rest.trim_start_matches([':', '：', ' '])));
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    fn found(reply: &str) -> Vec<Leftover> {
        in_reply(reply, Tongue::Chinese).concat()
    }

    fn titles(reply: &str) -> Vec<String> {
        found(reply).into_iter().map(|item| item.title).collect()
    }

    #[test]
    fn takes_lists_whose_heading_says_open() {
        let reply = "都改好了。\n\n## 验证\n- 单元测试通过\n\n## 还没做的\n\
            - **登录页布局**：需要先定方案\n  - 细节一\n- 懒加载没有反馈。以后加骨架屏\n\n\
            ## 用法\n1. 打开页面\n";
        assert_eq!(titles(reply), ["登录页布局", "懒加载没有反馈"]);
        let notes: Vec<_> = found(reply).into_iter().map(|item| item.note).collect();
        assert_eq!(notes, ["需要先定方案\n细节一", "以后加骨架屏"]);
        let reply =
            "Done.\n\nNext steps:\n1. Wire up `mail.rs`. It needs a key\n2. Docs\n\nBye.\n- x";
        assert_eq!(titles(reply), ["Wire up mail.rs", "Docs"]);
    }

    #[test]
    fn takes_a_label_with_its_own_text() {
        let reply = "- **Tests:** green\n- **Not done yet:** the import of [old files](a.md).\n";
        assert_eq!(titles(reply), ["the import of old files"]);
        // The label says what it is about, and when.
        let reply =
            "- **深色模式的图标，以后再说**：等设计稿\n- **Dark icons (for later):** wait\n";
        assert_eq!(titles(reply), ["深色模式的图标", "Dark icons"]);
        assert_eq!(found(reply)[0].note, "以后再说：等设计稿");
    }

    #[test]
    fn a_heading_that_only_sorts_is_no_card() {
        let reply = "## 还没做\n\n- **你需要决定的：**\n  - 导出用哪种格式\n    - CSV 最简单\n\
            \x20 - 保留多少天的记录\n- **登录页布局**：\n  - 窄屏放不下\n- 还没验证的：\n  - 打印小票\n";
        assert_eq!(
            titles(reply),
            [
                "导出用哪种格式",
                "保留多少天的记录",
                "登录页布局",
                "打印小票"
            ]
        );
        assert_eq!(found(reply)[0].lead, "你需要决定的：");
        assert_eq!(found(reply)[2].note, "窄屏放不下");
    }

    #[test]
    fn an_explanation_is_nothing_to_do() {
        let reply = "## `TODO.md` 的结构\n- 计划最上面有一份总表\n- 每条一个方框\n\n\
            ## 下一步\n- 计划最上面有一份总表\n- 见 `docs/PLAN.md`\n- 导出已经能用\n\
            - 登录已经能用，还缺找回密码\n- 好的\n";
        assert_eq!(titles(reply), ["登录已经能用，还缺找回密码"]);
    }

    #[test]
    fn a_list_in_two_languages_is_one() {
        let reply = "## 还没做的\n- 导出订单\n- 打印小票\n\n\
            ## Not done yet\n- Export the orders\n- Print a receipt\n";
        assert_eq!(titles(reply), ["导出订单", "打印小票"]);
        let english = in_reply(reply, Tongue::English).concat();
        assert_eq!(english[0].title, "Export the orders");
        // Two different lists in one language are two lists.
        let reply = "Not done yet:\n- Export the orders\n\nNext steps:\n- Print a receipt\n";
        assert_eq!(titles(reply).len(), 2);
    }

    #[test]
    fn takes_lines_with_a_mark_in_any_language() {
        let reply = "都好了。\n\n- [todo-UI] 登录页布局\n- [idea] 换个图标\n[next] Zertifikat\n\
            [WIP] 看板 那个会话来问版本\n\
            - [done] 导出\n- `[todo]` 是标记的写法\n- [docs](a.md)\n- [api] 说明\n";
        let found = found(reply);
        assert_eq!(found[0].labels, ["UI"]);
        let stages: Vec<_> = found.iter().map(|item| item.stage).collect();
        assert_eq!(stages, [Stage::Planned, Stage::Idea, Stage::Planned]);
        assert_eq!(titles(reply), ["登录页布局", "换个图标", "Zertifikat"]);
    }

    #[test]
    fn ignores_instructions_for_the_user() {
        let reply = "重启意义不大。下一步请他：\n- 关机\n- 拔掉电源\n\n\
            Please enter the password there. It does the remaining work:\n- restart\n";
        assert_eq!(found(reply), []);
    }

    #[test]
    fn ignores_running_text_code_and_tables() {
        let reply = "后续计划不变。\n```\n# TODO\n- a\n```\n| 还没做 | x |\n- 普通的一条\n";
        assert_eq!(found(reply), []);
    }
}
