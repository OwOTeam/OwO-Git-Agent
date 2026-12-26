//! Cards of lines that are only on another branch. The file is not there now, or
//! it is without them, so they have no card. Without a word about them, the user
//! would think that they are lost, and what the user did to them would be. See
//! ADR-0035.

use serde::{Deserialize, Serialize};

use super::claim::Claim;
use super::labels::LabelEdit;
use super::more::is_default;
use super::{Board, Card, Entry, Finding, Origin, Reason, Stage};

/// So many are remembered. The oldest ones go first.
const MOST: usize = 300;

/// What the user decided about such a line. Its words are only in the file.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Away {
    pub id: String,
    pub path: String,
    /// Where it was seen last.
    pub branch: String,
    /// This program did not write it, but the user changed its card.
    #[serde(default, skip_serializing_if = "is_default")]
    pub by_hand: bool,
    pub stage: Stage,
    /// Where its line puts it. If that is different later, the line counts.
    pub found: Stage,
    #[serde(default, skip_serializing_if = "is_default")]
    pub unsorted: bool,
    /// A fingerprint of the words, in case its line gets another mark there.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub words: String,
    /// The title and the description, if the user wrote others.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub own: Option<Entry>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub weight: Option<u8>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub labels: Option<LabelEdit>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub claims: Vec<Claim>,
}

/// The branches of a project on this computer.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Branches {
    /// `None` if no branch is checked out.
    pub current: Option<String>,
    pub all: Vec<String>,
}

impl Branches {
    /// On its own branch, a missing line was taken out by somebody.
    fn is_elsewhere(&self, branch: &String) -> bool {
        self.current.as_ref() != Some(branch) && self.all.contains(branch)
    }
}

impl Card {
    fn away_on(&self, branch: &str) -> Option<Away> {
        let own = Entry {
            title: self.title.clone(),
            note: self.note.clone(),
        };
        Some(Away {
            id: self.id.clone(),
            path: self.file.as_ref()?.path.clone(),
            branch: branch.to_owned(),
            by_hand: self.more.branch.is_none(),
            stage: self.stage,
            found: self.stage_of_line(),
            unsorted: self.unsorted,
            words: self.line_words().unwrap_or_default(),
            own: self.is_renamed().then_some(own),
            weight: self.more.weight,
            labels: self.more.labels.clone(),
            claims: self.more.claims.clone(),
        })
    }

    fn come_back(&mut self, task: Away, now: &str) {
        let (mut stage, mut unsorted) = (self.stage, self.unsorted);
        if stage == task.found {
            (stage, unsorted) = (task.stage, task.unsorted);
        }
        let own = task.own.unwrap_or_else(|| Entry {
            title: self.title.clone(),
            note: self.note.clone(),
        });
        let is_same = (&self.title, &self.note) == (&own.title, &own.note);
        if !is_same || (stage, unsorted) != (self.stage, self.unsorted) {
            self.change(&own.title, &own.note, stage, now);
            self.unsorted = unsorted;
        }
        self.more.weight = task.weight;
        self.more.labels = task.labels;
        let labels = std::mem::take(&mut self.labels);
        self.follow_labels(labels);
        self.more.claims = task.claims;
        if !task.by_hand {
            self.more.branch = Some(task.branch);
        }
        // Otherwise it would join the old ticks of the file at the next scan.
        self.more.watched |= self.reason == Some(Reason::Ticked);
    }
}

impl Board {
    /// Remembers the cards of lines that are only on another branch: those that
    /// this program wrote, and those that the user changed. Call it before
    /// `merge`, which forgets every card that is not in the files.
    pub fn leave(&mut self, findings: &[Finding], branches: &Branches) {
        let found = |id: &str| findings.iter().any(|finding| finding.id == id);
        let before = std::mem::replace(&mut self.more.branch, branches.current.clone());
        let before = before.filter(|branch| branches.is_elsewhere(branch));
        for card in &self.cards {
            let is_worth_it = card.more.branch.is_some() || card.is_kept();
            if card.origin != Origin::File || !is_worth_it || found(&card.id) {
                continue;
            }
            let written = card.more.branch.as_ref();
            let written = written.filter(|branch| branches.is_elsewhere(branch));
            let task = before.as_ref().or(written).map(|at| card.away_on(at));
            if let Some(task) = task.flatten() {
                self.more.away.retain(|known| known.id != task.id);
                self.more.away.push(task);
            }
        }
        let old = self.more.away.len().saturating_sub(MOST);
        self.more.away.drain(..old);
    }

