//! Brings findings into the saved board. What the user wrote or moved stays.

use super::rest::nearest;
use super::{Board, Card, CardMore, Finding, Findings, Origin, Reason, Stage, title};

/// Grows when the rules put the same words into another column. A card that the
/// user moved does not follow that, because nothing happened to it.
pub const RULES: u32 = 2;

/// The card of a model, and where the work it stands for has gone.
type News = (String, Stage, Option<Reason>);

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
            more: CardMore {
                marked: title.weight,
                ..CardMore::default()
            },
        }
    }

    pub(super) fn found(finding: Finding) -> Self {
        let away = finding.stage == Stage::Archived;
        let more = CardMore {
            archived_at: away.then(|| finding.at.clone()),
            finished: finding.finished,
            marked: finding.weight,
            seen: finding.seen,
            ..CardMore::default()
        };
        Card {
            more,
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
            self.remember_words();
            self.edited = true;
            self.found_stage = Some(self.stage);
        }
        let title = title::read(title);
        // The name of a card for old ticks says how many there are.
        if self.more.finished.is_empty() {
            self.title = title.name.to_owned();
        }
        self.note = note.trim().to_owned();
        self.put(title.state.map_or(stage, |(stage, _)| stage), now);
        self.unsorted = false;
        self.take_marks(title.labels, title.weight);
        self.updated_at = now.to_owned();
    }

    fn put(&mut self, stage: Stage, now: &str) {
        self.stage = stage;
        self.more.news = false;
        self.more.archived_at = (stage == Stage::Archived).then(|| now.to_owned());
    }

    /// Back above the columns, for a plan the user does not want to sort yet.
    pub fn put_back(&mut self) {
        self.unsorted = true;
    }

    /// Moves a card because something happened outside the board.
    fn follow(&mut self, stage: Stage, reason: Option<Reason>, now: &str) {
        self.put(stage, now);
        self.found_stage = self.edited.then_some(stage);
        self.reason = reason;
    }

    /// Takes over what a scan found out about a card that is already there.
    fn learn(&mut self, finding: Finding, new_rules: bool, now: &str) -> Option<News> {
        let before = self.found_stage.unwrap_or(self.stage);
        // Until rules 2, a tick counted more than `[archived]` in the same line.
        let is_over = self.reason == Some(Reason::Ticked) && !finding.stage.is_open();
        let is_new_column = is_over || nearest(finding.stage) != finding.stage;
        let moved = before != finding.stage && !(new_rules && is_new_column);
        let target = self.merged_into.clone().filter(|_| moved);
        let news = target.map(|target| (target, finding.stage, finding.reason));
        let since = self.more.archived_at.as_ref();
        let goes_on = finding.origin == Origin::Talk && since.is_some_and(|at| finding.at > *at);
        if !self.edited {
            self.replace(finding, goes_on);
            return news;
        }
        if self.stage == Stage::Archived {
            // The user decides whether it comes out again.
            self.more.news |= goes_on || (moved && finding.stage != Stage::Archived);
        } else if moved {
            self.follow(finding.stage, finding.reason, now);
            self.unsorted = finding.unsorted;
        }
        if before != finding.stage {
            self.found_stage = Some(finding.stage);
            self.reason = finding.reason;
        }
        self.follow_labels(finding.labels);
        self.more.marked = finding.weight;
        self.more.seen = finding.seen;
        self.open_steps = finding.open_steps;
        self.sources = finding.sources;
        self.file = finding.file;
        self.more.finished = finding.finished;
        news
    }

    /// The user did not touch it, so it is what the scan says.
    fn replace(&mut self, finding: Finding, goes_on: bool) {
        let old = std::mem::replace(self, Card::found(finding));
        self.merged_into.clone_from(&old.merged_into);
        self.more.weight = old.more.weight;
        self.more.labels.clone_from(&old.more.labels);
        self.more.branch.clone_from(&old.more.branch);
        self.more.claims.clone_from(&old.more.claims);
        let labels = std::mem::take(&mut self.labels);
        self.follow_labels(labels);
        let ticked = |reason| reason == Some(Reason::Ticked);
        self.more.watched = ticked(self.reason) && (old.more.watched || !ticked(old.reason));
        if self.stage == Stage::Archived && old.stage == Stage::Archived {
            self.more.news = old.more.news || goes_on;
            self.more.archived_at.clone_from(&old.more.archived_at);
        }
        self.keep_words(old);
    }
}

impl Board {
    pub fn card(&self, id: &str) -> Option<&Card> {
        self.cards.iter().find(|card| card.id == id)
    }

    /// Whether it is in the trash, or a card of a model that is not covers it.
    pub fn is_covered(&self, card: &Card) -> bool {
        let target = card.merged_into.as_ref().and_then(|id| self.card(id));
        target.is_some_and(|target| !self.is_binned(target)) || self.is_binned(card)
    }

