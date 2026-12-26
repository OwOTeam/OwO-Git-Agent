//! Puts tasks of the board into a to-do list of the project, if the user asks
//! for it. From then on, the file is the only place that has them (ADR-0035).

use std::collections::BTreeMap;

use super::insertion::Insertion;
use super::paper::{TITLE_CHARS, read};
use super::relabel::relabel;
use super::shelf::Candidate;
use super::wording::{Tongue, tongue};
use super::{Board, Card, Finding, Reason, Stage, title};

/// What a list begins with that this program creates.
pub const HEADING: &str = "# TODO\n\n";

/// A task on its way into a file.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Task {
    /// The card that stands for it now. `None` if the user is just typing it.
    pub card: Option<String>,
    /// Where it goes on the board. `None` leaves it to the mark in its title.
    pub stage: Option<Stage>,
    ticked: bool,
    /// Everything behind the box.
    words: String,
    note: String,
}

impl Task {
    pub fn typed(title: &str, stage: Stage) -> Self {
        let marked = title::read(title).state.map(|(stage, _)| stage);
        Task {
            card: None,
            stage: marked.is_none().then_some(stage),
            ticked: is_over(marked.unwrap_or(stage)),
            words: one_line(title),
            note: String::new(),
        }
    }

    pub fn of(card: &Card) -> Self {
        let (name, note) = (one_line(&card.title), one_line(&card.note));
        let colon = match tongue(&name) {
            Tongue::Chinese => "：",
            _ => ": ",
        };
        let words = if note.is_empty() {
            name
        } else if name.chars().count() <= TITLE_CHARS {
            format!("**{}**{colon}{note}", name.replace('*', ""))
        } else {
            // Only the beginning would fit into the title of the card, but
            // without the stars, its note has everything.
            format!("{name}{colon}{note}")
        };
        let signs = "!".repeat(card.more.marked.into());
        let words = match card.more.marked {
            0 => words,
            _ => format!("[{signs}] {words}"),
        };
        Task {
            card: Some(card.id.clone()),
            stage: Some(card.stage),
            ticked: is_over(card.stage),
            words: relabel(&words, &card.labels),
            note,
        }
    }

    pub(super) fn line(&self) -> String {
        let sign = if self.ticked { 'x' } else { ' ' };
        format!("[{sign}] {}", self.words)
    }
}

fn is_over(stage: Stage) -> bool {
    matches!(stage, Stage::Done | Stage::Archived)
}

fn one_line(text: &str) -> String {
    text.split_whitespace().collect::<Vec<&str>>().join(" ")
}

/// What the board reads in these lines. `None` if one of them does not become a
/// card, for example because the list has too many boxes.
pub fn written(findings: &[Finding], lines: &[usize]) -> Option<Vec<Finding>> {
    let at = |line: usize| {
        let stands = |finding: &&Finding| {
            let paper = finding.file.as_ref();
            paper.is_some_and(|paper| paper.line == Some(line))
        };
        findings.iter().find(stands).cloned()
    };
    lines.iter().map(|line| at(*line)).collect()
}

/// The ids that the lines of a list have after new ones came in, from the old
/// ones. A new line takes over the id of one with the same words below it.
pub fn moved(before: &[Finding], after: &[Finding], new: &Insertion) -> BTreeMap<String, String> {
    let line = |finding: &Finding| finding.file.as_ref().and_then(|file| file.line);
    let pairs = before.iter().filter_map(|old| {
        let at = line(old)?;
        let at = if at > new.after {
            at + new.lines.len()
        } else {
            at
        };
        let now = after.iter().find(|finding| line(finding) == Some(at))?;
        (now.id != old.id).then(|| (old.id.clone(), now.id.clone()))
    });
    pairs.collect()
}

/// The open task in the list that says the same.
pub fn known<'a>(file: &Candidate, findings: &'a [Finding], task: &Task) -> Option<&'a Finding> {
    let alone = read(file, &format!("- {}", task.line()), |_| String::new());
    let name = letters(&alone.first()?.title);
    let open = findings.iter().filter(|finding| {
        let is_box = finding
            .file
            .as_ref()
            .is_some_and(|file| file.line.is_some());
        is_box && finding.reason != Some(Reason::Ticked)
    });
    let mut same = open.filter(|finding| !name.is_empty() && letters(&finding.title) == name);
    same.next()
}

/// Whether the note of a task would be gone if the line stands for it.
pub fn loses_note(task: &Task, finding: &Finding) -> bool {
    let there = letters(&format!("{} {}", finding.title, finding.note));
    !there.contains(&letters(&task.note))
}

/// Capitals, spaces and signs make no difference.
fn letters(text: &str) -> String {
    let letters = text.chars().filter(|c| c.is_alphanumeric());
    letters.flat_map(char::to_lowercase).collect()
}

impl Board {
    /// This program has written a list, and every card has the id of its line
    /// there. Without the new places, lines with the same words would change
    /// their cards at the next scan, which goes by their order.
    pub fn follow_lines(&mut self, findings: &[Finding]) {
        for card in &mut self.cards {
            if let Some(line) = findings.iter().find(|one| one.id == card.id) {
                card.file.clone_from(&line.file);
                card.more.seen.clone_from(&line.seen);
            }
        }
    }

