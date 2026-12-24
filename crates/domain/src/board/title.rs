//! Reads marks such as `[done]` or `[等待部署]` that people put in front of the
//! title of a conversation. They are the most reliable sign there is, because
//! the user wrote them.

use super::{Reason, Stage};

/// The first group with a fitting word wins. `paused-undone` rests, and
/// `done-deprecated` was given up.
const MARKS: &[(&[&str], Stage, Reason)] = &[
    (
        &[
            "deprecated",
            "dropped",
            "abandoned",
            "cancelled",
            "canceled",
            "wontfix",
            "废弃",
            "放弃",
            "取消",
            "verworfen",
            "abgebrochen",
        ],
        Stage::Dropped,
        Reason::Marked,
    ),
    (
        &["paused", "undone", "onhold", "暂停", "搁置", "pausiert"],
        Stage::Planned,
        Reason::Paused,
    ),
    (
        &["waiting", "blocked", "等待", "待部署", "阻塞", "wartet"],
        Stage::Doing,
        Reason::Waiting,
    ),
    (
        &["wip", "doing", "进行中", "开发中", "arbeit"],
        Stage::Doing,
        Reason::Marked,
    ),
    (
        &["todo", "planned", "plan", "计划", "待办", "geplant"],
        Stage::Planned,
        Reason::Marked,
    ),
    (
        &["idea", "想法", "灵感", "idee"],
        Stage::Idea,
        Reason::Marked,
    ),
    (
        &["done", "finished", "完成", "fertig", "erledigt"],
        Stage::Done,
        Reason::Marked,
    ),
];

/// Splits `[done-backend] Choose a stack` into its meaning and the rest.
/// Brackets with other words belong to the title.
pub fn read(title: &str) -> (Option<(Stage, Reason)>, &str) {
    let title = title.trim();
    let inner = title
        .strip_prefix('[')
        .and_then(|rest| rest.split_once(']'))
        .or_else(|| {
            title
                .strip_prefix('【')
                .and_then(|rest| rest.split_once('】'))
        });
    let Some((mark, rest)) = inner else {
        return (None, title);
    };
    let mark = mark.to_lowercase();
    let words: Vec<&str> = mark.split(|c: char| !c.is_alphanumeric()).collect();
    let fits = |name: &&str| {
        // Chinese has no spaces between words.
        words.contains(name) || (!name.is_ascii() && mark.contains(*name))
    };
    match MARKS.iter().find(|(names, _, _)| names.iter().any(&fits)) {
        Some((_, stage, reason)) => (Some((*stage, *reason)), rest.trim()),
        None => (None, title),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn knows_the_marks_people_use() {
        for (title, stage, reason, rest) in [
            ("[done] Logo", Stage::Done, Reason::Marked, "Logo"),
            (
                "[done-DESIGN-Users]用户系统",
                Stage::Done,
                Reason::Marked,
                "用户系统",
            ),
            ("[WIP] 看板", Stage::Doing, Reason::Marked, "看板"),
            ("[等待部署] 网关", Stage::Doing, Reason::Waiting, "网关"),
            (
                "[paused-undone] Mail",
                Stage::Planned,
                Reason::Paused,
                "Mail",
            ),
            (
                "[done-deprecated] Port",
                Stage::Dropped,
                Reason::Marked,
                "Port",
            ),
            ("【已完成】导入", Stage::Done, Reason::Marked, "导入"),
            ("[in Arbeit] Suche", Stage::Doing, Reason::Marked, "Suche"),
        ] {
            assert_eq!(read(title), (Some((stage, reason)), rest), "{title}");
        }
    }

    #[test]
    fn leaves_other_brackets_alone() {
        for title in ["[api] Add paging", "Abandoned carts", "[unfinished", ""] {
            assert_eq!(read(title), (None, title));
        }
    }
}