    /// Takes over the result of a scan. Without `talks`, no conversations were
    /// read, and what is known about them stays.
    pub fn merge(&mut self, findings: Findings, talks: Option<usize>, now: &str) {
        if let Some(talks) = talks {
            self.talks = talks;
            self.scanned_at = Some(now.to_owned());
        }
        let before = self.places();
        let new_rules = self.more.rules < RULES;
        self.more.rules = RULES;
        let open = self.gather(findings.open);
        let found = |card: &Card| open.iter().any(|finding| finding.id == card.id);
        let kept = self.kept_cards();
        let stays = |card: &Card| talks.is_none() || kept.contains(&card.id);
        // Untouched cards without a finding are out of date.
        self.cards.retain(|card| match card.origin {
            Origin::Manual | Origin::Model => true,
            // What is no longer in the file is gone, wherever it was put.
            Origin::File => found(card),
            Origin::Talk | Origin::Leftover => stays(card) || found(card),
        });
        for card in &mut self.cards {
            if card.stage.is_open() && findings.settled.contains(&card.id) {
                card.follow(Stage::Done, Some(Reason::TakenUp), now);
            }
        }
        let mut news = Vec::new();
        for finding in open {
            match self.cards.iter_mut().find(|card| card.id == finding.id) {
                Some(card) => {
                    card.follow_words(&finding, &findings.former);
                    news.extend(card.learn(finding, new_rules, now));
                }
                None => self.cards.push(Card::found(finding)),
            }
        }
        // The card that stands for a conversation moves along with it.
        for (target, stage, reason) in news {
            let card = self.cards.iter_mut().find(|card| card.id == target);
            match card {
                Some(card) if card.stage == Stage::Archived => card.more.news = true,
                Some(card) => card.follow(stage, reason, now),
                None => {}
            }
        }
        self.forget_moved(&before);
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
            weight: 0,
            open_steps: Vec::new(),
            sources: Vec::new(),
            file: None,
            seen: None,
            unsorted: false,
            finished: Vec::new(),
            at: "2026-12-01".to_owned(),
        }
    }

    fn scan(board: &mut Board, open: Vec<Finding>, settled: &[&str]) {
        let settled = settled.iter().map(|id| (*id).to_owned()).collect();
        board.merge(Findings::of(open, settled), Some(1), "2026-12-24");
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

    /// The conversation of a card, last used on that day.
    fn at(day: &str, stage: Stage) -> Vec<Finding> {
        vec![Finding {
            at: day.to_owned(),
            ..finding("a", stage)
        }]
    }

    #[test]
    fn what_is_put_away_stays_there_and_says_that_it_goes_on() {
        let news = |board: &Board| {
            let card = &board.cards[0];
            (card.stage, card.more.news)
        };
        let away = (Stage::Archived, false);
        let again = (Stage::Archived, true);
        // By the user, on the board.
        let mut board = Board::default();
        scan(&mut board, at("2026-12-01", Stage::Doing), &[]);
        board.cards[0].change("Mine", "", Stage::Archived, "2026-12-10");
        scan(&mut board, at("2026-12-01", Stage::Doing), &[]);
        assert_eq!(news(&board), away);
        scan(&mut board, at("2026-12-11", Stage::Doing), &[]);
        assert_eq!(news(&board), again);
        // Seen, and left where it is.
        board.cards[0].change("Mine", "", Stage::Archived, "2026-12-12");
        scan(&mut board, at("2026-12-11", Stage::Doing), &[]);
        assert_eq!(news(&board), away);
        scan(&mut board, at("2026-12-11", Stage::Done), &[]);
        assert_eq!(news(&board), again);
        // Taken out, it follows the conversation as before.
        board.cards[0].change("Mine", "", Stage::Planned, "2026-12-13");
        scan(&mut board, at("2026-12-11", Stage::Done), &[]);
        assert_eq!(news(&board), (Stage::Planned, false));
        scan(&mut board, at("2026-12-14", Stage::Doing), &[]);
        assert_eq!(news(&board), (Stage::Doing, false));

        // By a mark in the title.
        let mut board = Board::default();
        for (day, expected) in [("01", away), ("01", away), ("02", again), ("02", again)] {
            scan(
                &mut board,
                at(&format!("2026-12-{day}"), Stage::Archived),
                &[],
            );
            assert_eq!(news(&board), expected);
        }
    }

    #[test]
    fn new_rules_do_not_move_what_the_user_moved() {
        let mut board = Board::default();
        scan(&mut board, at("2026-12-01", Stage::Doing), &[]);
        board.cards[0].change("Mine", "", Stage::Done, "2026-12-02");
        // Version 0.1.0 took `[review]` for work in progress.
        board.more.rules = 0;
        scan(&mut board, at("2026-12-01", Stage::Review), &[]);
        assert_eq!(stages(&board), [("a", Stage::Done)]);
        scan(&mut board, at("2026-12-03", Stage::Doing), &[]);
        assert_eq!(stages(&board), [("a", Stage::Doing)]);
        // From now on, a new mark is news.
        scan(&mut board, at("2026-12-04", Stage::Review), &[]);
        assert_eq!(stages(&board), [("a", Stage::Review)]);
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
