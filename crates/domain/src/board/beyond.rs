//! What the board knows beyond version 1.0.0. That version refuses a second
//! file with anything it does not know, and a failed update goes back to it, so
//! this is saved in a third file. See ADR-0068.

use std::collections::{BTreeMap, BTreeSet};

use serde::{Deserialize, Serialize};

use super::binned::Binned;
use super::more::is_default;
use super::trash::{Cause, Piece, Trashed};
use super::{Board, Card, Origin, Source, Talk};

/// Unlike in the other files, something unknown is no error here, and so the next
/// version needs no fourth file.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Beyond {
    /// The older files of conversations that have several, by the id of the
    /// newest one.
    #[serde(skip_serializing_if = "BTreeMap::is_empty")]
    pub before: BTreeMap<String, Vec<String>>,
    /// Conversations that began with a copy of another one, by the id of that.
    #[serde(skip_serializing_if = "BTreeMap::is_empty")]
    pub forks: BTreeMap<String, Source>,
    /// Conversations in the trash that the user has heard of.
    #[serde(skip_serializing_if = "BTreeSet::is_empty")]
    pub told: BTreeSet<String>,
    /// What the user put into the trash, the latest first.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub binned: Vec<Binned>,
    /// Those that came back because somebody went on with them, until the user
    /// has heard of it.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub returned: Vec<Source>,
    /// What the user said about the archive, by the id of the conversation. For
    /// all others, the desktop app decides.
    #[serde(skip_serializing_if = "BTreeMap::is_empty")]
    pub archive: BTreeMap<String, bool>,
    /// More about those in the trash. Only filled in the file.
    #[serde(skip_serializing_if = "BTreeMap::is_empty")]
    pub trash: BTreeMap<String, InTrash>,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct InTrash {
    #[serde(skip_serializing_if = "is_default")]
    pub resent: bool,
    /// Empty if there is only one.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub files: Vec<Piece>,
}

impl Cause {
    /// The word of version 1.0.0 that comes closest.
    pub(super) fn known(self) -> Cause {
        match self {
            Cause::Resent => Cause::Copy,
            // It never gets there: these are not in the second file at all.
            Cause::Moved => Cause::Unanswered,
            other => other,
        }
    }
}

impl Board {
    /// What goes into the third file.
    pub fn beyond(&self) -> Beyond {
        let more = |item: &Trashed| InTrash {
            resent: item.cause == Cause::Resent,
            files: match &item.files[..] {
                [_] => Vec::new(),
                files => files.to_vec(),
            },
        };
        let trash = self.more.trash.iter();
        let trash = trash.map(|item| (item.talk.clone(), more(item)));
        Beyond {
            trash: trash.filter(|(_, more)| !is_default(more)).collect(),
            ..self.beyond.clone()
        }
    }

    /// Puts it together with the other two. There is no third file if version
    /// 1.0.0 was the last one. What was in the trash then is nothing new.
    pub fn know_beyond(mut self, beyond: Option<Beyond>) -> Board {
        let mut beyond = beyond.unwrap_or_else(|| Beyond {
            told: self.more.trash.iter().map(|one| one.talk.clone()).collect(),
            ..Beyond::default()
        });
        for item in &mut self.more.trash {
            let more = beyond.trash.remove(&item.talk).unwrap_or_default();
            if more.resent && item.cause == Cause::Copy {
                item.cause = Cause::Resent;
            }
            item.files = more.files;
            if item.files.is_empty() {
                let talk = item.talk.clone();
                item.files.push(Piece {
                    talk,
                    bytes: item.bytes,
                });
            }
        }
        beyond.trash.clear();
        self.beyond = beyond;
        self
    }

    /// Takes over the trash of a scan.
    pub fn throw_away(&mut self, trash: Vec<Trashed>) {
        let by_user = |item: &Trashed| item.cause == Cause::Moved;
        let (binned, trash) = trash.into_iter().partition::<Vec<_>, _>(by_user);
        self.know_binned(&binned);
        let more = &mut self.more;
        more.trash = trash;
        let is_there = |id: &String| more.trash.iter().any(|item| item.talk == *id);
        // Whoever puts something back has heard of it, also if they undo that.
        let told = &mut self.beyond.told;
        told.retain(|id| is_there(id) || more.put_back.contains(id));
    }

    /// What came into the trash since the user was told.
    pub fn new_in_trash(&self) -> impl Iterator<Item = &Trashed> {
        let trash = self.more.trash.iter();
        trash.filter(|item| !self.beyond.told.contains(&item.talk))
    }

