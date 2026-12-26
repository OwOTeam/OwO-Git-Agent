//! Reads plans and to-do lists that a project keeps as files. A list becomes
//! one card for each box, a plan becomes one card with its steps.

use std::collections::BTreeMap;

use super::plain::{plain, unbracketed};
use super::relabel::relabel;
use super::shelf::{Candidate, Kind};
use super::{Finding, Origin, Paper, Reason, Stage, shorten, title};
use crate::diff::fingerprint;

pub(super) const TITLE_CHARS: usize = 60;
const NOTE_CHARS: usize = 400;
const STEP_CHARS: usize = 160;
/// Steps of a plan that are named. The numbers say how many there are.
const MAX_STEPS: usize = 40;
/// More boxes than this are steps, whatever the file is called.
const MAX_CARDS: usize = 150;

/// One box in a file.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Item {
    /// Counted from one.
    pub line: usize,
    pub ticked: bool,
    pub text: String,
    /// Open boxes further inside.
    pub steps: Vec<String>,
}

/// The boxes of a text. Boxes inside of another one belong to it.
pub fn items(text: &str) -> Vec<Item> {
    let mut items: Vec<Item> = Vec::new();
    // How far the last box of its own is moved in. A heading begins anew.
    let mut outer: Option<usize> = None;
    let mut in_code = false;
    for (index, line) in text.lines().enumerate() {
        let start = line.trim_start();
        if start.starts_with("```") || start.starts_with("~~~") {
            in_code = !in_code;
            continue;
        }
        if start.starts_with('#') && !in_code {
            outer = None;
        }
        let Some((ticked, words)) = (!in_code).then(|| tick_box(start)).flatten() else {
            continue;
        };
        // A tab is as good as some spaces.
        let indent: usize = line[..line.len() - start.len()]
            .chars()
            .map(|c| if c == '\t' { 4 } else { 1 })
            .sum();
        if let Some(parent) = items
            .last_mut()
            .filter(|_| outer.is_some_and(|outer| indent > outer))
        {
            if !ticked {
                parent.steps.push(shorten(&plain(words), STEP_CHARS));
            }
            continue;
        }
        outer = Some(indent);
        items.push(Item {
            line: index + 1,
            ticked,
            text: words.trim().to_owned(),
            steps: Vec::new(),
        });
    }
    items
}

/// `- [ ] text`, `* [x] text` or `1. [ ] text`.
pub(super) fn tick_box(line: &str) -> Option<(bool, &str)> {
    let digits = line.bytes().take_while(u8::is_ascii_digit).count();
    let rest = match digits {
        0 => line.strip_prefix(['-', '*', '+'])?,
        _ => line[digits..].strip_prefix(['.', ')'])?,
    };
    let rest = rest.strip_prefix(' ')?.trim_start();
    let (ticked, words) = match rest.get(..3)? {
        "[ ]" => (false, &rest[3..]),
        "[x]" | "[X]" => (true, &rest[3..]),
        _ => return None,
    };
    let words = words.strip_prefix([' ', '\t'])?;
    (!words.trim().is_empty()).then_some((ticked, words))
}

/// The same line with its box ticked or cleared. `None` if it has none.
pub fn tick(line: &str, ticked: bool) -> Option<String> {
    let start = line.trim_start();
    tick_box(start)?;
    let at = line.len() - start.len() + start.find('[')?;
    let sign = if ticked { 'x' } else { ' ' };
    Some(format!("{}[{sign}]{}", &line[..at], &line[at + 3..]))
}

/// A line in a file, before and after its labels are changed.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Labelled {
    /// Counted from one.
    pub line: usize,
    pub old: String,
    pub new: String,
    /// The id of the card from then on: it comes from the words of the line.
    pub card: String,
    /// All cards of the file that get another id by it, from the old one to the
    /// new one.
    pub moved: BTreeMap<String, String>,
}

