//! Labels, and how important something is. Both come from the marks in a title,
//! and the user can change both by hand. A scan reads the marks again and must
//! not undo that.

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use super::title::{self, LABEL_CHARS, MAX_LABELS, Part, SEPARATORS};
use super::{Board, Card, Origin, shorten};

/// `!!!`. More signs mean the same.
pub const MOST: u8 = 3;

/// What the user changed about the labels of a card that comes from somewhere.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct LabelEdit {
    /// What the marks said at the last scan.
    pub found: Vec<String>,
    pub added: Vec<String>,
    /// Without exclamation marks.
    pub removed: Vec<String>,
}

/// `!!backend` is the label `backend`, and it is more important than `!docs`.
/// Chinese keyboards write `！`.
pub fn weigh(text: &str) -> (u8, &str) {
    let name = text.trim_start_matches(['!', '！']);
    let signs = text[..text.len() - name.len()].chars().count();
    (signs.min(MOST.into()) as u8, name.trim_start())
}

/// The way a label is saved and shown, whatever the user typed. `None` if
/// nothing is left, or if it is a word for a column: that is not a label.
pub fn clean(text: &str) -> Option<String> {
    let brackets = ['[', ']', '【', '】'];
    let words = text.replace(SEPARATORS, " ").replace(brackets, " ");
    let words: Vec<&str> = words.split_whitespace().collect();
    let words = words.join(" ");
    let (weight, name) = weigh(&words);
    let label = write(weight, name);
    let is_label = matches!(title::parts(&label)[..], [Part::Label(_)]);
    is_label.then_some(label)
}

pub(super) fn write(weight: u8, name: &str) -> String {
    let signs = "!".repeat(weight.into());
    format!("{signs}{}", shorten(name, LABEL_CHARS))
}

/// Whether two labels have the same name. Capitals and importance do not count.
pub(super) fn same(one: &str, other: &str) -> bool {
    weigh(one).1.to_lowercase() == weigh(other).1.to_lowercase()
}

fn has(labels: &[String], label: &str) -> bool {
    labels.iter().any(|other| same(other, label))
}

impl LabelEdit {
    /// What makes `wanted` out of `found`.
    fn between(found: Vec<String>, wanted: &[String]) -> Self {
        let name = |label: &&String| weigh(label).1.to_owned();
        LabelEdit {
            added: wanted
                .iter()
                .filter(|label| !found.contains(label))
                .cloned()
                .collect(),
            // One that only became more important is taken away and added again.
            removed: found
                .iter()
                .filter(|label| !wanted.contains(label))
                .map(|label| name(&label))
                .collect(),
            found,
        }
    }

    fn apply(&self) -> Vec<String> {
        let stays = |label: &&String| !has(&self.removed, label) && !has(&self.added, label);
        let found = self.found.iter().filter(stays);
        found.chain(&self.added).cloned().collect()
    }
}

impl Card {
    /// How important it is: what the user chose, or else what the marks say.
    pub fn weight(&self) -> u8 {
        let labels = self.labels.iter().map(|label| weigh(label).0);
        let found = labels.max().unwrap_or_default().max(self.more.marked);
        self.more.weight.unwrap_or(found)
    }

    /// The user decides about all labels at once. Not more than a mark can have,
    /// so that they always fit into a title, too.
    pub fn set_labels(&mut self, wanted: &[String]) {
        let mut labels: Vec<String> = Vec::new();
        for label in wanted.iter().filter_map(|label| clean(label)) {
            if !has(&labels, &label) && labels.len() < MAX_LABELS {
                labels.push(label);
            }
        }
        // What the user wrote has no other source that could bring them back.
        if self.origin != Origin::Manual {
            let before = self.more.labels.take();
            let found = before.map_or_else(|| self.labels.clone(), |edit| edit.found);
            let edit = LabelEdit::between(found, &labels);
            let changed = !edit.added.is_empty() || !edit.removed.is_empty();
            self.more.labels = changed.then_some(edit);
        }
        self.labels = labels;
    }

    /// Marks that the user typed into the title of the card.
    pub(super) fn take_marks(&mut self, mut labels: Vec<String>, weight: u8) {
        if !labels.is_empty() {
            // The new ones first, in case there is no room for all.
            labels.extend(self.labels.clone());
            self.set_labels(&labels);
        }
        if weight > 0 {
            self.more.weight = Some(weight);
        }
    }

    /// What the marks say now, with the changes of the user.
    pub(super) fn follow_labels(&mut self, found: Vec<String>) {
        self.labels = match &mut self.more.labels {
            Some(edit) => {
                edit.found = found;
                edit.apply()
            }
            None => found,
        };
    }

    /// Whether the user did something to it that would be lost with the card.
    pub(super) fn is_kept(&self) -> bool {
        let more = &self.more;
        self.edited || more.labels.is_some() || more.weight.is_some() || !more.claims.is_empty()
    }
}

