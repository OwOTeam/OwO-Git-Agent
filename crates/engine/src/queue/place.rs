//! What the line says about a command: whose it is, and what it is called.

use std::ffi::{OsStr, OsString};
use std::path::PathBuf;

use owo_git_domain::queue::{Bytes, Importance, Kind, Run, Ticket, Who};
use owo_git_domain::queue::{expected, kind, needed, shown};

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

    fn texts(&self) -> Vec<String> {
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
}

impl Line {
    pub(super) async fn work(&self, request: &Request, space: Option<u64>) -> Result<Work> {
        let place = Git::new(&request.folder).place().await;
        let repository = place.repository.as_os_str();
        let mut parts = vec![repository.as_encoded_bytes(), place.inside.as_bytes()];
        parts.extend(request.words.iter().map(|word| word.as_encoded_bytes()));
        let digest = digest(&self.key()?, &parts);
        let runs = self.runs_of(&digest);
        let ticket = Ticket {
            id: 0,
            command: shown(&request.texts()),
            expected: expected(runs.iter()),
            needs: space.map_or_else(|| needed(runs.iter()), Bytes::both),
            digest,
            project: place.project(),
            folder: text(place.root.as_os_str()),
            branch: place.branch,
            who: request.who,
            importance: request.importance,
            asked_at: now(),
            jumped_at: None,
            called_at: None,
            lacks_space: false,
            started_at: None,
            process: None,
            cancelled: false,
        };
        Ok(Work {
            ticket,
            runs,
            repository: place.repository,
        })
    }
}

fn text(word: &OsStr) -> String {
    word.to_string_lossy().into_owned()
}