/// Writes labels into the line of a card. For a plan, that is its heading.
/// `None` if the card is not in the file, or the file has no heading.
pub fn labelled(file: &Candidate, text: &str, card: &str, labels: &[String]) -> Option<Labelled> {
    let ids = |text: &str| read(file, text, |_| String::new());
    let findings = ids(text);
    let index = findings.iter().position(|finding| finding.id == card)?;
    let line = match findings[index].file.as_ref()?.line {
        Some(line) => line,
        None => heading(text)?.0,
    };
    let old = text.lines().nth(line - 1)?;
    // The words of a box begin behind the box, those of a heading behind `# `.
    let words = match tick_box(old.trim_start()) {
        Some((_, words)) => words,
        None => old.strip_prefix("# ")?,
    };
    let (words, end) = (words.trim(), old.trim_end().len());
    let relabelled = relabel(words, labels);
    let new = format!("{}{relabelled}{}", &old[..end - words.len()], &old[end..]);
    let lines = text.lines().enumerate();
    let lines = lines.map(|(index, other)| if index + 1 == line { &new } else { other });
    let after = lines.collect::<Vec<&str>>().join("\n");
    // Lines with the same words are told apart by their order, so the others
    // can get another id, too.
    let later = ids(&after);
    let moved = findings.iter().zip(&later);
    let moved = moved.filter(|(before, after)| before.id != after.id);
    let moved = moved.map(|(before, after)| (before.id.clone(), after.id.clone()));
    let moved = moved.collect();
    Some(Labelled {
        line,
        old: old.to_owned(),
        card: later.get(index)?.id.clone(),
        moved,
        new,
    })
}

/// The number and the words of the first heading.
fn heading(text: &str) -> Option<(usize, &str)> {
    let mut in_code = false;
    let mut lines = text.lines().enumerate();
    lines.find_map(|(index, line)| {
        if line.trim_start().starts_with("```") {
            in_code = !in_code;
        }
        let words = line.strip_prefix("# ").filter(|_| !in_code)?;
        Some((index + 1, words))
    })
}

/// What a file says. `at` gives the time of a line, counted from one.
pub fn read(file: &Candidate, text: &str, at: impl Fn(Option<usize>) -> String) -> Vec<Finding> {
    let items = items(text);
    if file.kind == Kind::List && !items.is_empty() && items.len() <= MAX_CARDS {
        return listed(file, items, at);
    }
    vec![planned(file, text, &items, at(None))]
}

fn listed(
    file: &Candidate,
    items: Vec<Item>,
    at: impl Fn(Option<usize>) -> String,
) -> Vec<Finding> {
    let mut findings: Vec<Finding> = Vec::new();
    for item in items {
        let words = title::read(&item.text);
        let (name, more) = headline(words.name);
        let (stage, reason) = match words.state {
            _ if item.ticked => (words.ticked(), Reason::Ticked),
            Some(state) => state,
            None => (Stage::Planned, Reason::Listed),
        };
        let seed = format!("file {}\n{}", file.path, unbracketed(&item.text));
        let same = |id: &String| findings.iter().any(|other| other.id == *id);
        // The same words can be there twice.
        let ids = (0..).map(|again| fingerprint(format!("{seed}\n{again}").as_bytes()));
        let id = ids.into_iter().find(|id| !same(id)).unwrap_or_default();
        findings.push(Finding {
            id,
            title: shorten(&name, TITLE_CHARS),
            note: shorten(&more, NOTE_CHARS),
            stage,
            origin: Origin::File,
            reason: Some(reason),
            labels: words.labels,
            weight: words.weight,
            open_steps: if item.ticked { Vec::new() } else { item.steps },
            sources: Vec::new(),
            file: Some(Paper {
                path: file.path.clone(),
                line: Some(item.line),
                done: 0,
                all: 0,
            }),
            unsorted: false,
            finished: Vec::new(),
            at: at(Some(item.line)),
        });
    }
    findings
}

