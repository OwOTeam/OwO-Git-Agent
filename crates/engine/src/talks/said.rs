//! What was said in conversations that were found before: to read one, and to
//! look for words in all of them.

use std::path::PathBuf;
use std::sync::Arc;

use owo_git_domain::board::Talk;
use owo_git_domain::board::mention::mention;
use owo_git_domain::board::transcript::Said;

use super::{Library, PARALLEL_FILES, blocking, transcript};
use crate::error::Result;

impl Library {
    /// Everything said in a conversation that was found before, in all its
    /// files.
    pub async fn transcript(&self, talk: &Talk) -> Result<Vec<Said>> {
        let (files, agent) = (self.paths(talk)?, talk.agent);
        Ok(blocking(move || transcript::whole(&files, agent)).await??)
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

    /// The oldest first.
    fn paths(&self, talk: &Talk) -> Result<Vec<PathBuf>> {
        let path = |id: &String| Ok(self.latest(talk.agent, id)?.entry.path);
        talk.files().map(path).collect()
    }
}
