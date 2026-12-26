//! Which words of a card are not those of the rules, because the user wrote
//! them or agreed to those of a model. Better rules may give a card another
//! title, even if the user has moved it, but never one of these.

use std::collections::BTreeMap;

use super::naming::Named;
use super::{Board, Card, Entry, Finding, Origin, title};

impl Entry {
    fn of(finding: &Finding) -> Self {
        Entry {
            title: finding.title.clone(),
            note: finding.note.clone(),
        }
    }
}

impl Card {
    /// Before the first change, all words are those of the rules.
    pub(super) fn remember_words(&mut self) {
        if self.is_read() && self.more.given.is_none() {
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
        let is_changed = self.edited || self.more.given.is_some();
        if !is_changed || !self.is_read() {
            return;
        }
        let given = self.more.given.take().or_else(|| {
            let title = former.get(&self.id)?.clone();
            let note = String::new();
            Some(Entry { title, note })
        });
        // The line of a card is known by its id, whoever changed the card.
        let given = given.or_else(|| self.is_line().then(|| Entry::of(finding)));
        let Some(given) = given else { return };
        if self.title == given.title {
            self.title.clone_from(&finding.title);
        }
        if self.note == given.note {
            self.note.clone_from(&finding.note);
        }
        self.more.given = Some(Entry::of(finding));
    }

    /// For a card that is otherwise what the scan says.
    pub(super) fn keep_words(&mut self, old: Card) {
        if old.more.given.is_some() {
            self.title = old.title;
            self.note = old.note;
            self.more.given = old.more.given;
        }
    }

    /// Whether the title or the description is not what the rules say.
    pub fn is_renamed(&self) -> bool {
        let given = self.more.given.as_ref();
        given.is_some_and(|given| given.title != self.title || given.note != self.note)
    }

    /// Whether each scan finds words for it.
    fn is_read(&self) -> bool {
        self.is_named_by_rules() || self.is_line()
    }

    /// Whether the rules had to find a title in a conversation.
    fn is_named_by_rules(&self) -> bool {
        matches!(self.origin, Origin::Talk | Origin::Leftover)
    }
}

impl Board {
    /// Takes over words the user agreed to. The cards stay where they are and
    /// go on following their conversations. Cards that are gone need none.
    pub fn name(&mut self, names: &[Named]) {
        for named in names {
            let mut cards = self.cards.iter_mut();
            let card = cards.find(|card| card.id == named.card && card.is_named_by_rules());
            let Some(card) = card else { continue };
            card.remember_words();
            card.title = title::read(&named.title).name.to_owned();
            card.note = named.note.trim().to_owned();
            if !card.edited && !card.is_renamed() {
                card.more.given = None;
            }
        }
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
    use super::super::{Agent, Ask, Board, Course, Kin, Stage, Talk};

    const REPLY: &str = "好了。\n\n还没做的：\n- **深色模式的图标，以后再说**：等设计稿\n";

    fn board(board: &mut Board, title: &str) {
        let talk = Talk {
            agent: Agent::Claude,
            model: String::new(),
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
            kin: Kin::default(),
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
