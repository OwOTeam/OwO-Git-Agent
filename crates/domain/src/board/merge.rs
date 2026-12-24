//! Brings findings into the saved board. What the user wrote or moved stays.

use super::{Board, Card, Finding, Findings, Origin, Reason, Stage, title};

impl Card {
    /// A card the user writes down. Marks work here as they do in the titles
    /// of conversations.
    pub fn manual(id: String, title: &str, note: &str, stage: Stage, now: &str) -> Self {
        let title = title::read(title);
        Card {
            id,
            title: title.name.to_owned(),
            note: note.trim().to_owned(),
            stage: title.state.map_or(stage, |(stage, _)| stage),
            origin: Origin::Manual,
            reason: None,
            labels: title.labels,
            open_steps: Vec::new(),
            sources: Vec::new(),
            file: None,
            unsorted: false,
            edited: true,
            found_stage: None,
            merged_into: None,
            updated_at: now.to_owned(),
        }
    }

    pub(super) fn found(finding: Finding) -> Self {
        Card {
            id: finding.id,
            title: finding.title,
            note: finding.note,
            stage: finding.stage,
            origin: finding.origin,
            reason: finding.reason,
            labels: finding.labels,
            open_steps: finding.open_steps,
            sources: finding.sources,
            file: finding.file,
            unsorted: finding.unsorted,
            edited: false,
            found_stage: None,
            merged_into: None,
            updated_at: finding.at,
        }
    }

    /// A change by the user. The rules leave the card alone from now on, until
    /// the conversation itself has news.
    pub fn change(&mut self, title: &str, note: &str, stage: Stage, now: &str) {
        if !self.edited {
            self.edited = true;
            self.found_stage = Some(self.stage);
        }
        let title = title::read(title);
        self.title = title.name.to_owned();
        self.note = note.trim().to_owned();
        self.stage = title.state.map_or(stage, |(stage, _)| stage);
        self.unsorted = false;
        if !title.labels.is_empty() {
            self.labels = title.labels;
        }
        self.updated_at = now.to_owned();
    }

    /// Back above the columns, for a plan the user does not want to sort yet.
    pub fn put_back(&mut self) {
        self.unsorted = true;
    }

    /// Moves a card because something happened outside the board.
    fn follow(&mut self, stage: Stage, reason: Option<Reason>) {
        self.stage = stage;
        self.found_stage = self.edited.then_some(stage);
        self.reason = reason;
    }
}

impl Board {
    pub fn card(&self, id: &str) -> Option<&Card> {
        self.cards.iter().find(|card| card.id == id)
    }

    /// Whether a card of a model stands for this one.
    pub fn is_covered(&self, card: &Card) -> bool {
        let target = card.merged_into.as_deref();
        target.is_some_and(|target| self.card(target).is_some())
    }

