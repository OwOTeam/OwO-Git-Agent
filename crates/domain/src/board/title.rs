//! Reads marks such as `[done]` or `[WIP-backend]` that people put in front of
//! the title of a conversation. They are the most reliable sign there is,
//! because the user wrote them.
//!
//! A mark is `[state-area-detail]`. The words for the state are English in
//! every language of the interface, so there is only one way to write them.
//! Everything else in the brackets is a label. Exclamation marks say how
//! important it is, as in `[!!review]`, `[WIP-!backend]` or just `[!!!]`.

use super::labels::{same, weigh, write};
use super::{Reason, Stage};

/// Longer brackets are part of a sentence.
pub(super) const MAX_MARK: usize = 60;
pub(super) const MAX_LABELS: usize = 4;
pub(super) const LABEL_CHARS: usize = 24;
pub(super) const SEPARATORS: [char; 6] = ['-', '/', ',', '|', '+', ':'];

// MATCHED: one word each, in small letters and without signs. Never translate these.
const STATES: &[(&[&str], Stage, Reason)] = &[
    (
        &[
            "deprecated",
            "dropped",
            "abandoned",
            "cancelled",
            "canceled",
            "rejected",
            "obsolete",
            "superseded",
            "duplicate",
            "wontfix",
        ],
        Stage::Dropped,
        Reason::Marked,
    ),
    (
        &[
            "paused",
            "undone",
            "onhold",
            "postponed",
            "deferred",
            "parked",
            "later",
        ],
        Stage::Planned,
        Reason::Paused,
    ),
    (&["archived", "archive"], Stage::Archived, Reason::Marked),
    (
        &["review", "needreview", "needsreview", "inreview"],
        Stage::Review,
        Reason::Marked,
    ),
    (
        &["waiting", "blocked", "pending"],
        Stage::Doing,
        Reason::Waiting,
    ),
    (
        &["wip", "doing", "inprogress", "started", "active", "testing"],
        Stage::Doing,
        Reason::Marked,
    ),
    (
        &["todo", "planned", "plan", "next", "backlog", "queued"],
        Stage::Planned,
        Reason::Marked,
    ),
    (
        &["idea", "maybe", "someday", "proposal"],
        Stage::Idea,
        Reason::Marked,
    ),
    (
        &[
            "done",
            "finished",
            "completed",
            "shipped",
            "released",
            "merged",
            "deployed",
            "fixed",
            "resolved",
            "closed",
        ],
        Stage::Done,
        Reason::Marked,
    ),
];

/// A title without its marks, and what they say.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Title<'a> {
    /// `None` without a mark, or if it names no state, as in `[backend]`.
    pub state: Option<(Stage, Reason)>,
    /// With their exclamation marks.
    pub labels: Vec<String>,
    /// How important the marks say it is, apart from the labels.
    pub weight: u8,
    pub name: &'a str,
}

/// What a part of a mark is. The words are as the user wrote them.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Part<'a> {
    State(&'a str, (Stage, Reason)),
    /// Exclamation marks on their own.
    Weight(&'a str),
    Label(&'a str),
}

/// Splits `[done-backend] Choose a stack` into its meaning and the rest.
pub fn read(title: &str) -> Title<'_> {
    let mut found = Title {
        name: title.trim(),
        ..Title::default()
    };
    // `[WIP][backend] Search` works, too.
    while let Some((mark, rest)) = bracket(found.name) {
        found.add(mark);
        found.name = rest;
    }
    found
}

/// The parts of what stands between two brackets.
pub(super) fn parts(mark: &str) -> Vec<Part<'_>> {
    // Where each piece begins and ends.
    let mut places: Vec<(usize, usize)> = Vec::new();
    let mut start = 0;
    for (at, sign) in mark.match_indices(SEPARATORS) {
        places.push((start, at));
        start = at + sign.len();
    }
    places.push((start, mark.len()));
    places.retain(|(start, end)| !mark[*start..*end].trim().is_empty());

    let mut found = Vec::new();
    let mut places = places.into_iter().peekable();
    while let Some((start, end)) = places.next() {
        let part = mark[start..end].trim();
        // `on-hold` and `in-progress` are one word in two pieces.
        let pair = places.peek().map(|(_, end)| mark[start..*end].trim());
        if let Some(words) = pair
            && let Some(state) = state(words)
        {
            places.next();
            found.push(Part::State(words, state));
        } else if let Some(state) = state(part) {
            found.push(Part::State(part, state));
        } else if let Some((first, label)) = part.split_once(' ')
            && let Some(state) = state(first)
        {
            found.push(Part::State(first, state));
            found.push(Part::Label(label.trim()));
        } else if is_weight(part) {
            found.push(Part::Weight(part));
        } else {
            found.push(Part::Label(part));
        }
    }
    found
}