/// `**Name**: what it is about` is a title and a note.
fn headline(text: &str) -> (String, String) {
    let bold = text
        .strip_prefix("**")
        .and_then(|rest| rest.split_once("**"));
    let Some((name, rest)) = bold.filter(|(name, _)| !name.trim().is_empty()) else {
        // What does not fit into the title can still be read on the card.
        let all = plain(text);
        let long = all.chars().count() > TITLE_CHARS;
        return (all.clone(), if long { all } else { String::new() });
    };
    let rest = rest.trim_start_matches([':', '：', ' ', '-', '–', '—']);
    let name = plain(name);
    (name.trim_end_matches([':', '：']).to_owned(), plain(rest))
}

fn planned(file: &Candidate, text: &str, items: &[Item], at: String) -> Finding {
    let file_name = file.path.rsplit('/').next().unwrap_or(&file.path);
    let words = title::read(heading(text).map_or(file_name, |(_, words)| words));
    let done = items.iter().filter(|item| item.ticked).count();
    let (stage, reason) = match words.state {
        Some(state) => state,
        None if items.is_empty() => (Stage::Idea, Reason::Unsorted),
        None if done == items.len() => (Stage::Done, Reason::Ticked),
        None if done > 0 => (Stage::Doing, Reason::Begun),
        None => (Stage::Planned, Reason::Listed),
    };
    let open = items.iter().filter(|item| !item.ticked);
    Finding {
        id: fingerprint(format!("file {}", file.path).as_bytes()),
        title: shorten(&plain(words.name), TITLE_CHARS),
        note: String::new(),
        stage,
        origin: Origin::File,
        reason: Some(reason),
        labels: words.labels,
        weight: words.weight,
        open_steps: open
            .take(MAX_STEPS)
            .map(|item| shorten(&plain(&item.text), STEP_CHARS))
            .collect(),
        sources: Vec::new(),
        file: Some(Paper {
            path: file.path.clone(),
            line: None,
            done,
            all: items.len(),
        }),
        unsorted: reason == Reason::Unsorted,
        finished: Vec::new(),
        at,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn file(path: &str) -> Candidate {
        super::super::shelf::candidates(&[path.to_owned()]).remove(0)
    }

    fn found(path: &str, text: &str) -> Vec<Finding> {
        read(&file(path), text, |line| format!("line {line:?}"))
    }

    #[test]
    fn every_box_of_a_list_is_a_card() {
        let text = "# To do\n\nSome words.\n\n- [ ] **Export**: as a spreadsheet\n  - [ ] choose columns\n  \
            - [x] ask Ann\n  - a remark\n- [x] Sort the `list`\n* [ ] [WIP-api] Paging\n1. [ ] [idea] Themes\n\
            - no box\n```\n- [ ] code\n```\n- [ ]\n- [docs](a.md)\n";
        let cards = found("TODO.md", text);
        let short = |card: &Finding| {
            let line = card.file.as_ref().unwrap().line.unwrap();
            (line, card.title.clone(), card.stage, card.reason.unwrap())
        };
        assert_eq!(
            cards.iter().map(short).collect::<Vec<_>>(),
            [
                (5, "Export".to_owned(), Stage::Planned, Reason::Listed),
                (9, "Sort the list".to_owned(), Stage::Done, Reason::Ticked),
                (10, "Paging".to_owned(), Stage::Doing, Reason::Marked),
                (11, "Themes".to_owned(), Stage::Idea, Reason::Marked),
            ]
        );
        assert_eq!(cards[0].note, "as a spreadsheet");
        assert_eq!(cards[0].open_steps, ["choose columns"]);
        assert_eq!(cards[0].at, "line Some(5)");
        assert_eq!(cards[2].labels, ["api"]);
        let marks = found(
            "TODO.md",
            "- [ ] Explain `[review]`\n  - [ ] write [done] in [docs](a.md)\n",
        );
        assert_eq!(marks[0].title, "Explain [review]");
        assert_eq!(marks[0].open_steps, ["write [done] in docs"]);
        // Another place or a tick changes nothing about which card it is.
        let moved = found("TODO.md", "- [x] **Export**: as a spreadsheet\n");
        assert_eq!((&moved[0].id, moved[0].stage), (&cards[0].id, Stage::Done));
        let words = "many words ".repeat(9);
        let long = found("TODO.md", &format!("- [ ] {words}"));
        assert!(long[0].title.ends_with('…') && long[0].note == words.trim());
        let twice = found("TODO.md", "- [ ] Test\n- [ ] Test\n");
        assert_ne!(twice[0].id, twice[1].id);
    }

    #[test]
    fn a_plan_is_one_card_with_its_progress() {
        let progress = |text: &str| {
            let mut cards = found("docs/PLAN.md", text);
            assert_eq!(cards.len(), 1);
            let card = cards.remove(0);
            let file = card.file.unwrap();
            assert_eq!(file.line, None);
            (card.title, card.stage, file.done, file.all, card.unsorted)
        };
        let named = |name: &str, stage, done, all| (name.to_owned(), stage, done, all, false);
        let text = "```\n# no\n```\n# A `window`\n\n## One\n- [x] a\n## Two\n  - [ ] b\n- [ ] c\n";
        assert_eq!(progress(text), named("A window", Stage::Doing, 1, 3));
        assert_eq!(
            progress("- [ ] a\n"),
            named("PLAN.md", Stage::Planned, 0, 1)
        );
        assert_eq!(progress("# P\n- [x] a\n"), named("P", Stage::Done, 1, 1));
        let marked = "# [paused] P\n- [x] a\n- [ ] b\n";
        assert_eq!(progress(marked), named("P", Stage::Planned, 1, 2));
        // Without boxes, only the user knows.
        let words = progress("# Ideas for 2027\n\n- faster\n- nicer\n");
        assert_eq!(
            words,
            ("Ideas for 2027".to_owned(), Stage::Idea, 0, 0, true)
        );
    }

    #[test]
    fn a_list_that_is_too_long_becomes_a_plan() {
        let text = "- [ ] step\n".repeat(MAX_CARDS + 1);
        let cards = found("TODO.md", &text);
        assert_eq!((cards.len(), cards[0].open_steps.len()), (1, MAX_STEPS));
    }

    #[test]
    fn ticks_only_the_box() {
        for (line, ticked, new) in [
            ("- [ ] a [ ] b", true, "- [x] a [ ] b"),
            ("\t* [X] ä [x]", false, "\t* [ ] ä [x]"),
            ("  12) [ ] a", true, "  12) [x] a"),
        ] {
            assert_eq!(tick(line, ticked).as_deref(), Some(new));
        }
        for line in ["- a [ ]", "[ ] a", "- [-] a", "- [ ]", ""] {
            assert_eq!(tick(line, true), None, "{line}");
        }
    }

    #[test]
    fn labels_go_into_the_line_of_the_card() {
        let text = "# [WIP] Plan  \n\n  1. [ ] [next-!api] **Pay**: now \n- [x] Sort\n";
        let labels = ["docs".to_owned()];
        let change = |path: &str, text: &str, index: usize| {
            let id = &found(path, text)[index].id;
            labelled(&file(path), text, id, &labels)
        };
        let first = change("TODO.md", text, 0).unwrap();
        assert_eq!(
            (first.line, &first.new[..]),
            (3, "  1. [ ] [next-docs] **Pay**: now ")
        );
        // From then on, the card has the id of the new line.
        let after = text.replace(&first.old, &first.new);
        assert_eq!(found("TODO.md", &after)[0].id, first.card);
        let second = change("TODO.md", text, 1).unwrap();
        assert_eq!((second.line, &second.new[..]), (4, "- [x] [docs] Sort"));
        assert_eq!(labelled(&file("TODO.md"), text, "another", &labels), None);
        // A plan carries them in its heading and keeps its id.
        let path = "docs/plans/pay.md";
        let plan = change(path, text, 0).unwrap();
        assert_eq!((plan.line, &plan.new[..]), (1, "# [WIP-docs] Plan  "));
        assert_eq!(plan.card, found(path, text)[0].id);
        assert_eq!(change(path, "- [ ] one\n", 0), None);
    }
}