    /// A task stands in a file now. Its card there takes over what the user
    /// decided, and the one it had before goes.
    pub fn settle(&mut self, task: &Task, finding: Finding, branch: Option<&str>, now: &str) {
        let id = finding.id.clone();
        let own = |card: &Card| Some(&card.id) == task.card.as_ref();
        let old = self.cards.iter().position(own);
        let old = old.map(|index| self.cards.remove(index));
        // The user decides about it here and now, and not on another branch.
        let away = &mut self.more.away;
        away.retain(|other| !other.is_same(&id, &finding.seen));
        if self.card(&id).is_none() {
            let at = now.to_owned();
            self.cards.push(Card::found(Finding { at, ..finding }));
        }
        let Some(card) = self.cards.iter_mut().find(|card| card.id == id) else {
            return;
        };
        if let Some(stage) = task.stage.filter(|stage| *stage != card.stage) {
            let (title, note) = (card.title.clone(), card.note.clone());
            card.change(&title, &note, stage, now);
        }
        // Without this, it would join the old ticks of the file at once.
        card.more.watched |= card.reason == Some(Reason::Ticked);
        card.more.branch = branch.map(str::to_owned);
        let Some(old) = old else { return };
        let both: Vec<String> = card.labels.iter().chain(&old.labels).cloned().collect();
        card.set_labels(&both);
        card.more.weight = old.more.weight.or(card.more.weight);
        for claim in old.more.claims {
            card.claim(claim);
        }
        card.merged_into = card.merged_into.take().or(old.merged_into);
        self.renumber(&BTreeMap::from([(old.id, id)]));
    }
}

#[cfg(test)]
mod tests {
    use super::super::insertion::insertion;
    use super::super::order::{Suggested, Suggestion};
    use super::super::shelf::candidates;
    use super::super::{Findings, Origin};
    use super::*;

    const NOW: &str = "2026-12-25";

    fn list() -> Candidate {
        candidates(&["TODO.md".to_owned()]).remove(0)
    }

    fn reads(text: &str) -> Vec<Finding> {
        read(&list(), text, |_| String::new())
    }

    fn card(id: &str, title: &str, note: &str, stage: Stage) -> Card {
        Card::manual(id.to_owned(), title, note, stage, NOW)
    }

    fn advised(ids: &[&str]) -> Option<Suggestion> {
        let one = |id: &&str| Suggested {
            id: (*id).to_owned(),
            reason: String::new(),
        };
        Some(Suggestion {
            at: NOW.to_owned(),
            cards: ids.iter().map(one).collect(),
        })
    }

    /// The text with the tasks in it, as the engine writes it.
    fn put(text: &str, tasks: &[Task]) -> (String, Insertion) {
        let new = insertion(text, tasks);
        let mut lines: Vec<String> = text.lines().map(str::to_owned).collect();
        lines.splice(new.after..new.after, new.lines.clone());
        (lines.join("\n"), new)
    }

    #[test]
    fn the_board_reads_what_was_written() {
        let mut marked = card(
            "a",
            "[!!-api] Sort *by* date",
            "First line\nsecond",
            Stage::Doing,
        );
        marked.set_labels(&["api".to_owned(), "!ui".to_owned()]);
        let long = "word ".repeat(20);
        let tasks = [
            Task::of(&marked),
            Task::of(&card("b", "整理列表", "先看旧的", Stage::Done)),
            Task::of(&card("c", &long, "and a note", Stage::Idea)),
            Task::of(&card("d", "Alone", "", Stage::Archived)),
        ];
        let (text, new) = put("- [ ] a\n", &tasks);
        assert_eq!(
            new.lines[0],
            "- [ ] [!!-api-!ui] **Sort by date**: First line second"
        );
        assert_eq!(new.lines[1], "- [x] **整理列表**：先看旧的");
        assert_eq!(new.lines[3], "- [x] Alone");
        let found = written(&reads(&text), &new.tasks).unwrap();
        let words: Vec<(&str, &str)> = found
            .iter()
            .map(|one| (one.title.as_str(), one.note.as_str()))
            .collect();
        assert_eq!(words[0], ("Sort by date", "First line second"));
        assert_eq!(words[1], ("整理列表", "先看旧的"));
        // Nothing of a long title is lost.
        assert!(words[2].1.ends_with("word word: and a note"));
        assert_eq!(
            (found[0].weight, &found[0].labels[..]),
            (2, &["api".to_owned(), "!ui".to_owned()][..])
        );
    }

    #[test]
    fn a_list_that_is_too_long_takes_nothing() {
        let full = "- [ ] same\n".repeat(150);
        let task = [Task::typed("One more", Stage::Planned)];
        let (text, new) = put(&full, &task);
        assert_eq!(written(&reads(&text), &new.tasks), None);
        let (text, new) = put(&full[11..], &task);
        assert!(written(&reads(&text), &new.tasks).is_some());
    }

