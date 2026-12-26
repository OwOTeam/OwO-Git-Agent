//! Who works on what. A card from a conversation belongs to that one. Every
//! other card can be given to one, by hand or by starting a task from it.

use std::collections::BTreeSet;

use serde::{Deserialize, Serialize};

use super::{Agent, Board, Card, Talk};

/// A conversation of the project, as the last scan saw it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Known {
    pub agent: Agent,
    pub talk: String,
    pub title: String,
    /// The one that answered last. Empty if the conversation does not say.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub model: String,
    /// When something happened there last.
    pub at: String,
}

/// A card that was given to a conversation. What is known about it is kept, in
/// case the conversation is gone one day.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Claim {
    pub agent: Agent,
    /// `None` until the agent has begun one.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub talk: Option<String>,
    /// The task of this program that it belongs to.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub task: Option<String>,
    pub title: String,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub model: String,
    pub at: String,
}

/// One conversation of a card, as it is shown.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Worker {
    pub agent: Agent,
    pub talk: Option<String>,
    pub task: Option<String>,
    pub title: String,
    /// `None` if nobody can say. It is not guessed.
    pub model: Option<String>,
    pub at: String,
    /// The card was given to it, so that can be taken back.
    pub claimed: bool,
}

impl Known {
    fn of(talk: &Talk) -> Self {
        Known {
            agent: talk.agent,
            talk: talk.id.clone(),
            title: talk.name(),
            model: talk.model.clone(),
            at: talk.updated_at.clone(),
        }
    }

    /// The claim of somebody who picks this conversation.
    pub fn claim(&self, now: &str) -> Claim {
        Claim {
            agent: self.agent,
            talk: Some(self.talk.clone()),
            task: None,
            title: self.title.clone(),
            model: self.model.clone(),
            at: now.to_owned(),
        }
    }
}

impl Claim {
    /// Whether both mean the same work. A task and its conversation do.
    fn is(&self, talk: Option<&str>, task: Option<&str>) -> bool {
        let same = |own: &Option<String>, other: Option<&str>| {
            own.as_deref().is_some_and(|own| Some(own) == other)
        };
        same(&self.talk, talk) || same(&self.task, task)
    }

    fn learn(&mut self, known: &Known) {
        if !known.title.is_empty() {
            self.title.clone_from(&known.title);
        }
        if !known.model.is_empty() {
            self.model.clone_from(&known.model);
        }
    }
}

impl Card {
    /// The heap of old ticks is no work that somebody could take on.
    pub fn can_be_claimed(&self) -> bool {
        self.more.finished.is_empty()
    }

    /// The same conversation counts once.
    pub fn claim(&mut self, claim: Claim) {
        self.unclaim(claim.talk.as_deref(), claim.task.as_deref());
        self.more.claims.push(claim);
    }

    pub fn unclaim(&mut self, talk: Option<&str>, task: Option<&str>) {
        self.more.claims.retain(|claim| !claim.is(talk, task));
    }
}

impl Board {
    /// The conversations that were just read, the latest first.
    pub fn know(&mut self, talks: &[Talk]) {
        let mut known: Vec<Known> = talks.iter().map(Known::of).collect();
        known.sort_by(|a, b| b.at.cmp(&a.at).then_with(|| a.talk.cmp(&b.talk)));
        self.more.talks = known;
        for claim in self.cards.iter_mut().flat_map(|card| &mut card.more.claims) {
            let mut all = self.more.talks.iter();
            if let Some(known) = all.find(|known| claim.is(Some(&known.talk), None)) {
                claim.learn(known);
            }
        }
    }

    /// A conversation that went on in a new file is still the same one.
    pub(super) fn follow_claims(&self, card: &mut Card) {
        for mut claim in std::mem::take(&mut card.more.claims) {
            if let Some(talk) = &mut claim.talk {
                *talk = self.newest_file(talk).to_owned();
            }
            let mut known = card.more.claims.iter_mut();
            match known.find(|known| known.is(claim.talk.as_deref(), None)) {
                Some(known) => known.task = known.task.take().or(claim.task),
                None => card.claim(claim),
            }
        }
    }

    pub fn known_talk(&self, agent: Agent, talk: &str) -> Option<&Known> {
        let talk = self.newest_file(talk);
        let mut all = self.more.talks.iter();
        all.find(|known| known.agent == agent && known.talk == talk)
    }

    /// Every conversation of a card, the latest first.
    pub fn workers(&self, card: &Card) -> Vec<Worker> {
        let claims = &card.more.claims;
        let mut workers: Vec<Worker> = claims
            .iter()
            .map(|claim| {
                let known = claim.talk.as_deref();
                let known = known.and_then(|talk| self.known_talk(claim.agent, talk));
                let mut now = claim.clone();
                if let Some(known) = known {
                    now.learn(known);
                    now.at = now.at.max(known.at.clone());
                }
                Worker {
                    agent: now.agent,
                    talk: now.talk,
                    task: now.task,
                    title: now.title,
                    model: Some(now.model).filter(|model| !model.is_empty()),
                    at: now.at,
                    claimed: true,
                }
            })
            .collect();
        let mut seen = BTreeSet::new();
        for source in &card.sources {
            let claimed = claims
                .iter()
                .any(|claim| claim.is(Some(&source.talk), None));
            // One conversation can have several quotes, the latest first.
            if claimed || !seen.insert(&source.talk) {
                continue;
            }
            let known = self.known_talk(source.agent, &source.talk);
            let model = known.map(|known| known.model.clone());
            let title = match known {
                Some(known) if source.title.is_empty() => known.title.clone(),
                _ => source.title.clone(),
            };
            workers.push(Worker {
                agent: source.agent,
                talk: Some(source.talk.clone()),
                task: None,
                title,
                model: model.filter(|model| !model.is_empty()),
                at: source.at.clone(),
                claimed: false,
            });
        }
        workers.sort_by(|a, b| b.at.cmp(&a.at));
        workers
    }
}

