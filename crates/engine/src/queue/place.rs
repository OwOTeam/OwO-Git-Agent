//! What the line says about a command: whose it is, and what it is called.

use std::ffi::{OsStr, OsString};
use std::path::PathBuf;

use owo_git_domain::queue::{Importance, Ticket, Who, shown};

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
}

impl Line {
    pub(super) async fn ticket(&self, request: &Request) -> Result<Ticket> {
        let place = Git::new(&request.folder).place().await;
        let words: Vec<String> = request.words.iter().map(|word| text(word)).collect();
        let repository = place.repository.as_os_str();
        let mut parts = vec![repository.as_encoded_bytes(), place.inside.as_bytes()];
        parts.extend(request.words.iter().map(|word| word.as_encoded_bytes()));
        let digest = digest(&self.key()?, &parts);
        Ok(Ticket {
            id: 0,
            command: shown(&words),
            expected: self.expected(&digest),
            digest,
            project: place.project(),
            folder: text(place.root.as_os_str()),
            branch: place.branch,
            commit: place.commit,
            who: request.who,
            importance: request.importance,
            asked_at: now(),
            jumped_at: None,
            called_at: None,
            started_at: None,
            process: None,
            stop: None,
        })
    }
}

fn text(word: &OsStr) -> String {
    word.to_string_lossy().into_owned()
}
