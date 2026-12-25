//! What the line says about a command: whose it is, and what it is called.

use std::ffi::{OsStr, OsString};
use std::path::PathBuf;

use owo_git_domain::queue::{Bytes, Importance, Kind, Run, Ticket, Who};
use owo_git_domain::queue::{expected, kind, needed, shown};

use super::room::Room;
use super::{Line, now};
use crate::error::Result;
use crate::git::Git;
use crate::keyed::digest;

/// A command for which somebody wants a place.
#[derive(Debug, Clone)]
pub struct Request {
    pub words: Vec<OsString>,
    pub folder: PathBuf,
    pub importance: Importance,
    pub who: Who,
    /// What the user or an agent calls it, for the list.
    pub name: Option<String>,
}

impl Request {
    /// The work tree it belongs to, as tickets name it.
    pub async fn root(&self) -> PathBuf {
        Git::new(&self.folder).place().await.root
    }

    pub(super) fn kind(&self) -> Kind {
        match kind(&self.texts()) {
            // The user has said so.
            Kind::Build | Kind::Other if self.who == Who::Check => Kind::Check,
            known => known,
        }
    }

    pub(super) fn texts(&self) -> Vec<String> {
        self.words.iter().map(|word| text(word)).collect()
    }
}

/// What is known about a command before it runs.
pub(super) struct Work {
    pub ticket: Ticket,
    /// Of the same command, oldest first.
    pub runs: Vec<Run>,
    /// The same for all work trees of a repository.
    pub repository: PathBuf,
    /// The work tree, as Git names it.
    pub root: PathBuf,
}

impl Line {
    pub(super) async fn work(
        &self,
        request: &Request,
        room: &Room,
        space: Option<u64>,
    ) -> Result<Work> {
        let place = Git::new(&request.folder).place().await;
        let repository = place.repository.as_os_str();
        let mut parts = vec![repository.as_encoded_bytes(), place.inside.as_bytes()];
        parts.extend(request.words.iter().map(|word| word.as_encoded_bytes()));
        let digest = digest(&self.key()?, &parts);
        let runs = self.runs_of(&digest);
        let ticket = Ticket {
            id: 0,
            command: shown(&request.texts(), request.name.as_deref()),
            expected: expected(runs.iter()),
            needs: space.map_or_else(|| needed(runs.iter(), room.size()), Bytes::both),
            digest,
            project: place.project(),
            // A task knows its folder by this name. Git may write the same one
            // in another way, for example with `/` on Windows.
            folder: text(match request.who {
                Who::Check => request.folder.as_os_str(),
                _ => place.root.as_os_str(),
            }),
            branch: place.branch,
            who: request.who,
            importance: request.importance,
            asked_at: now(),
            counted: 0,
            counted_at: None,
            jumped_at: None,
            called_at: None,
            lacks_space: false,
            started_at: None,
            gave_way: false,
            process: None,
            cancelled: false,
        };
        Ok(Work {
            ticket,
            runs,
            repository: place.repository,
            root: place.root,
        })
    }
}

fn text(word: &OsStr) -> String {
    word.to_string_lossy().into_owned()
}