#[cfg(test)]
mod tests {
    use super::super::find::{Context, find};
    use super::super::{Ask, Course, Kin, Origin, Stage};
    use super::*;

    const NOW: &str = "2026-12-25T00:00:00Z";

    fn talk(id: &str, title: &str, model: &str, day: &str) -> Talk {
        let at = format!("2026-12-{day}T10:00:00Z");
        Talk {
            agent: Agent::Claude,
            id: id.to_owned(),
            title: title.to_owned(),
            model: model.to_owned(),
            requests: vec![Ask {
                at: at.clone(),
                text: format!("Please {title}"),
                ..Ask::default()
            }],
            offers: Vec::new(),
            updated_at: at,
            course: Course::default(),
            kin: Kin::default(),
        }
    }

    fn scan(board: &mut Board, talks: &[Talk]) {
        board.know(talks);
        board.merge(find(talks, &Context::default()), Some(talks.len()), NOW);
    }

    /// One card of the user and one of a conversation that has a copy.
    fn board() -> Board {
        let mut board = Board::default();
        let own = Card::manual("own".to_owned(), "Export", "", Stage::Idea, NOW);
        board.cards.push(own);
        let talks = [
            talk("old", "Log in", "claude-opus-5-5", "10"),
            talk("new", "Log in", "", "12"),
        ];
        scan(&mut board, &talks);
        board
    }

    fn own(board: &mut Board) -> &mut Card {
        let mut cards = board.cards.iter_mut();
        cards.find(|card| card.id == "own").unwrap()
    }

    fn names(board: &Board, origin: Origin) -> Vec<(String, Option<String>, bool)> {
        let card = board.cards.iter().find(|card| card.origin == origin);
        let workers = board.workers(card.unwrap()).into_iter();
        workers
            .map(|one| (one.talk.unwrap_or_default(), one.model, one.claimed))
            .collect()
    }

    #[test]
    fn a_card_names_all_its_conversations_and_guesses_no_model() {
        let board = board();
        assert_eq!(
            names(&board, Origin::Talk),
            [
                ("new".to_owned(), None, false),
                ("old".to_owned(), Some("claude-opus-5-5".to_owned()), false),
            ]
        );
        assert!(names(&board, Origin::Manual).is_empty());
    }

    #[test]
    fn a_card_can_be_given_to_a_conversation_and_taken_back() {
        let mut board = board();
        let known = board.known_talk(Agent::Claude, "old").unwrap().clone();
        assert!(board.known_talk(Agent::Codex, "old").is_none());
        for _ in 0..2 {
            own(&mut board).claim(known.claim(NOW));
        }
        let model = Some("claude-opus-5-5".to_owned());
        let given = [("old".to_owned(), model, true)];
        assert_eq!(names(&board, Origin::Manual), given);
        // The conversation got another title, and then it was deleted.
        scan(
            &mut board,
            &[talk("old", "Sign in", "claude-opus-5-6", "13")],
        );
        scan(&mut board, &[]);
        let card = own(&mut board).clone();
        let worker = board.workers(&card).remove(0);
        assert_eq!(worker.title, "Sign in");
        assert_eq!(worker.model.as_deref(), Some("claude-opus-5-6"));
        own(&mut board).unclaim(Some("old"), None);
        assert!(names(&board, Origin::Manual).is_empty());
    }

    #[test]
    fn a_conversation_without_a_title_is_called_what_the_user_wants() {
        let mut nameless = talk("c", "sort the user list", "gpt-6.2-sol", "10");
        nameless.title.clear();
        let mut board = Board::default();
        scan(&mut board, &[nameless]);
        let card = board.cards[0].clone();
        assert_eq!(board.more.talks[0].title, card.title);
        assert_eq!(board.workers(&card)[0].title, card.title);
        assert!(card.title.contains("user list"), "{}", card.title);
    }

    #[test]
    fn a_task_and_its_conversation_are_the_same_work() {
        let mut board = board();
        let begun = Claim {
            agent: Agent::Claude,
            talk: None,
            task: Some("t1".to_owned()),
            title: "Export".to_owned(),
            model: String::new(),
            at: NOW.to_owned(),
        };
        own(&mut board).claim(begun.clone());
        own(&mut board).claim(Claim {
            talk: Some("new".to_owned()),
            ..begun
        });
        assert_eq!(own(&mut board).more.claims.len(), 1);
        own(&mut board).unclaim(None, Some("t1"));
        assert!(own(&mut board).more.claims.is_empty());
    }
}