    /// Takes over the result of a scan. Without `talks`, no conversations were
    /// read, and what is known about them stays.
    pub fn merge(&mut self, findings: Findings, talks: Option<usize>, now: &str) {
        if let Some(talks) = talks {
            self.talks = talks;
            self.scanned_at = Some(now.to_owned());
        }
        let found = |card: &Card| findings.open.iter().any(|finding| finding.id == card.id);
        // Untouched cards without a finding are out of date.
        self.cards.retain(|card| match card.origin {
            Origin::Manual | Origin::Model => true,
            // What is no longer in the file is gone, wherever it was put.
            Origin::File => found(card),
            Origin::Talk | Origin::Leftover => talks.is_none() || card.edited || found(card),
        });
        for card in &mut self.cards {
            let open = !matches!(card.stage, Stage::Done | Stage::Dropped);
            if open && findings.settled.contains(&card.id) {
                card.follow(Stage::Done, Some(Reason::TakenUp));
            }
        }
        let mut news = Vec::new();
        for finding in findings.open {
            let Some(card) = self.cards.iter_mut().find(|card| card.id == finding.id) else {
                self.cards.push(Card::found(finding));
                continue;
            };
            let before = card.found_stage.unwrap_or(card.stage);
            if let Some(target) = &card.merged_into
                && before != finding.stage
            {
                news.push((target.clone(), finding.stage, finding.reason));
            }
            if card.edited {
                if before != finding.stage {
                    card.follow(finding.stage, finding.reason);
                    card.unsorted = finding.unsorted;
                }
                card.labels = finding.labels;
                card.open_steps = finding.open_steps;
                card.sources = finding.sources;
                card.file = finding.file;
            } else {
                let merged_into = card.merged_into.take();
                *card = Card {
                    merged_into,
                    ..Card::found(finding)
                };
            }
        }
        // The card that stands for a conversation moves along with it.
        for (target, stage, reason) in news {
            if let Some(card) = self.cards.iter_mut().find(|card| card.id == target) {
                card.follow(stage, reason);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn finding(id: &str, stage: Stage) -> Finding {
        Finding {
            id: id.to_owned(),
            title: format!("found {id}"),
            note: String::new(),
            stage,
            origin: Origin::Talk,
            reason: Some(Reason::Marked),
            labels: Vec::new(),
            open_steps: Vec::new(),
            sources: Vec::new(),
            file: None,
            unsorted: false,
            at: "2026-12-01".to_owned(),
        }
    }

    fn scan(board: &mut Board, open: Vec<Finding>, settled: &[&str]) {
        let settled = settled.iter().map(|id| (*id).to_owned()).collect();
        board.merge(Findings { open, settled }, Some(1), "2026-12-24");
    }

    fn stages(board: &Board) -> Vec<(&str, Stage)> {
        let cards = board.cards.iter();
        cards.map(|card| (card.id.as_str(), card.stage)).collect()
    }

    #[test]
    fn untouched_cards_follow_the_conversations() {
        let mut board = Board::default();
        scan(
            &mut board,
            vec![finding("a", Stage::Doing), finding("b", Stage::Idea)],
            &[],
        );
        scan(&mut board, vec![finding("a", Stage::Done)], &["b"]);
        assert_eq!(stages(&board), [("a", Stage::Done)]);
        // Again changes nothing.
        let before = board.clone();
        scan(&mut board, vec![finding("a", Stage::Done)], &["b"]);
        assert_eq!(board, before);
    }

    #[test]
    fn a_plan_that_was_put_back_waits_until_its_file_says_more() {
        let plan = |stage| Finding {
            origin: Origin::File,
            ..finding("a", stage)
        };
        let mut board = Board::default();
        scan(&mut board, vec![plan(Stage::Planned)], &[]);
        board.cards[0].change("Mine", "", Stage::Idea, "2026-12-24");
        board.cards[0].put_back();
        scan(&mut board, vec![plan(Stage::Planned)], &[]);
        assert!(board.cards[0].unsorted);
        scan(&mut board, vec![plan(Stage::Done)], &[]);
        assert!(!board.cards[0].unsorted);
        assert_eq!(stages(&board), [("a", Stage::Done)]);
    }

    #[test]
    fn a_change_by_the_user_holds_until_there_is_news() {
        let mut board = Board::default();
        scan(
            &mut board,
            vec![finding("a", Stage::Doing), finding("b", Stage::Idea)],
            &[],
        );
        board.cards[0].change("Mine", "note", Stage::Planned, "2026-12-24");
        board.cards[1].change("Next", "", Stage::Planned, "2026-12-24");
        scan(
            &mut board,
            vec![finding("a", Stage::Doing), finding("b", Stage::Idea)],
            &[],
        );
        assert_eq!(
            stages(&board),
            [("a", Stage::Planned), ("b", Stage::Planned)]
        );
        scan(&mut board, vec![finding("a", Stage::Done)], &["b"]);
        assert_eq!(stages(&board), [("a", Stage::Done), ("b", Stage::Done)]);
        assert_eq!(board.cards[0].title, "Mine");
        assert_eq!(board.cards[1].reason, Some(Reason::TakenUp));
        // The user disagrees, and nothing new happened.
        board.cards[1].change("Next", "", Stage::Planned, "2026-12-25");
        scan(
            &mut board,
            vec![finding("a", Stage::Done), finding("b", Stage::Idea)],
            &[],
        );
        assert_eq!(board.cards[1].title, "Next");
    }

    #[test]
    fn cards_written_by_hand_stay() {
        let mut board = Board::default();
        let card = Card::manual("m".to_owned(), " Idea ", "", Stage::Idea, "2026-12-24");
        board.cards.push(card);
        scan(&mut board, vec![], &[]);
        assert_eq!(
            (board.cards.len(), board.cards[0].title.as_str()),
            (1, "Idea")
        );
    }
}
