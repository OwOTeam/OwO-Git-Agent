//! Tells conversations worth a card from those that came to nothing: nobody
//! answered them, or a newer copy says the same. Only the board forgets them.
//! Their files stay until the user deletes them, see ADR-0034.

use std::collections::{BTreeMap, BTreeSet};

use serde::{Deserialize, Serialize};

use super::find::{QUOTE_CHARS, TITLE_CHARS};
use super::{Agent, Board, Origin, Talk, shorten, title};

/// How a conversation went, besides the words.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Course {
    /// One entry for everything the agent said or did, the same in a copy.
    pub answers: BTreeSet<String>,
    /// What went wrong last.
    pub trouble: Option<Cause>,
    /// The first command of a conversation without any request.
    pub command: String,
}

/// Why a conversation is in the trash.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Cause {
    /// The plan or the credit was used up.
    Limit,
    /// Nobody was signed in.
    Login,
    /// The service answered with an error.
    Failed,
    /// The user stopped it before the first answer.
    Interrupted,
    /// Nothing but a command such as `/model`.
    Command,
    /// No answer, and no hint why.
    Unanswered,
    /// A newer conversation has all its answers.
    Copy,
}

/// A conversation in the trash.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Trashed {
    pub agent: Agent,
    pub talk: String,
    pub title: String,
    /// How it begins.
    pub opening: String,
    pub cause: Cause,
    /// The conversation that took its place, if it is a copy.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub newer: Option<String>,
    pub at: String,
    /// Size of its file.
    pub bytes: u64,
}

/// What must not end up in the trash.
#[derive(Debug, Clone, Default)]
pub struct Spared {
    /// Conversations the user put back, or that this program works with.
    pub talks: BTreeSet<String>,
    /// These stay without an answer, too: the user did something to their card.
    pub unanswered: BTreeSet<String>,
    /// Whatever happened later may still go on.
    pub active_since: String,
}

/// The conversations that are worth reading, and those that are not.
pub fn sort_out(talks: Vec<Talk>, spared: &Spared) -> (Vec<Talk>, Vec<Trashed>) {
    let newer = newer_copies(&talks);
    let mut causes: BTreeMap<String, Option<(Cause, Option<String>)>> = BTreeMap::new();
    for (talk, copy) in talks.iter().zip(newer) {
        let cause = cause(talk, copy, spared);
        // A conversation that was moved has two files. Both have to agree.
        causes
            .entry(talk.id.clone())
            .and_modify(|known| {
                if cause.is_none() {
                    *known = None;
                }
            })
            .or_insert(cause);
    }
    let mut kept = Vec::new();
    let mut trash: Vec<Trashed> = Vec::new();
    for talk in talks {
        let Some((cause, newer)) = causes[&talk.id].clone() else {
            // A command alone says nothing about the project.
            if !talk.requests.is_empty() {
                kept.push(talk);
            }
            continue;
        };
        if !trash.iter().any(|known| known.talk == talk.id) {
            trash.push(Trashed {
                agent: talk.agent,
                title: shorten(&talk.title, TITLE_CHARS),
                opening: shorten(talk.opening(), QUOTE_CHARS),
                cause,
                newer,
                at: talk.updated_at,
                bytes: 0,
                talk: talk.id,
            });
        }
    }
    trash.sort_by(|a, b| b.at.cmp(&a.at));
    (kept, trash)
}

fn cause(talk: &Talk, copy: Option<&Talk>, spared: &Spared) -> Option<(Cause, Option<String>)> {
    if spared.talks.contains(&talk.id) || talk.updated_at > spared.active_since {
        return None;
    }
    if let Some(copy) = copy {
        return Some((Cause::Copy, Some(copy.id.clone())));
    }
    // Whoever writes a mark into the title still needs it.
    let marked = title::read(&talk.title).state.is_some();
    if !talk.course.answers.is_empty() || marked || spared.unanswered.contains(&talk.id) {
        return None;
    }
    let without_words = if talk.requests.is_empty() {
        Cause::Command
    } else {
        Cause::Unanswered
    };
    Some((talk.course.trouble.unwrap_or(without_words), None))
}