    #[test]
    fn the_same_task_is_recognised() {
        let text = "- [ ] **Export as PDF**: with pictures\n- [x] Sort\n- [ ] …\n";
        let findings = read(&list(), text, |_| String::new());
        let same = |title: &str, note: &str| {
            let task = Task::of(&card("a", title, note, Stage::Idea));
            known(&list(), &findings, &task).map(|one| loses_note(&task, one))
        };
        assert_eq!(same("export as pdf!", ""), Some(false));
        assert_eq!(same("Export as PDF", "With pictures."), Some(false));
        assert_eq!(same("Export as PDF", "and as text"), Some(true));
        assert_eq!(same("Export", ""), None);
        // It was done once. Doing it again is another task.
        assert_eq!(same("Sort", ""), None);
        assert_eq!(same("??", ""), None);
    }

    #[test]
    fn the_new_card_has_everything_the_old_one_had() {
        let mut old = card("old", "[api] Export", "Soon", Stage::Doing);
        old.more.weight = Some(3);
        let task = Task::of(&old);
        let mut board = Board {
            cards: vec![old, card("other", "Other", "", Stage::Idea)],
            ..Board::default()
        };
        board.more.mine = vec!["other".to_owned(), "old".to_owned()];
        board.more.suggested = advised(&["old", "other"]);
        let (text, new) = put("", std::slice::from_ref(&task));
        let finding = written(&reads(&text), &new.tasks).unwrap().remove(0);
        let id = finding.id.clone();
        board.settle(&task, finding, Some("main"), NOW);
        // Reading the file again changes nothing about it.
        for _ in 0..2 {
            let open = read(&list(), &text, |_| "2026-12-26".to_owned());
            board.merge(Findings::of(open, Vec::new()), None, "2026-12-26");
            let card = board.card(&id).unwrap();
            assert_eq!((card.origin, card.stage), (Origin::File, Stage::Doing));
            assert_eq!((&card.title[..], &card.note[..]), ("Export", "Soon"));
            assert_eq!(
                (card.weight(), &card.labels[..]),
                (3, &["api".to_owned()][..])
            );
            assert_eq!(board.cards.len(), 2);
            assert_eq!(board.more.mine, ["other", &id]);
            assert_eq!(board.more.suggested, advised(&[&id, "other"]));
        }
    }

    #[test]
    fn a_card_that_was_there_takes_over_the_other_one() {
        let text = "- [ ] [docs] Export\n";
        let mut board = Board::default();
        let open = || read(&list(), text, |_| NOW.to_owned());
        board.merge(Findings::of(open(), Vec::new()), None, NOW);
        let id = board.cards[0].id.clone();
        let old = card("old", "[api] export", "", Stage::Review);
        let task = Task::of(&old);
        board.cards.push(old);
        board.more.mine = vec![id.clone(), "x".to_owned(), "old".to_owned()];
        board.more.suggested = advised(&["old", &id]);
        let finding = known(&list(), &open(), &task).unwrap().clone();
        board.settle(&task, finding, Some("main"), NOW);
        board.merge(Findings::of(open(), Vec::new()), None, NOW);
        let [card] = &board.cards[..] else {
            panic!("one card stays")
        };
        assert_eq!((&card.id, card.stage), (&id, Stage::Review));
        assert_eq!(card.labels, ["docs", "api"]);
        assert_eq!(board.more.suggested, advised(&[&id]));
        assert_eq!(board.more.mine, [id]);
    }

    #[test]
    fn a_new_line_does_not_become_the_task_that_was_done() {
        let text = "- [ ] Sort\n- [x] Export\n";
        let mut board = Board::default();
        let scan = |board: &mut Board, text: &str| {
            board.merge(Findings::of(reads(text), Vec::new()), None, NOW);
        };
        scan(&mut board, text);
        let done = board.cards.iter_mut().find(|card| card.title == "Export");
        done.unwrap().more.weight = Some(1);
        let mut old = card("old", "Export", "", Stage::Doing);
        old.more.weight = Some(3);
        let task = Task::of(&old);
        board.cards.push(old);

        // It stands above the other one, and has the id of that one from now on.
        let (after, new) = put(text, std::slice::from_ref(&task));
        assert_eq!(after, "- [ ] Sort\n- [ ] Export\n- [x] Export");
        let moved = moved(&reads(text), &reads(&after), &new);
        assert_eq!(moved.len(), 1);
        board.renumber(&moved);
        let finding = written(&reads(&after), &new.tasks).unwrap().remove(0);
        board.settle(&task, finding, Some("main"), NOW);
        scan(&mut board, &after);
        let both = board.cards.iter().filter(|card| card.title == "Export");
        let mut both: Vec<_> = both
            .map(|card| (card.file.clone().unwrap().line, card.stage, card.weight()))
            .collect();
        both.sort_by_key(|(line, _, _)| *line);
        assert_eq!(
            both,
            [(Some(2), Stage::Doing, 3), (Some(3), Stage::Done, 1)]
        );
    }
}
