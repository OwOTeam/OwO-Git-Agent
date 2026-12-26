//! Tasks that this program wrote into a file on another branch. The file is
//! not there now, so they have no card. Without a word about them, the user
//! would think that they are lost. See ADR-0035.

use serde::{Deserialize, Serialize};

use super::claim::Claim;
use super::labels::LabelEdit;
use super::{Board, Card, Finding, Origin, Stage};

/// What the user decided about such a task. Its words are only in the file.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Away {
    pub id: String,
    pub path: String,
    pub branch: String,
    pub stage: Stage,
    /// Where its line puts it. If that is different later, the line counts.
    pub found: Stage,
    /// A fingerprint of the words, in case its line gets another mark there.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub words: String,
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

impl Away {
    fn of(card: &Card) -> Option<Self> {
        Some(Away {
            id: card.id.clone(),
            path: card.file.as_ref()?.path.clone(),
            branch: card.more.branch.clone()?,
            stage: card.stage,
            found: card.found_stage.unwrap_or(card.stage),
            words: card.line_words().unwrap_or_default(),
            weight: card.more.weight,
            labels: card.more.labels.clone(),
            claims: card.more.claims.clone(),
        })
    }
}

impl Board {
    /// Remembers the tasks that are only on another branch. Call it before
    /// `merge`, which forgets every card that is not in the files.
    pub fn leave(&mut self, findings: &[Finding], branches: &Branches) {
        let found = |id: &str| findings.iter().any(|finding| finding.id == id);
        // On its own branch, a missing line was taken out by somebody.
        let elsewhere = |branch: &String| {
            branches.current.as_ref() != Some(branch) && branches.all.contains(branch)
        };
        self.more
            .away
            .retain(|task| found(&task.id) || elsewhere(&task.branch));
        let cards = self.cards.iter();
        let gone = cards.filter(|card| card.origin == Origin::File && !found(&card.id));
        for task in gone.filter_map(Away::of) {
            if elsewhere(&task.branch) {
                self.more.away.retain(|known| known.id != task.id);
                self.more.away.push(task);
            }
        }
    }

    /// Puts tasks back to where they were, now that their file is there again.
    /// Call it after `merge`.
    pub fn come_back(&mut self, now: &str) {
        for task in std::mem::take(&mut self.more.away) {
            let Some(card) = self.cards.iter_mut().find(|card| card.id == task.id) else {
                self.more.away.push(task);
                continue;
            };
            if card.stage == task.found && task.stage != task.found {
                let (title, note) = (card.title.clone(), card.note.clone());
                card.change(&title, &note, task.stage, now);
            }
            card.more.weight = task.weight;
            card.more.labels = task.labels;
            let labels = std::mem::take(&mut card.labels);
            card.follow_labels(labels);
            card.more.branch = Some(task.branch);
            card.more.claims = task.claims;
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
        board.come_back("2026-12-26");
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
        let finding = written(&file, TEXT, &[1]).unwrap().remove(0);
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