/// For every conversation the newest one that has all its answers, if there is
/// one. The words of the user do not count: the copy exists because they were
/// changed.
fn newer_copies(talks: &[Talk]) -> Vec<Option<&Talk>> {
    let mut holders: BTreeMap<&str, Vec<usize>> = BTreeMap::new();
    for (index, talk) in talks.iter().enumerate() {
        for answer in &talk.course.answers {
            holders.entry(answer).or_default().push(index);
        }
    }
    // Of two that are the same, one has to stay.
    let age = |talk: &Talk| {
        let answers = talk.course.answers.len();
        (talk.updated_at.clone(), answers, talk.id.clone())
    };
    let newer = |(index, talk): (usize, &Talk)| {
        let first = talk.course.answers.first()?;
        let others = holders[first.as_str()]
            .iter()
            .filter(|other| **other != index);
        let others = others.map(|other| &talks[*other]);
        others
            .filter(|other| other.agent == talk.agent && other.id != talk.id)
            .filter(|other| age(other) > age(talk))
            .filter(|other| talk.course.answers.is_subset(&other.course.answers))
            .max_by_key(|other| age(other))
    };
    talks.iter().enumerate().map(newer).collect()
}

impl Board {
    /// Conversations without an answer that stay because the user did something
    /// to their card.
    pub fn talks_of_kept_cards(&self) -> BTreeSet<String> {
        let kept = self.cards.iter().filter(|card| card.is_kept());
        let own = kept.filter(|card| card.origin == Origin::Talk);
        own.flat_map(|card| card.sources.iter().map(|source| source.talk.clone()))
            .collect()
    }

