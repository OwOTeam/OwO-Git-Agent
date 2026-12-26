//! Recognises the card of a line after somebody changed its marks.
//!
//! The id of a card comes from the words of its line, and the marks are among
//! them. That has to stay so, because version 0.1.0 works out the ids in the same
//! way. So `[WIP] Export` has another id than `Export`, and the card takes it over
//! here, before the findings of a scan are merged.

use std::collections::BTreeMap;

use super::{Board, Card, Finding, Paper, Reason};
use crate::diff::fingerprint;

/// Stands for the words of a line without its marks.
fn words(file: &Paper, title: &str, note: &str) -> String {
    fingerprint(format!("{}\n{title}\n{note}", file.path).as_bytes())
}

/// Everything in one file that has the same words.
#[derive(Default)]
struct Group<'a> {
    cards: Vec<&'a Card>,
    /// The ids of tasks that were only on another branch until now.
    away: Vec<&'a str>,
    /// How many of them are among the old ticks that share a card.
    ticks: usize,
    /// In the order of the file.
    lines: Vec<&'a Finding>,
}

impl Card {
    /// Whether it stands for one line of a file.
    pub(super) fn is_line(&self) -> bool {
        self.file.as_ref().is_some_and(|file| file.line.is_some())
    }

    /// The words of its line, also if the user gave the card others.
    pub(super) fn line_words(&self) -> Option<String> {
        let file = self.file.as_ref().filter(|_| self.is_line())?;
        Some(match &self.more.given {
            Some(given) => words(file, &given.title, &given.note),
            None => words(file, &self.title, &self.note),
        })
    }
}

impl Board {
    /// Gives each card the id that its line has now, if nothing but the marks
    /// changed. Call it before `leave` and `merge`: they take a card without a
    /// finding for one that is gone.
    pub fn recognise(&mut self, findings: &[Finding]) {
        let mut groups: BTreeMap<String, Group> = BTreeMap::new();
        for finding in findings {
            let file = finding.file.as_ref();
            if let Some(file) = file.filter(|file| file.line.is_some()) {
                let words = words(file, &finding.title, &finding.note);
                groups.entry(words).or_default().lines.push(finding);
            }
        }
        for card in &self.cards {
            if let Some(words) = card.line_words() {
                groups.entry(words).or_default().cards.push(card);
            }
            let Some(file) = &card.file else { continue };
            for tick in &card.more.finished {
                let words = words(file, &tick.title, &tick.note);
                groups.entry(words).or_default().ticks += 1;
            }
        }
        for task in &self.more.away {
            let group = groups.entry(task.words.clone()).or_default();
            group.away.push(&task.id);
        }
        let pairs = groups.into_values().flat_map(Group::pairs);
        let moved = pairs.map(|(old, new)| (old.to_owned(), new.to_owned()));
        let moved = moved.collect();
        self.renumber(&moved);
    }

    /// `moved` leads from the old ids to the new ones. One card can get the old
    /// id of another one, so all of them change at once.
    pub(super) fn renumber(&mut self, moved: &BTreeMap<String, String>) {
        let more = &mut self.more;
        let cards = self.cards.iter_mut().map(|card| &mut card.id);
        let advice = more.suggested.iter_mut().flat_map(|list| &mut list.cards);
        let away = more.away.iter_mut().map(|task| &mut task.id);
        let ids = cards.chain(&mut more.mine);
        for id in ids.chain(advice.map(|one| &mut one.id)).chain(away) {
            if let Some(new) = moved.get(&*id) {
                id.clone_from(new);
            }
        }
    }
}