impl Board {
    /// The labels of a card now stand in its file, which gave it a new id, and
    /// others with the same words, too. `moved` leads from the old ids to the
    /// new ones. One card can get the old id of another one, so all of them
    /// change at once.
    pub fn rename(&mut self, moved: &BTreeMap<String, String>, card: &str, labels: &[String]) {
        for known in &mut self.cards {
            if known.id == card {
                known.set_labels(labels);
                // From now on, the file says so.
                known.more.labels = None;
            }
            if let Some(id) = moved.get(&known.id) {
                known.id.clone_from(id);
            }
        }
        for place in &mut self.more.mine {
            if let Some(id) = moved.get(place) {
                place.clone_from(id);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::super::{CardMore, Finding, Findings, Stage};
    use super::*;

    fn card(labels: &[&str]) -> Card {
        let mut card = Card::manual("a".to_owned(), "Card", "", Stage::Idea, "2026-12-24");
        card.origin = Origin::Talk;
        card.labels = list(labels);
        card
    }

    fn finding(id: &str, stage: Stage, labels: &[&str]) -> Finding {
        Finding {
            id: id.to_owned(),
            title: id.to_owned(),
            note: String::new(),
            stage,
            origin: Origin::Talk,
            reason: None,
            labels: list(labels),
            weight: 0,
            open_steps: Vec::new(),
            sources: Vec::new(),
            file: None,
            unsorted: false,
            finished: Vec::new(),
            at: "2026-12-24".to_owned(),
        }
    }

    fn list(labels: &[&str]) -> Vec<String> {
        labels.iter().map(|label| (*label).to_owned()).collect()
    }

    #[test]
    fn exclamation_marks_are_the_importance() {
        for (text, weight, name) in [
            ("api", 0, "api"),
            ("!api", 1, "api"),
            ("！！api", 2, "api"),
            ("!!!!! api", 3, "api"),
            ("!!!", 3, ""),
            ("api!", 0, "api!"),
        ] {
            assert_eq!(weigh(text), (weight, name), "{text}");
        }
    }

    #[test]
    fn a_label_fits_into_a_mark() {
        for (typed, label) in [
            (" front-end ", Some("front end")),
            ("！！[api]", Some("!!api")),
            ("后端", Some("后端")),
            ("done", None),
            ("!in-progress", None),
            ("done soon", None),
            ("!!", None),
            ("-", None),
        ] {
            assert_eq!(clean(typed).as_deref(), label, "{typed}");
        }
    }

    #[test]
    fn changes_by_hand_outlive_the_next_scan() {
        let mut card = card(&["api", "!!docs"]);
        card.set_labels(&list(&["docs", "mine", "API two", "mine"]));
        assert_eq!(card.labels, ["docs", "mine", "API two"]);
        // The title got another label meanwhile, and lost none of the old ones.
        card.follow_labels(list(&["api", "!!docs", "urgent"]));
        assert_eq!(card.labels, ["urgent", "docs", "mine", "API two"]);
        assert!(card.is_kept() && card.more.labels.is_some());
        // All as it was found: nothing to remember.
        card.set_labels(&list(&["api", "!!docs", "urgent"]));
        card.edited = false;
        assert_eq!((card.is_kept(), &card.more), (false, &CardMore::default()));
        card.follow_labels(list(&["other"]));
        assert_eq!(card.labels, ["other"]);
    }

    #[test]
    fn four_at_most() {
        let mut card = card(&[]);
        card.set_labels(&list(&["a", "b", "c", "d", "e"]));
        assert_eq!(card.labels.len(), 4);
    }

    #[test]
    fn the_user_knows_best_how_important_it_is() {
        let mut card = card(&[]);
        card.more.marked = 2;
        assert_eq!(card.weight(), 2);
        card.labels = list(&["a", "!!!b"]);
        assert_eq!(card.weight(), 3);
        card.more.weight = Some(0);
        assert_eq!(card.weight(), 0);
    }

    #[test]
    fn labels_and_importance_by_hand_survive_a_scan() {
        let mut board = Board::default();
        let scan = |board: &mut Board, open: Vec<Finding>| {
            let settled = Vec::new();
            board.merge(Findings::of(open, settled), Some(1), "2026-12-24");
        };
        let a = |stage| finding("a", stage, &["!api"]);
        scan(
            &mut board,
            vec![a(Stage::Doing), finding("b", Stage::Idea, &[])],
        );
        board.cards[0].set_labels(&list(&["mine"]));
        board.cards[1].more.weight = Some(3);
        // The column still follows the conversation, because nobody moved it.
        scan(&mut board, vec![a(Stage::Done)]);
        let (a_card, b_card) = (&board.cards[0], &board.cards[1]);
        assert_eq!((a_card.stage, a_card.weight()), (Stage::Done, 0));
        assert_eq!((b_card.stage, b_card.weight()), (Stage::Idea, 3));
        assert_eq!(a_card.labels, ["mine"]);
        // As before again, it is what the scan says.
        board.cards[0].set_labels(&list(&["!api"]));
        board.cards[1].more.weight = None;
        scan(&mut board, vec![]);
        assert!(board.cards.is_empty());
    }
}
