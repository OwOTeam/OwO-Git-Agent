//! Which words of a card are the user's own. Better rules may give a card
//! another title, even if the user has moved it, but never one they changed.

use std::collections::BTreeMap;

use super::{Card, Entry, Finding, Origin};

impl Card {
    /// Before the first change by the user, all words are those of the rules.
    pub(super) fn remember_words(&mut self) {
        if self.is_named_by_rules() {
            self.more.given = Some(Entry {
                title: self.title.clone(),
                note: self.note.clone(),
            });
        }
    }

    /// Takes over the title and the description of a scan, each only if the
    /// user left it as it was. Cards changed with version 0.1.0 do not know how
    /// it was, but the rules of that time are in `former`.
    pub(super) fn follow_words(&mut self, finding: &Finding, former: &BTreeMap<String, String>) {
        if !self.edited || !self.is_named_by_rules() {
            return;
        }
        let given = self.more.given.take().or_else(|| {
            let title = former.get(&self.id)?.clone();
            let note = String::new();
            Some(Entry { title, note })
        });
        let Some(given) = given else { return };
        if self.title == given.title {
            self.title.clone_from(&finding.title);
        }
        if self.note == given.note {
            self.note.clone_from(&finding.note);
        }
        self.more.given = Some(Entry {
            title: finding.title.clone(),
            note: finding.note.clone(),
        });
    }

    fn is_named_by_rules(&self) -> bool {
        matches!(self.origin, Origin::Talk | Origin::Leftover)
    }
}

#[cfg(test)]
impl super::Findings {
    /// For tests that have nothing to do with former titles.
    pub(super) fn of(open: Vec<Finding>, settled: Vec<String>) -> Self {
        super::Findings {
            open,
            settled,
            ..Self::default()
        }
    }
}

#[cfg(test)]
mod tests {
    use super::super::find::{Context, find};
    use super::super::{Agent, Ask, Board, Course, Stage, Talk};

    const REPLY: &str = "好了。\n\n还没做的：\n- **深色模式的图标，以后再说**：等设计稿\n";

    fn board(board: &mut Board, title: &str) {
        let talk = Talk {
            agent: Agent::Claude,
            id: "a".to_owned(),
            title: title.to_owned(),
            requests: vec![Ask {
                at: "2026-12-10".to_owned(),
                text: "改样式".to_owned(),
                reply: REPLY.to_owned(),
                ..Ask::default()
            }],
            offers: Vec::new(),
            updated_at: "2026-12-10".to_owned(),
            course: Course::default(),
        };
        board.merge(find(&[talk], &Context::default()), Some(1), "2026-12-24");
    }

    fn words(board: &Board) -> Vec<(&str, &str)> {
        let cards = board.cards.iter();
        cards
            .map(|card| (&card.title[..], &card.note[..]))
            .collect()
    }

    #[test]
    fn a_moved_card_follows_the_rules_until_the_user_writes_something() {
        let mut it = Board::default();
        board(&mut it, "样式");
        let own = [("深色模式的图标", "以后再说：等设计稿"), ("样式", "改样式")];
        assert_eq!(words(&it), own);
        // Version 0.1.0 had half a sentence, and the user moved both cards.
        for (card, title) in it.cards.iter_mut().zip(["等设计稿", "样式"]) {
            card.title = title.to_owned();
            card.note = String::new();
            card.change(title, "", Stage::Planned, "2026-12-11");
            card.more.given = None;
        }
        board(&mut it, "样式。");
        assert_eq!(words(&it), own);
        assert!(it.cards.iter().all(|card| card.stage == Stage::Planned));

        // From now on, one of the words is the user's.
        it.cards[0].change("图标", "以后再说：等设计稿", Stage::Planned, "2026-12-12");
        it.cards[1].change("样式", "", Stage::Planned, "2026-12-12");
        board(&mut it, "[WIP] 新样式");
        assert_eq!(words(&it), [("图标", "以后再说：等设计稿"), ("新样式", "")]);
    }
}