impl<'a> Group<'a> {
    /// The old and the new id of each line that is certainly the same. If it is
    /// not clear which one belongs to which card, there are none.
    fn pairs(mut self) -> Vec<(&'a str, &'a str)> {
        self.leave_out_what_has_a_place();
        let place = |card: &&Card| card.file.as_ref().and_then(|file| file.line);
        self.cards.sort_by_key(place);
        let mut lost = self.cards.clone();
        lost.retain(|card| self.lines.iter().all(|line| line.id != card.id));
        let mut new = self.lines.clone();
        new.retain(|line| self.cards.iter().all(|card| card.id != line.id));

        if let ([], [task], [line]) = (&lost[..], &self.away[..], &new[..]) {
            return vec![(*task, &line.id)];
        }
        if lost.is_empty() || new.is_empty() {
            return Vec::new();
        }
        let ids = |cards: &[&'a Card], lines: &[&'a Finding]| {
            let pairs = cards.iter().zip(lines);
            pairs
                .map(|(card, line)| (&card.id[..], &line.id[..]))
                .collect()
        };
        if self.keeps_its_order() {
            return ids(&self.cards, &self.lines);
        }
        match lost.len() == new.len() {
            true => ids(&lost, &new),
            false => Vec::new(),
        }
    }

    /// Lines that no card has and that are still nothing new: tasks that come
    /// back with their branch, and old ticks.
    fn leave_out_what_has_a_place(&mut self) {
        let away = std::mem::take(&mut self.away);
        let is_here = |id: &&str| self.lines.iter().any(|line| line.id == *id);
        let (back, away): (Vec<&str>, Vec<&str>) = away.into_iter().partition(is_here);
        self.away = away;
        self.lines.retain(|line| !back.contains(&&line.id[..]));
        let is_free = |line: &Finding| self.cards.iter().all(|card| card.id != line.id);
        let is_tick = |line: &Finding| line.is_done_box() && is_free(line);
        let ticks = self.lines.iter().filter(|line| is_tick(line)).count();
        if ticks <= self.ticks {
            self.lines.retain(|line| !is_tick(line));
        }
    }

    /// Whether the first card can have the first line, and so on. With two lines
    /// `Test`, the second one gets the id of the first as soon as that is
    /// `[WIP] Test`. But `[api] Test` with the id of `[web] Test` was moved.
    fn keeps_its_order(&self) -> bool {
        let mut pairs = self.cards.iter().zip(&self.lines);
        self.cards.len() == self.lines.len()
            && pairs.all(|(card, line)| {
                let mut cards = self.cards.iter();
                let before = cards.find(|other| other.id == line.id);
                before.is_none_or(|other| had_the_same_marks(card, other))
            })
    }
}

/// At the last scan. A tick hides what the mark said about the column.
fn had_the_same_marks(one: &Card, other: &Card) -> bool {
    let labels = |card: &Card| match &card.more.labels {
        Some(edit) => edit.found.clone(),
        None => card.labels.clone(),
    };
    let column = |card: &Card| (card.found_stage.unwrap_or(card.stage), card.reason);
    let is_ticked = |card: &Card| card.reason == Some(Reason::Ticked);
    labels(one) == labels(other)
        && one.more.marked == other.more.marked
        && (is_ticked(one) || is_ticked(other) || column(one) == column(other))
}

#[cfg(test)]
mod tests {
    use super::super::claim::Claim;
    use super::super::order::{Rule, Suggested, Suggestion};
    use super::super::shelf::candidates;
    use super::super::{Agent, Findings, Stage, paper};
    use super::*;

    const NOW: &str = "2026-12-26";

    fn read(path: &str, text: &str) -> Vec<Finding> {
        let file = candidates(&[path.to_owned()]).remove(0);
        paper::read(&file, text, |_| NOW.to_owned())
    }

    fn scan(board: &mut Board, text: &str) {
        let findings = read("TODO.md", text);
        board.recognise(&findings);
        board.merge(Findings::of(findings, Vec::new()), None, NOW);
    }