impl Title<'_> {
    /// The column once the box of the line is ticked, too. That is as good as
    /// `[done]`: it ends `[WIP]`, and `[archived]` still says more.
    pub(super) fn ticked(&self) -> Stage {
        match self.state {
            Some((stage @ (Stage::Archived | Stage::Dropped), _)) => stage,
            _ => Stage::Done,
        }
    }

    fn add(&mut self, mark: &str) {
        for part in parts(mark) {
            match part {
                Part::State(words, state) => {
                    self.weight = self.weight.max(weigh(words).0);
                    self.decide(state);
                }
                Part::Weight(signs) => self.weight = self.weight.max(weigh(signs).0),
                Part::Label(text) => self.label(text),
            }
        }
    }

    /// The first state counts, as in `[paused-undone]`. Only two are stronger:
    /// `[done-archived]` is put away, and `[done-deprecated]` was given up.
    fn decide(&mut self, state: (Stage, Reason)) {
        let strength = |stage| match stage {
            Stage::Dropped => 3,
            Stage::Archived => 2,
            _ => 1,
        };
        let before = self.state.map_or(0, |(stage, _)| strength(stage));
        if strength(state.0) > before {
            self.state = Some(state);
        }
    }

    fn label(&mut self, text: &str) {
        let (weight, name) = weigh(text);
        let label = write(weight, name);
        if let Some(known) = self.labels.iter_mut().find(|other| same(other, &label)) {
            // Said twice, the more important one counts.
            if weigh(known).0 < weight {
                *known = label;
            }
        } else if self.labels.len() < MAX_LABELS {
            self.labels.push(label);
        } else {
            // There is no room for the name, but it is as important as it says.
            self.weight = self.weight.max(weight);
        }
    }
}

/// The meaning of one word, however it is written: `WIP`, `on hold`, `won't fix`.
fn state(word: &str) -> Option<(Stage, Reason)> {
    let word: String = word
        .chars()
        .filter(|c| c.is_alphanumeric())
        .flat_map(char::to_lowercase)
        .collect();
    let fits = |(words, _, _): &&(&[&str], Stage, Reason)| words.contains(&word.as_str());
    let (_, stage, reason) = STATES.iter().find(fits)?;
    Some((*stage, *reason))
}

/// The brackets at the beginning and what follows. Chinese keyboards also
/// write `【】`.
pub(super) fn bracket(text: &str) -> Option<(&str, &str)> {
    let (mark, rest) = match text.strip_prefix('[') {
        Some(inner) => inner.split_once(']')?,
        None => text.strip_prefix('【')?.split_once('】')?,
    };
    let is_mark = (mark.contains(char::is_alphanumeric) || is_weight(mark))
        && mark.chars().count() <= MAX_MARK
        // A link in Markdown, or a title that is nothing but brackets.
        && !rest.starts_with('(')
        && !rest.trim().is_empty();
    is_mark.then(|| (mark, rest.trim()))
}

