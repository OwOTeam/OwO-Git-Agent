//! Takes over what a model made of the board. Every card it writes must point at real
//! conversations or cards, and nothing the user changed is touched.

use serde::Deserialize;

use super::advice::Advice;
use super::question::{Question, is_free};
use super::rest::nearest;
use super::{Board, Card, Finding, Origin, Overview, Reason, Source, Stage, shorten};
use crate::diff::fingerprint;

const TITLE_CHARS: usize = 60;
const NOTE_CHARS: usize = 400;
const QUOTE_CHARS: usize = 400;

/// What a model answers.
#[derive(Debug, Clone, Default, PartialEq, Eq, Deserialize)]
pub struct SummaryReply {
    #[serde(default)]
    pub overview: String,
    #[serde(default)]
    pub cards: Vec<ModelCard>,
    /// What to do first.
    #[serde(default)]
    pub order: Vec<Advice>,
}

#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
pub struct ModelCard {
    pub title: String,
    #[serde(default)]
    pub note: String,
    pub stage: Stage,
    /// Counted from 1, as shown to the model.
    #[serde(default)]
    pub conversations: Vec<usize>,
    #[serde(default)]
    pub replaces: Vec<usize>,
}

impl Board {
    /// Puts the cards of a model in the place of those it names.
    pub fn apply_summary(&mut self, reply: SummaryReply, question: &Question, now: &str) {
        let order = self.more.order;
        self.forget_summary();
        let mut written = Vec::new();
        for item in reply.cards {
            let numbered = |numbers: &[usize], len: usize| -> Vec<usize> {
                let valid = numbers.iter().filter(|number| (1..=len).contains(*number));
                valid.map(|number| number - 1).collect()
            };
            let talks = numbered(&item.conversations, question.talks.len());
            let replaced: Vec<&String> = numbered(&item.replaces, question.cards.len())
                .into_iter()
                .map(|index| &question.cards[index])
                .collect();
            let title = shorten(&item.title, TITLE_CHARS);
            // Without a source, nobody could check it.
            if title.is_empty() || (talks.is_empty() && replaced.is_empty()) {
                written.push(None);
                continue;
            }
            let id = self.add_model_card(&title, &item, &talks, &replaced, question, now);
            written.push(Some(id));
        }
        self.suggest(reply.order, &written, question, now);
        if self.more.suggested.is_some() {
            self.more.order = order;
        }
        let text = reply.overview.trim();
        self.overview = (!text.is_empty()).then(|| Overview {
            text: text.to_owned(),
            at: now.to_owned(),
            left_out: question.left_out,
        });
    }

    fn add_model_card(
        &mut self,
        title: &str,
        item: &ModelCard,
        talks: &[usize],
        replaced: &[&String],
        question: &Question,
        now: &str,
    ) -> String {
        let mut sources: Vec<Source> = Vec::new();
        let mut open_steps = Vec::new();
        let mut labels: Vec<String> = Vec::new();
        let mut weight = 0;
        let mut marked: Option<(&str, Stage, Option<Reason>)> = None;
        let mut at = "";
        for card in self
            .cards
            .iter()
            .filter(|card| replaced.contains(&&card.id))
        {
            sources.extend(card.sources.iter().cloned());
            open_steps.extend(card.open_steps.iter().cloned());
            for label in &card.labels {
                if !labels.contains(label) {
                    labels.push(label.clone());
                }
            }
            weight = weight.max(card.more.marked);
            at = at.max(&card.updated_at);
            let by_user = matches!(
                card.reason,
                Some(Reason::Marked | Reason::Waiting | Reason::Paused)
            );
            if by_user && marked.is_none_or(|(at, _, _)| at < card.updated_at.as_str()) {
                marked = Some((&card.updated_at, card.stage, card.reason));
            }
        }
        for index in talks {
            let talk = &question.talks[*index];
            at = at.max(&talk.updated_at);
            if !sources.iter().any(|source| source.talk == talk.id) {
                sources.push(Source {
                    agent: talk.agent,
                    talk: talk.id.clone(),
                    title: shorten(&talk.title, TITLE_CHARS),
                    at: talk.updated_at.clone(),
                    quote: shorten(talk.opening(), QUOTE_CHARS),
                });
            }
        }
        let mut names: Vec<&str> = replaced.iter().map(|id| id.as_str()).collect();
        names.sort_unstable();
        let id = fingerprint(format!("model {title} {}", names.join(" ")).as_bytes());
        // What the user wrote into a title wins over the model, which knows
        // nothing of what the user has checked or put away.
        let (stage, reason) = marked.map_or((nearest(item.stage), None), |(_, stage, reason)| {
            (stage, reason)
        });
        let at = if at.is_empty() { now } else { at }.to_owned();
        if self.card(&id).is_none() {
            self.cards.push(Card::found(Finding {
                id: id.clone(),
                title: title.to_owned(),
                note: shorten(&item.note, NOTE_CHARS),
                stage,
                origin: Origin::Model,
                reason,
                labels,
                weight,
                open_steps,
                sources,
                file: None,
                seen: None,
                unsorted: false,
                finished: Vec::new(),
                at,
            }));
        }
        for card in &mut self.cards {
            if is_free(card) && card.merged_into.is_none() && replaced.contains(&&card.id) {
                card.merged_into = Some(id.clone());
            }
        }
        id
    }

