//! Conversations in the archive. The Claude desktop app has one of its own, and
//! the user can say something else here, which counts more. What is archived
//! never goes to the trash, and its card stays where it is. See ADR-0069.

use std::collections::BTreeMap;
use std::sync::Arc;

use serde::{Deserialize, Serialize};

use super::find::{QUOTE_CHARS, TITLE_CHARS};
use super::{Agent, Board, Talk, shorten};

/// Who put a conversation into the archive.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Archiver {
    /// The Claude desktop app.
    App,
    /// The user, in this program.
    User,
}

/// What the desktop app knows, by the ids of files. Whoever is not in there is
/// not archived.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct AppArchive {
    /// The file with which a conversation goes on.
    pub current: BTreeMap<String, bool>,
    /// Those that it had before.
    pub before: BTreeMap<String, bool>,
}

impl AppArchive {
    /// One of the conversations of the app. An older one can be known by the
    /// same file, and if one of both is still in use, it is not archived.
    pub fn add(&mut self, current: String, before: Vec<String>, archived: bool) {
        let note = |known: &mut BTreeMap<String, bool>, id: String| {
            let value = known.entry(id).or_insert(archived);
            *value &= archived;
        };
        note(&mut self.current, current);
        for id in before {
            note(&mut self.before, id);
        }
    }
}

/// A conversation in the archive, as it stands in the list.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct ArchivedTalk {
    pub agent: Agent,
    pub talk: String,
    pub title: String,
    /// How it begins.
    pub opening: String,
    pub at: String,
    pub by: Archiver,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Archived {
    app: Arc<AppArchive>,
    own: BTreeMap<String, bool>,
}

impl Archived {
    /// By the ids of the files of one conversation, the newest first.
    pub fn by(&self, files: &[&String]) -> Option<Archiver> {
        let first = |known: &BTreeMap<String, bool>| {
            let mut files = files.iter();
            files.find_map(|id| known.get(*id).copied())
        };
        match first(&self.own) {
            Some(own) => own.then_some(Archiver::User),
            None => self.in_app(files).then_some(Archiver::App),
        }
    }

    pub fn of(&self, talk: &Talk) -> Option<Archiver> {
        self.by(&newest_first(talk))
    }

    pub fn holds(&self, talk: &Talk) -> bool {
        self.of(talk).is_some()
    }

    /// Those that are archived, whoever was active last first.
    pub fn list(&self, talks: &[Talk]) -> Vec<ArchivedTalk> {
        let view = |talk: &Talk| {
            Some(ArchivedTalk {
                by: self.of(talk)?,
                agent: talk.agent,
                talk: talk.id.clone(),
                title: shorten(&talk.name(), TITLE_CHARS),
                opening: shorten(talk.opening(), QUOTE_CHARS),
                at: talk.updated_at.clone(),
            })
        };
        let mut list: Vec<ArchivedTalk> = talks.iter().filter_map(view).collect();
        list.sort_by(|a, b| b.at.cmp(&a.at));
        list
    }

    fn in_app(&self, files: &[&String]) -> bool {
        let first = |known: &BTreeMap<String, bool>| {
            let mut files = files.iter();
            files.find_map(|id| known.get(*id).copied())
        };
        let app = first(&self.app.current).or_else(|| first(&self.app.before));
        app.unwrap_or(false)
    }
}

fn newest_first(talk: &Talk) -> Vec<&String> {
    let mut files: Vec<&String> = talk.files().collect();
    files.reverse();
    files
}

impl Board {
    /// What the desktop app says, together with what the user said here.
    pub fn archived(&self, app: impl Into<Arc<AppArchive>>) -> Archived {
        Archived {
            app: app.into(),
            own: self.beyond.archive.clone(),
        }
    }

    /// Puts a conversation into the archive or takes it out. Only what differs
    /// from the desktop app is noted, so that it counts again after that.
    pub fn archive(&mut self, talk: &Talk, archived: bool, known: &Archived) {
        let own = &mut self.beyond.archive;
        own.retain(|id, _| !talk.is(id));
        if archived != known.in_app(&newest_first(talk)) {
            own.insert(talk.id.clone(), archived);
        }
        if archived {
            self.unbin(&talk.id);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::board::kin::tests::talk;

    fn app(archived: bool) -> AppArchive {
        let mut app = AppArchive::default();
        app.add("new".to_owned(), vec!["old".to_owned()], archived);
        app
    }

    fn whole() -> Talk {
        let mut talk = talk("new", "Import", "u0 m1");
        talk.kin.before = vec!["old".to_owned()];
        talk
    }

    #[test]
    fn the_app_archives_a_conversation_by_any_of_its_files() {
        let board = Board::default();
        let of = |app: AppArchive, talk: &Talk| board.archived(app).of(talk);
        assert_eq!(of(app(true), &whole()), Some(Archiver::App));
        assert_eq!(of(app(false), &whole()), None);
        let older = talk("old", "Import", "u0 m1");
        assert_eq!(of(app(true), &older), Some(Archiver::App));
        assert_eq!(of(app(true), &talk("other", "", "u0 m1")), None);
        // The file with which it goes on says more than an older one.
        let mut both = app(true);
        both.add("old".to_owned(), Vec::new(), false);
        assert_eq!(of(both.clone(), &whole()), Some(Archiver::App));
        assert_eq!(of(both, &older), None);
        // Two entries for one file: it is still in use.
        let mut both = app(true);
        both.add("new".to_owned(), Vec::new(), false);
        assert_eq!(of(both, &whole()), None);
    }

    #[test]
    fn the_user_can_say_something_else_than_the_app() {
        let mut board = Board::default();
        let known = board.archived(app(true));
        board.archive(&whole(), false, &known);
        assert_eq!(board.archived(app(true)).of(&whole()), None);
        // It went on in another file, and the answer still counts.
        let mut later = whole();
        later.id = "third".to_owned();
        later.kin.before.push("new".to_owned());
        assert_eq!(board.archived(app(true)).of(&later), None);
        // Back to what the app says: nothing is noted any more.
        let known = board.archived(app(true));
        board.archive(&later, true, &known);
        assert!(board.beyond.archive.is_empty());
        assert_eq!(board.archived(app(true)).of(&later), Some(Archiver::App));

        let known = board.archived(AppArchive::default());
        board.archive(&whole(), true, &known);
        let by = board.archived(AppArchive::default()).of(&whole());
        assert_eq!(by, Some(Archiver::User));
    }
}