fn is_weight(mark: &str) -> bool {
    !mark.is_empty() && weigh(mark).1.is_empty()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn exclamation_marks_can_stand_anywhere_in_a_mark() {
        for (title, weight, labels, name) in [
            ("[!!!] Pay", 3, "", "Pay"),
            ("【！！】支付", 2, "", "支付"),
            ("[!!!review] Pay", 3, "", "Pay"),
            ("[!on-hold-api] Pay", 1, "api", "Pay"),
            ("[WIP-!!backend] Pay", 0, "!!backend", "Pay"),
            ("[WIP !!!!!backend][！Backend] Pay", 0, "!!!backend", "Pay"),
            ("[!api][!!API] Pay", 0, "!!API", "Pay"),
            ("[a-b-c-d-!!e] Pay", 2, "a b c d", "Pay"),
            ("[!!!]", 0, "", "[!!!]"),
            ("[!] [x] Pay", 1, "x", "Pay"),
            ("Pay now!!", 0, "", "Pay now!!"),
        ] {
            let found = read(title);
            assert_eq!(
                (found.weight, found.labels.join(" ").as_str(), found.name),
                (weight, labels, name),
                "{title}"
            );
        }
    }

    #[test]
    fn the_state_decides_and_the_rest_are_labels() {
        use Reason::{Marked, Paused, Waiting};
        use Stage::{Archived, Doing, Done, Dropped, Idea, Planned, Review};
        for (title, state, labels, name) in [
            ("[done] Logo", Some((Done, Marked)), "", "Logo"),
            (
                "[done-DESIGN-UserSystem]用户系统",
                Some((Done, Marked)),
                "DESIGN UserSystem",
                "用户系统",
            ),
            (
                "[WIP-backend] 看板",
                Some((Doing, Marked)),
                "backend",
                "看板",
            ),
            (
                "[waiting-deploy] 网关",
                Some((Doing, Waiting)),
                "deploy",
                "网关",
            ),
            ("[paused-undone] Mail", Some((Planned, Paused)), "", "Mail"),
            (
                "[done-deprecated] Port",
                Some((Dropped, Marked)),
                "",
                "Port",
            ),
            ("【Done】导入", Some((Done, Marked)), "", "导入"),
            ("[review-api] Page", Some((Review, Marked)), "api", "Page"),
            ("[need-review] Page", Some((Review, Marked)), "", "Page"),
            ("[Needs review] Page", Some((Review, Marked)), "", "Page"),
            ("[!!review] Page", Some((Review, Marked)), "", "Page"),
            ("[archived] Page", Some((Archived, Marked)), "", "Page"),
            (
                "[!archive-api] Page",
                Some((Archived, Marked)),
                "api",
                "Page",
            ),
            ("[done-archived] Page", Some((Archived, Marked)), "", "Page"),
            ("[archived-WIP] Page", Some((Archived, Marked)), "", "Page"),
            (
                "[archived-deprecated] Page",
                Some((Dropped, Marked)),
                "",
                "Page",
            ),
            ("[on-hold/API] a", Some((Planned, Paused)), "API", "a"),
            ("[In Progress] a", Some((Doing, Marked)), "", "a"),
            ("[won't fix] a", Some((Dropped, Marked)), "", "a"),
            ("[WIP P1] a", Some((Doing, Marked)), "P1", "a"),
            ("[idea][ui][UI] a", Some((Idea, Marked)), "ui", "a"),
            // A mark without a state is still a mark.
            ("[backend] Paging", None, "backend", "Paging"),
            ("[等待部署] 网关", None, "等待部署", "网关"),
        ] {
            let found = read(title);
            assert_eq!(
                (found.state, found.labels.join(" ").as_str(), found.name),
                (state, labels, name),
                "{title}"
            );
        }
    }

    #[test]
    fn leaves_other_brackets_alone() {
        for title in [
            "Abandoned carts",
            "[unfinished",
            "[] a",
            "[docs](a.md) are old",
            "[done]",
            "",
        ] {
            let found = read(title);
            assert_eq!((found.state, found.name), (None, title));
            assert!(found.labels.is_empty(), "{title}");
        }
    }

    /// Agents of other people rely on this table.
    #[test]
    fn the_skill_for_users_explains_the_same_marks() {
        const TEXT: &str =
            include_str!("../../../../skills/work-with-owo-git-agent/references/board.md");
        let columns = [
            ("| Ideas |", Stage::Idea),
            ("| Planned |", Stage::Planned),
            ("| In progress |", Stage::Doing),
            ("| To review |", Stage::Review),
            ("| Done |", Stage::Done),
            ("| Archive", Stage::Archived),
            ("| Given up", Stage::Dropped),
        ];
        for (start, stage) in columns {
            let row = TEXT.lines().find(|line| line.starts_with(start)).unwrap();
            let words: Vec<&str> = row.split('`').skip(1).step_by(2).collect();
            assert!(words.len() > 1, "{row}");
            for word in words {
                let title = format!("[{word}-api] Search");
                let found = read(&title);
                assert_eq!(found.state.map(|state| state.0), Some(stage), "{word}");
                assert_eq!(found.labels, ["api"], "{word}");
            }
        }
    }
}