    fn titled<'a>(board: &'a mut Board, title: &str) -> &'a mut Card {
        let mut cards = board.cards.iter_mut();
        cards.find(|card| card.title == title).unwrap()
    }

    fn advice(board: &Board, title: &str) -> Option<String> {
        let shown = board.shown();
        let mut shown = shown.into_iter();
        shown.find(|one| one.card.title == title).unwrap().advice
    }

    /// `Export` with everything that a user and a model can add to a card.
    fn board() -> Board {
        let mut board = Board::default();
        scan(&mut board, "- [ ] Sort\n- [ ] Export\n- [ ] Print\n");
        let card = titled(&mut board, "Export");
        card.change("Export", "", Stage::Doing, NOW);
        card.set_labels(&["mine".to_owned()]);
        card.more.weight = Some(2);
        card.claim(Claim {
            agent: Agent::Claude,
            talk: Some("talk".to_owned()),
            task: None,
            title: "Exporting".to_owned(),
            model: String::new(),
            at: NOW.to_owned(),
        });
        let id = card.id.clone();
        let others = ["Print", "Sort"].map(|title| titled(&mut board, title).id.clone());
        let [print, sort] = others;
        board.arrange(Rule::Mine, Some(vec![print, id.clone(), sort]));
        board.more.suggested = Some(Suggestion {
            at: NOW.to_owned(),
            cards: vec![Suggested {
                id,
                reason: "The others need it".to_owned(),
            }],
        });
        board
    }

    #[test]
    fn another_mark_takes_nothing_from_a_card() {
        let mut board = board();
        let before = titled(&mut board, "Export").clone();
        // The user had moved it there already, and now its line says so, too.
        let text = "- [ ] Sort\n- [ ] [WIP-api] Export\n- [ ] Print\n";
        for _ in 0..2 {
            scan(&mut board, text);
            assert_eq!(board.cards.len(), 3);
            let card = titled(&mut board, "Export").clone();
            assert_eq!(card.id, read("TODO.md", text)[1].id);
            assert_ne!(card.id, before.id);
            assert_eq!((card.stage, card.weight()), (Stage::Doing, 2));
            assert_eq!(card.labels, ["api", "mine"]);
            assert_eq!(card.more.claims, before.more.claims);
            assert_eq!(board.more.mine[1], card.id);
            assert_eq!(board.more.mine.len(), 3);
            let advice = advice(&board, "Export");
            assert_eq!(advice.as_deref(), Some("The others need it"));
        }
        // A mark for another column is news, as a tick is. All the rest stays.
        let text = text.replace("WIP-api", "review");
        scan(&mut board, &text);
        let card = titled(&mut board, "Export");
        assert_eq!((card.stage, card.weight()), (Stage::Review, 2));
        assert_eq!(card.labels, ["mine"]);
        // Back to how it was, and ticked at the same time.
        scan(&mut board, "- [ ] Sort\n- [x] Export\n- [ ] Print\n");
        let card = titled(&mut board, "Export");
        assert_eq!((&card.id, card.stage), (&before.id, Stage::Done));
        assert_eq!(card.more.claims, before.more.claims);
    }

    #[test]
    fn a_card_that_nobody_changed_is_not_an_old_tick_when_it_is_done() {
        let mut board = Board::default();
        scan(&mut board, "- [x] a\n- [x] b\n- [ ] [WIP] Export\n");
        scan(&mut board, "- [x] a\n- [x] b\n- [x] Export\n");
        assert_eq!(board.cards.len(), 2);
        assert_eq!(titled(&mut board, "Export").stage, Stage::Done);
    }

    #[test]
    fn a_card_with_a_title_of_the_user_is_recognised() {
        let mut board = board();
        let card = titled(&mut board, "Export");
        card.change("Mine", "and why", Stage::Doing, NOW);
        // Version 0.1.0 does not write down what the line said.
        card.more.given = None;
        scan(&mut board, "- [ ] Sort\n- [ ] Export\n- [ ] Print\n");
        for mark in ["[WIP]", "[WIP-api]", "[!!doing]"] {
            scan(&mut board, &format!("- [ ] {mark} Export\n"));
            let [card] = &board.cards[..] else {
                panic!("one card stays")
            };
            assert_eq!((&card.title[..], &card.note[..]), ("Mine", "and why"));
            assert!(card.is_renamed() && card.more.claims.len() == 1);
        }
        // Its words are others now, so it is another task.
        scan(&mut board, "- [ ] [WIP] Export all\n");
        assert_eq!(board.cards.len(), 1);
        let card = titled(&mut board, "Export all");
        assert_eq!((card.weight(), card.more.claims.len()), (0, 0));
    }

    #[test]
    fn lines_with_the_same_words_keep_their_own_cards_or_get_new_ones() {
        let same = "- [ ] Test\n- [ ] Test\n";
        let marked = "- [ ] [api] Test\n- [ ] [web] Test\n";
        for (before, after, expected) in [
            // The second line has the id of the first one from now on.
            (same, "- [ ] [WIP] Test\n- [ ] Test\n", vec![1, 2]),
            (same, "- [ ] Test\n- [ ] [WIP] Test\n", vec![1, 2]),
            (same, "- [ ] [WIP] Test\n- [x] [done] Test\n", vec![1, 2]),
            (marked, "- [ ] [db] Test\n- [ ] [app] Test\n", vec![1, 2]),
            // One was taken out, and another one came at the end.
            (marked, "- [ ] [web] Test\n- [ ] [db] Test\n", vec![2, 1]),
            // Nobody knows which one is gone, or which one is new.
            (same, "- [ ] [WIP] Test\n", vec![0]),
            (
                same,
                "- [ ] Test\n- [ ] [api] Test\n- [ ] [web] Test\n",
                vec![1, 0, 0],
            ),
        ] {
            let mut board = Board::default();
            scan(&mut board, before);
            for (card, weight) in board.cards.iter_mut().zip([1, 2]) {
                card.more.weight = Some(weight);
            }
            scan(&mut board, after);
            let line = |card: &&Card| card.file.as_ref().unwrap().line;
            let mut cards: Vec<&Card> = board.cards.iter().collect();
            cards.sort_by_key(line);
            let weights: Vec<u8> = cards.iter().map(|card| card.weight()).collect();
            assert_eq!(weights, expected, "{after}");
        }
    }

    #[test]
    fn an_old_tick_or_another_file_is_not_the_same_line() {
        let mut board = Board::default();
        let old = "- [x] [api] Export\n- [x] Sort\n";
        scan(&mut board, &format!("{old}- [ ] Export\n"));
        titled(&mut board, "Export").more.weight = Some(3);
        // Beside the old tick, the line is still the only one that is new.
        scan(&mut board, &format!("{old}- [ ] [WIP] Export\n"));
        assert_eq!(titled(&mut board, "Export").weight(), 3);
        // Taken out, it does not become the task that was done long ago.
        scan(&mut board, old);
        let [card] = &board.cards[..] else {
            panic!("only the old ticks stay")
        };
        assert_eq!((card.more.finished.len(), card.weight()), (2, 0));

        let mut board = self::board();
        let there = read("docs/TODO.md", "- [ ] [WIP] Export\n");
        board.recognise(&there);
        assert_eq!(board, self::board());
    }

    #[test]
    fn writing_a_label_into_the_file_keeps_the_advice() {
        let mut board = board();
        let id = titled(&mut board, "Export").id.clone();
        let file = candidates(&["TODO.md".to_owned()]).remove(0);
        let labels = ["docs".to_owned()];
        let text = "- [ ] Sort\n- [ ] Export\n- [ ] Print\n";
        let change = paper::labelled(&file, text, &id, &labels).unwrap();
        board.rename(&change.moved, &id, &labels);
        scan(&mut board, &text.replace(&change.old, &change.new));
        let card = titled(&mut board, "Export");
        assert_eq!((&card.id, &card.labels[..]), (&change.card, &labels[..]));
        assert_eq!(board.more.mine[1], change.card);
        let advice = advice(&board, "Export");
        assert_eq!(advice.as_deref(), Some("The others need it"));
    }
}
