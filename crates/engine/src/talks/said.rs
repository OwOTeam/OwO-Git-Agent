//! What was said in conversations that were found before: to read one, and to
//! look for words in all of them.

use std::path::{Path, PathBuf};
use std::sync::Arc;

use owo_git_domain::board::mention::mention;
use owo_git_domain::board::transcript::Said;
use owo_git_domain::board::{Agent, Talk};

use super::{Known, Library, PARALLEL_FILES, blocking, transcript};
use crate::error::{EngineError, Result};

impl Library {
    /// Everything said in a conversation that was found before, in all its
    /// files.
    pub async fn transcript(&self, talk: &Talk) -> Result<Vec<Said>> {
        let (files, agent) = (self.paths(talk)?, talk.agent);
        Ok(blocking(move || transcript::whole(&files, agent)).await??)
    }

    /// Two projects can have copies under the same id. Check the folder of
    /// each actual file, including the older parts, before giving any words out.
    pub(crate) async fn shared_transcript(
        &self,
        talk: &Talk,
        allowed: impl Fn(&Path) -> bool,
    ) -> Result<Vec<Said>> {
        let agent = talk.agent;
        let mut files = Vec::new();
        for id in talk.files() {
            let known = self.latest_where(agent, id, &allowed)?;
            files.push(known.entry.path);
        }
        Ok(blocking(move || transcript::shared(&files, agent)).await??)
    }

    /// The conversations in which all of `wanted` was said, with the words around
    /// one place. `wanted` is in small letters.
    pub async fn search<'a>(
        &self,
        talks: &'a [Talk],
        wanted: Vec<String>,
    ) -> Result<Vec<(&'a Talk, String)>> {
        let wanted = Arc::new(wanted);
        let mut found = Vec::new();
        for group in talks.chunks(PARALLEL_FILES) {
            let mut tasks = Vec::new();
            for talk in group {
                let files = self.paths(talk)?;
                let (agent, wanted) = (talk.agent, wanted.clone());
                let search = move || mention(&transcript::whole(&files, agent).ok()?, &wanted);
                tasks.push((talk, tokio::task::spawn_blocking(search)));
            }
            for (talk, task) in tasks {
                // One damaged or vanished file does not stop the others.
                if let Ok(Some(quote)) = task.await {
                    found.push((talk, quote));
                }
            }
        }
        Ok(found)
    }

    pub(super) fn latest_where(
        &self,
        agent: Agent,
        id: &str,
        allowed: impl Fn(&Path) -> bool,
    ) -> Result<Known> {
        let fits = |known: &&Known| {
            let talk = known.talk.as_ref();
            known.entry.agent == agent
                && talk.is_some_and(|talk| talk.id == id)
                && allowed(&known.folder)
        };
        // A conversation that was moved has two files. The newer one counts.
        self.lock()
            .values()
            .filter(fits)
            .max_by_key(|known| known.entry.changed)
            .cloned()
            .ok_or_else(|| EngineError::new("unknown_talk", id))
    }

    /// The oldest first.
    fn paths(&self, talk: &Talk) -> Result<Vec<PathBuf>> {
        let path = |id: &String| Ok(self.latest(talk.agent, id)?.entry.path);
        talk.files().map(path).collect()
    }
}