    /// Puts cards back to where they were, now that their lines are there again.
    /// Call it after `merge`.
    pub fn come_back(&mut self, branches: &Branches, now: &str) {
        for task in std::mem::take(&mut self.more.away) {
            match self.cards.iter_mut().find(|card| card.id == task.id) {
                Some(card) => card.come_back(task, now),
                None if branches.is_elsewhere(&task.branch) => self.more.away.push(task),
                None => {}
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::super::shelf::candidates;
    use super::super::writing::{Task, written};
    use super::super::{Findings, paper};
    use super::*;

    const TEXT: &str = "- [ ] Export";

    /// Without a text, the branch does not have the file.
    fn read(text: &str) -> Vec<Finding> {
        if text.is_empty() {
            return Vec::new();
        }
        let file = candidates(&["TODO.md".to_owned()]).remove(0);
        paper::read(&file, text, |_| "2026-12-25".to_owned())
    }

    fn scan(board: &mut Board, text: &str, current: &str, all: &[&str]) {
        let branches = Branches {
            current: (!current.is_empty()).then(|| current.to_owned()),
            all: all.iter().map(|name| (*name).to_owned()).collect(),
        };
        let findings = read(text);
        board.recognise(&findings);
        board.leave(&findings, &branches);
        board.merge(Findings::of(findings, Vec::new()), None, "2026-12-26");
        board.come_back(&branches, "2026-12-26");
    }

    /// One task, written on the branch `work` and put into a column.
    fn board() -> Board {
        let mut board = written_to(Stage::Doing);
        board.cards[0].more.weight = Some(2);
        board.cards[0].set_labels(&["api".to_owned()]);
        board
    }

    fn written_to(stage: Stage) -> Board {
        let file = candidates(&["TODO.md".to_owned()]).remove(0);
        let mut board = Board::default();
        let found = paper::read(&file, TEXT, |_| String::new());
        let finding = written(&found, &[1]).unwrap().remove(0);
        let task = Task::typed("Export", stage);
        board.settle(&task, finding, Some("work"), "2026-12-25");
        board
    }

    #[test]
    fn a_task_comes_back_with_its_branch() {
        let mut board = board();
        let before = board.cards[0].clone();
        for current in ["main", "", "main"] {
            scan(&mut board, "", current, &["main", "work"]);
            assert_eq!((board.cards.len(), board.more.away.len()), (0, 1));
            assert_eq!(board.more.away[0].branch, "work");
        }
        scan(&mut board, TEXT, "work", &["main", "work"]);
        assert!(board.more.away.is_empty());
        let card = &board.cards[0];
        assert_eq!((card.stage, card.weight()), (Stage::Doing, 2));
        assert_eq!((&card.labels, &card.more), (&before.labels, &before.more));
    }

    #[test]
    fn reading_again_does_not_forget_the_branch() {
        // Nobody moved it, so every scan makes the card anew.
        let mut board = written_to(Stage::Planned);
        assert!(!board.cards[0].edited);
        scan(&mut board, TEXT, "work", &["main", "work"]);
        scan(&mut board, "", "main", &["main", "work"]);
        assert_eq!(board.more.away.len(), 1);
    }

    #[test]
    fn the_line_counts_if_it_changed_meanwhile() {
        let mut board = board();
        scan(&mut board, "", "main", &["main", "work"]);
        scan(&mut board, "- [x] Export", "work", &["main", "work"]);
        assert_eq!(board.cards[0].stage, Stage::Done);
    }

    #[test]
    fn a_task_is_recognised_if_its_line_got_another_mark_meanwhile() {
        let mut board = board();
        let before = board.cards[0].clone();
        scan(&mut board, "", "main", &["main", "work"]);
        assert!(!board.more.away[0].words.contains("Export"));
        // Somebody else worked on that branch.
        let text = "- [ ] [next-docs] Export";
        scan(&mut board, text, "work", &["main", "work"]);
        assert!(board.more.away.is_empty());
        let card = &board.cards[0];
        assert_eq!(card.id, read(text)[0].id);
        // The mark names the column where the line was anyway.
        assert_eq!((card.stage, card.weight()), (Stage::Doing, 2));
        assert_eq!(card.labels, ["docs", "api"]);
        assert_eq!(card.more.branch, before.more.branch);
        // Merged with yet another mark, and back again.
        for (text, current) in [("- [ ] [api] Export", "main"), (text, "work")] {
            scan(&mut board, text, current, &["main", "work"]);
            assert_eq!((board.cards.len(), board.more.away.len()), (1, 0));
            let card = &board.cards[0];
            assert_eq!((card.stage, card.weight()), (Stage::Doing, 2));
        }
    }

    #[test]
    fn a_line_by_hand_keeps_what_the_user_did_to_it() {
        let all = ["main", "work"];
        let mut board = Board::default();
        scan(&mut board, TEXT, "main", &all);
        // Nobody misses the card of a line that nobody touched.
        scan(&mut board, "", "work", &all);
        assert_eq!((board.cards.len(), board.more.away.len()), (0, 0));

        scan(&mut board, TEXT, "main", &all);
        let card = &mut board.cards[0];
        card.change("Mine", "and why", Stage::Doing, "2026-12-26");
        card.more.weight = Some(2);
        card.set_labels(&["api".to_owned()]);
        let before = card.clone();
        for current in ["work", "", "work"] {
            scan(&mut board, "- [ ] Another", current, &all);
            assert_eq!(board.more.away[0].branch, "main");
            assert_eq!((board.cards.len(), board.more.away.len()), (1, 1));
        }
        scan(&mut board, TEXT, "main", &all);
        let [card] = &board.cards[..] else {
            panic!("one card comes back")
        };
        assert_eq!((&card.title[..], &card.note[..]), ("Mine", "and why"));
        assert_eq!((card.stage, card.weight()), (Stage::Doing, 2));
        assert_eq!((&card.labels, &card.more), (&before.labels, &before.more));
        assert!(board.more.away.is_empty());
        // On its own branch, somebody took it out.
        scan(&mut board, "", "main", &all);
        assert_eq!((board.cards.len(), board.more.away.len()), (0, 0));
    }

    #[test]
    fn a_done_line_does_not_join_the_old_ticks_when_it_comes_back() {
        let all = ["main", "work"];
        let text = "- [x] Export\n- [x] Sort\n- [x] Print";
        let mut board = Board::default();
        scan(&mut board, &text.replacen('x', " ", 1), "main", &all);
        let export = |board: &Board| {
            let mut cards = board.cards.iter();
            let card = cards.find(|card| card.title == "Export").unwrap();
            (card.stage, card.weight())
        };
        for card in &mut board.cards {
            card.more.weight = (card.title == "Export").then_some(2);
        }
        scan(&mut board, text, "main", &all);
        for current in ["work", "main", "main"] {
            let text = if current == "main" { text } else { "" };
            scan(&mut board, text, current, &all);
        }
        assert_eq!(export(&board), (Stage::Done, 2));
        assert_eq!((board.cards.len(), board.more.away.len()), (2, 0));
    }

    #[test]
    fn only_so_many_are_remembered() {
        let mut one = board();
        let card = one.cards.remove(0);
        let mut board = Board::default();
        for id in 0..MOST + 2 {
            let mut card = card.clone();
            card.id = id.to_string();
            board.cards.push(card);
        }
        let branches = Branches {
            current: Some("main".to_owned()),
            all: vec!["main".to_owned(), "work".to_owned()],
        };
        board.leave(&[], &branches);
        assert_eq!(board.more.away.len(), MOST);
        assert_eq!(board.more.away[0].id, "2");
    }

    #[test]
    fn what_is_gone_for_good_is_forgotten() {
        // Somebody took the line out.
        let mut one = board();
        scan(&mut one, "", "work", &["main", "work"]);
        assert_eq!((one.cards.len(), one.more.away.len()), (0, 0));
        // The branch does not exist any more.
        let mut two = board();
        scan(&mut two, "", "main", &["main", "work"]);
        scan(&mut two, "", "main", &["main"]);
        assert!(two.more.away.is_empty());
        // Merged, the line is here, too.
        let mut three = board();
        scan(&mut three, TEXT, "main", &["main"]);
        assert_eq!((three.cards.len(), three.more.away.len()), (1, 0));
    }
}