    /// Takes back what a model did. Cards it stood for appear again.
    pub fn forget_summary(&mut self) {
        self.overview = None;
        self.forget_suggestion();
        self.cards
            .retain(|card| card.origin != Origin::Model || card.is_kept());
        let left: Vec<String> = self.cards.iter().map(|card| card.id.clone()).collect();
        for card in &mut self.cards {
            card.merged_into = card.merged_into.take().filter(|id| left.contains(id));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::super::kin::Kin;
    use super::super::question::question;
    use super::super::trash::Course;
    use super::super::{Agent, Ask, Findings, Talk};
    use super::*;
    use crate::model::Language;

    fn talk(id: &str, day: &str, text: &str) -> Talk {
        Talk {
            agent: Agent::Claude,
            model: String::new(),
            id: id.to_owned(),
            title: format!("Talk {id}"),
            requests: vec![Ask {
                at: day.to_owned(),
                text: text.to_owned(),
                reply: "ok".to_owned(),
                steps: Vec::new(),
                summary: false,
            }],
            offers: Vec::new(),
            updated_at: day.to_owned(),
            course: Course::default(),
            kin: Kin::default(),
        }
    }

    fn finding(id: &str, stage: Stage, reason: Reason) -> Finding {
        Finding {
            id: id.to_owned(),
            title: format!("Card {id}"),
            note: String::new(),
            stage,
            origin: Origin::Talk,
            reason: Some(reason),
            labels: Vec::new(),
            weight: 0,
            open_steps: Vec::new(),
            sources: Vec::new(),
            file: None,
            seen: None,
            unsorted: false,
            finished: Vec::new(),
            at: "2026-12-10".to_owned(),
        }
    }

    fn start() -> (Board, Question) {
        let mut board = Board::default();
        let open = vec![
            finding("a", Stage::Doing, Reason::Marked),
            finding("b", Stage::Idea, Reason::Mentioned),
        ];
        let settled = Vec::new();
        board.merge(Findings::of(open, settled), Some(2), "2026-12-24");
        let talks = [
            talk("t1", "2026-12-01", "old"),
            talk("t2", "2026-12-09", "new"),
        ];
        let question = question(Language::English, "shop", &talks, &board, 20_000);
        (board, question)
    }

    fn card(title: &str, conversations: &[usize], replaces: &[usize]) -> ModelCard {
        ModelCard {
            title: title.to_owned(),
            note: "why".to_owned(),
            stage: Stage::Done,
            conversations: conversations.to_vec(),
            replaces: replaces.to_vec(),
        }
    }

    fn apply(board: &mut Board, question: &Question, cards: Vec<ModelCard>) {
        let overview = "Fine.".to_owned();
        let order = Vec::new();
        let reply = SummaryReply {
            overview,
            cards,
            order,
        };
        board.apply_summary(reply, question, "2026-12-24");
    }

    fn shown(board: &Board) -> Vec<(String, Stage)> {
        let shown = board.shown().into_iter();
        let mut shown: Vec<_> = shown
            .map(|item| (item.card.title, item.card.stage))
            .collect();
        shown.sort_by(|a, b| a.0.cmp(&b.0));
        shown
    }

    #[test]
    fn newest_conversations_come_first_and_the_rest_is_counted() {
        let (board, all) = start();
        assert_eq!(all.talks[0].id, "t2");
        assert_eq!((all.cards.len(), all.left_out), (2, 0));
        let room = all.user.chars().count() - 20;
        let less = question(Language::German, "shop", &all.talks, &board, room);
        assert_eq!((less.talks.len(), less.left_out), (1, 1));
    }

    #[test]
    fn a_card_needs_a_real_source_and_the_mark_of_the_user_wins() {
        let (mut board, question) = start();
        let cards = vec![
            card("Together", &[1, 7], &[1, 2]),
            card("Made up", &[9], &[]),
        ];
        apply(&mut board, &question, cards);
        assert_eq!(shown(&board), [("Together".to_owned(), Stage::Doing)]);
        assert_eq!(board.cards[2].sources[0].talk, "t2");
    }

    #[test]
    fn undo_brings_the_old_cards_back_but_keeps_what_was_edited() {
        let (mut board, question) = start();
        apply(
            &mut board,
            &question,
            vec![card("X", &[], &[1]), card("Y", &[], &[2])],
        );
        board.cards[3].change("Y2", "", Stage::Planned, "2026-12-24");
        board.forget_summary();
        assert_eq!(
            shown(&board),
            [
                ("Card a".to_owned(), Stage::Doing),
                ("Y2".to_owned(), Stage::Planned)
            ]
        );
        assert_eq!(board.overview, None);
    }

    #[test]
    fn the_card_of_a_model_follows_its_conversation() {
        let (mut board, question) = start();
        apply(&mut board, &question, vec![card("X", &[], &[1])]);
        let open = vec![finding("a", Stage::Done, Reason::Marked)];
        board.merge(
            Findings::of(open, vec!["b".to_owned()]),
            Some(2),
            "2026-12-24",
        );
        assert_eq!(shown(&board), [("X".to_owned(), Stage::Done)]);
    }
}
