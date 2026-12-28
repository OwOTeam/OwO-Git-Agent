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

    /// Bind the fork to the file the project actually owns. A thread id
    /// alone is ambiguous when the user has copied a conversation.
    pub(crate) fn source_of(
        &self,
        talk: &Talk,
        allowed: impl Fn(&Path) -> bool,
    ) -> Result<(PathBuf, PathBuf)> {
        let known = self.latest_where(talk.agent, &talk.id, allowed)?;
        let path = known.entry.path;
        if !known.folder.is_absolute()
            || !path.symlink_metadata()?.is_file()
            || talk.agent == Agent::Claude && !super::claude::can_resume(&path, &known.folder)
        {
            return Err(EngineError::code("unknown_talk"));
        }
        Ok((known.folder, path))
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

impl Library {
    /// Older app-servers do not emit a usage notification for an idle fork.
    /// The last cumulative total in the copied rollout is its starting point.
    pub(crate) async fn codex_baseline(file: PathBuf) -> Option<owo_git_domain::usage::Tokens> {
        use owo_git_domain::usage::Tokens;
        blocking(move || {
            let mut baseline = None;
            super::each_line_of(&file, |line| {
                if line.contains("total_token_usage")
                    && let Ok(row) = serde_json::from_str::<serde_json::Value>(line)
                    && row["type"] == "event_msg"
                    && row["payload"]["type"] == "token_count"
                {
                    let total = &row["payload"]["info"]["total_token_usage"];
                    let cached = total["cached_input_tokens"].as_u64().unwrap_or(0);
                    let cache_write = total["cache_write_input_tokens"].as_u64().unwrap_or(0);
                    if let (Some(input), Some(output)) = (
                        total["input_tokens"].as_u64(),
                        total["output_tokens"].as_u64(),
                    ) {
                        baseline = Some(Tokens {
                            input: input.saturating_sub(cached).saturating_sub(cache_write),
                            cached,
                            cache_write,
                            output,
                        });
                    }
                }
                true
            })
            .ok()?;
            baseline
        })
        .await
        .ok()
        .flatten()
    }
}