    /// The whole trash: what the user put there, and what the rules did.
    pub fn whole_trash(&self) -> impl Iterator<Item = Trashed> {
        let binned = self.beyond.binned.iter().filter(|one| !one.missing);
        let rules = self.more.trash.iter().cloned();
        binned.map(Binned::shown).chain(rules)
    }

    /// The user has seen that these are in the trash, or came back from there.
    pub fn tell(&mut self, talks: &[String]) {
        self.beyond
            .returned
            .retain(|one| !talks.contains(&one.talk));
        let trash = self.more.trash.iter().map(|item| &item.talk);
        let seen = trash.filter(|talk| talks.contains(talk)).cloned();
        self.beyond.told.extend(seen);
    }

    /// Which conversations have several files, and which ones parted.
    pub(super) fn know_kin(&mut self, talks: &[Talk]) {
        let several = talks.iter().filter(|talk| !talk.kin.before.is_empty());
        let several = several.map(|talk| (talk.id.clone(), talk.kin.before.clone()));
        self.beyond.before = several.collect();
        let title = |id: &str| {
            let own = talks.iter().find(|talk| talk.id == id).map(Talk::name);
            let trash = || self.more.trash.iter().find(|item| item.talk == id);
            own.or_else(|| trash().map(|item| item.title.clone()))
        };
        let fork = |talk: &Talk| {
            let fork = talk.kin.fork.as_ref()?;
            let source = Source {
                agent: talk.agent,
                title: title(&fork.talk)?,
                talk: fork.talk.clone(),
                at: fork.at.clone(),
                quote: String::new(),
            };
            Some((talk.id.clone(), source))
        };
        self.beyond.forks = talks.iter().filter_map(fork).collect();
    }

    /// The id that a conversation has now, by that of any of its files.
    pub fn newest_file<'a>(&'a self, talk: &'a str) -> &'a str {
        let mut all = self.beyond.before.iter();
        let is_older = |older: &Vec<String>| older.iter().any(|id| id == talk);
        all.find(|(_, older)| is_older(older))
            .map_or(talk, |(newest, _)| newest)
    }

    /// The conversation that parted from the one of this card.
    pub(super) fn fork_of(&self, card: &Card) -> Option<Source> {
        let own = card
            .sources
            .first()
            .filter(|_| card.origin == Origin::Talk)?;
        self.beyond.forks.get(&own.talk).cloned()
    }
}

#[cfg(test)]
mod tests {
    use super::super::Agent;
    use super::*;

    fn item(talk: &str, cause: Cause, files: &[&str]) -> Trashed {
        let files = files.iter().map(|file| Piece {
            talk: (*file).to_owned(),
            bytes: 5,
        });
        let files: Vec<Piece> = files.collect();
        Trashed {
            agent: Agent::Claude,
            talk: talk.to_owned(),
            title: String::new(),
            opening: String::new(),
            cause,
            newer: None,
            at: String::new(),
            bytes: 5 * files.len() as u64,
            files,
        }
    }

    fn told(board: &Board) -> Vec<&str> {
        board.new_in_trash().map(|item| &item.talk[..]).collect()
    }

    #[test]
    fn the_second_file_has_only_words_that_version_1_0_0_knows() {
        let mut board = Board::default();
        board.throw_away(vec![
            item("a", Cause::Resent, &["a0", "a"]),
            item("b", Cause::Limit, &["b"]),
        ]);
        let (first, rest) = board.split();
        let causes: Vec<Cause> = rest.board.trash.iter().map(|item| item.cause).collect();
        assert_eq!(causes, [Cause::Copy, Cause::Limit]);
        let beyond = board.beyond();
        assert_eq!(beyond.trash.keys().collect::<Vec<_>>(), ["a"]);
        let again = first.join(rest).know_beyond(Some(beyond));
        assert_eq!(again.more, board.more);
    }

    #[test]
    fn each_batch_is_told_once() {
        let mut board = Board::default();
        board.throw_away(vec![item("a", Cause::Limit, &["a"])]);
        assert_eq!(told(&board), ["a"]);
        board.tell(&["a".to_owned(), "unknown".to_owned()]);
        assert!(told(&board).is_empty() && board.beyond.told.len() == 1);
        board.throw_away(vec![
            item("a", Cause::Limit, &["a"]),
            item("b", Cause::Login, &["b"]),
        ]);
        assert_eq!(told(&board), ["b"]);

        // What version 1.0.0 had in the trash is no news.
        let (first, mut rest) = board.split();
        rest.board.trash.pop();
        let again = first.join(rest).know_beyond(None);
        assert!(told(&again).is_empty());
    }
}