    /// The user wants to see these on the board, whatever the rules say. With
    /// `false`, the rules decide again.
    pub fn put_talks_back(&mut self, talks: &[String], back: bool) {
        for talk in talks {
            let is_known = self.more.trash.iter().any(|item| item.talk == *talk);
            if !back {
                self.more.put_back.remove(talk);
            } else if is_known {
                self.more.put_back.insert(talk.clone());
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::super::{Ask, Card, Source, Stage};
    use super::*;

    fn talk(id: &str, day: u8, answers: &[&str]) -> Talk {
        let ask = Ask {
            at: format!("2026-12-{day:02}"),
            text: format!("ask {id}"),
            ..Ask::default()
        };
        Talk {
            agent: Agent::Claude,
            model: String::new(),
            id: id.to_owned(),
            title: String::new(),
            requests: vec![ask],
            offers: Vec::new(),
            updated_at: format!("2026-12-{day:02}"),
            course: Course {
                answers: answers.iter().map(|&answer| answer.to_owned()).collect(),
                ..Course::default()
            },
        }
    }

    fn spared() -> Spared {
        Spared {
            active_since: "2026-12-20".to_owned(),
            ..Spared::default()
        }
    }

    fn sorted(talks: &[Talk], spared: &Spared) -> (Vec<String>, Vec<(String, Cause)>) {
        let (kept, trash) = sort_out(talks.to_vec(), spared);
        let kept = kept.into_iter().map(|talk| talk.id).collect();
        let trash = trash.into_iter().map(|item| (item.talk, item.cause));
        (kept, trash.collect())
    }

    #[test]
    fn what_nobody_answered_goes_and_says_why() {
        let mut limit = talk("limit", 3, &[]);
        limit.course.trouble = Some(Cause::Limit);
        let mut command = talk("command", 2, &[]);
        command.requests.clear();
        command.course.command = "/model".to_owned();
        let talks = [
            limit,
            command,
            talk("silent", 1, &[]),
            talk("good", 1, &["1"]),
        ];
        let (kept, trash) = sort_out(talks.to_vec(), &spared());
        assert_eq!(kept.len(), 1);
        let short = trash.iter().map(|item| (item.opening.as_str(), item.cause));
        let short: Vec<_> = short.collect();
        assert_eq!(
            short,
            [
                ("ask limit", Cause::Limit),
                ("/model", Cause::Command),
                ("ask silent", Cause::Unanswered)
            ]
        );
    }

    #[test]
    fn nothing_that_still_matters_goes() {
        // It was used up later, after some work.
        let mut later = talk("later", 1, &["1"]);
        later.course.trouble = Some(Cause::Limit);
        // Somebody may be waiting for the first answer.
        let running = talk("running", 21, &[]);
        let mut marked = talk("marked", 1, &[]);
        marked.title = "[WIP] Sign-in".to_owned();
        let back = talk("back", 1, &[]);
        let mut spared = spared();
        spared.talks.insert("back".to_owned());
        spared.unanswered.insert("touched".to_owned());
        let talks = [later, running, marked, back, talk("touched", 1, &[])];
        let (kept, trash) = sorted(&talks, &spared);
        assert_eq!(kept, ["later", "running", "marked", "back", "touched"]);
        assert_eq!(trash, []);
    }

    #[test]
    fn an_old_copy_goes_unless_it_knows_more() {
        let talks = [
            talk("old", 1, &["1", "2"]),
            talk("own way", 2, &["1", "3"]),
            talk("new", 4, &["1", "2", "4"]),
        ];
        let (kept, trash) = sorted(&talks, &spared());
        assert_eq!(kept, ["own way", "new"]);
        assert_eq!(trash, [("old".to_owned(), Cause::Copy)]);
        let (_, trash) = sort_out(talks.to_vec(), &spared());
        assert_eq!(trash[0].newer.as_deref(), Some("new"));
        // The newer one has less, because its first answers were enough.
        let talks = [talk("long", 1, &["1", "2"]), talk("short", 2, &["1"])];
        assert_eq!(sorted(&talks, &spared()).1, []);
        // Of two that are the same, the last one stays, whatever comes first.
        let same = [talk("b", 1, &["1"]), talk("a", 1, &["1"])];
        assert_eq!(sorted(&same, &spared()).0, ["b"]);
        let mut other = same.clone();
        other[1].agent = Agent::Codex;
        assert_eq!(sorted(&other, &spared()).0, ["b", "a"]);
    }

    #[test]
    fn both_files_of_a_conversation_have_to_agree() {
        let talks = [talk("moved", 1, &[]), talk("moved", 2, &["1"])];
        assert_eq!(sorted(&talks, &spared()).0, ["moved", "moved"]);
        let talks = [talk("moved", 1, &[]), talk("moved", 2, &[])];
        assert_eq!(sorted(&talks, &spared()).1.len(), 1);
    }

    #[test]
    fn a_card_the_user_changed_keeps_its_conversation() {
        let mut board = Board::default();
        for (id, edited) in [("a", true), ("b", false)] {
            let mut card = Card::manual(id.to_owned(), "Card", "", Stage::Doing, "2026-12-01");
            card.origin = Origin::Talk;
            card.edited = edited;
            card.sources = vec![Source {
                agent: Agent::Claude,
                talk: format!("talk {id}"),
                title: String::new(),
                at: String::new(),
                quote: String::new(),
            }];
            board.cards.push(card);
        }
        let kept: Vec<_> = board.talks_of_kept_cards().into_iter().collect();
        assert_eq!(kept, ["talk a"]);
        let ids = ["silent".to_owned(), "made up".to_owned()];
        board.more.trash = sort_out(vec![talk("silent", 1, &[])], &spared()).1;
        board.put_talks_back(&ids, true);
        assert_eq!(board.more.put_back.iter().collect::<Vec<_>>(), ["silent"]);
        board.put_talks_back(&ids, false);
        assert!(board.more.put_back.is_empty());
    }
}
