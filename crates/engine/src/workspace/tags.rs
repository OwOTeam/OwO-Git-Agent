//! Which tags are on the server, and bringing both sides together. A tag that
//! was published never moves.

use std::path::PathBuf;

use owo_git_domain::remote_tag::RemoteTag;
use owo_git_domain::time::rfc3339;
use owo_git_domain::transfer::{Kind, Step};
use serde::{Deserialize, Serialize};

use super::fetching::now;
use super::{Before, Workspace};
use crate::error::{EngineError, Result};
use crate::git::Git;
use crate::store::{read_json, write_json};

/// What is known about the tags on the server.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize)]
pub struct ServerTags {
    /// `None` if the project has no remote, or several and none is the main
    /// one. Then nobody was asked.
    pub remote: Option<String>,
    pub tags: Vec<ServerTag>,
    /// When the server gave this answer. `None` if it never did.
    pub checked_at: Option<String>,
    /// Why it did not answer now. Then the tags are those of the last time.
    pub problem: Option<Unanswered>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct ServerTag {
    #[serde(flatten)]
    pub tag: RemoteTag,
    /// First line of its commit. `None` if the commit is not here.
    pub subject: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Unanswered {
    pub code: &'static str,
    pub detail: String,
}

/// The last answer, as it is kept in a file.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Answer {
    /// Never with a password. Another address is another server.
    url: String,
    /// In seconds.
    at: u64,
    tags: Vec<RemoteTag>,
}

/// Why there is no main remote.
const NOBODY: [&str; 2] = ["git_no_remote", "git_no_upstream"];

impl Workspace {
    /// Asks the remote that is wanted, or the main one. Without an answer, the
    /// last one is returned with the reason, so that nobody takes it for a new
    /// one.
    pub async fn server_tags(&self, id: &str, wanted: Option<&str>) -> Result<ServerTags> {
        let git = self.git(id)?;
        let remote = match git.chosen_remote(wanted).await {
            Ok(remote) => remote,
            Err(error) if wanted.is_none() && NOBODY.contains(&error.code) => {
                return Ok(ServerTags::default());
            }
            Err(error) => return Err(error),
        };
        let remotes = git.remotes().await?;
        let url = remotes.into_iter().find(|known| known.name == remote);
        let url = url.map(|known| known.url).unwrap_or_default();
        let (answer, problem) = match git.remote_tags(&remote, false).await {
            Ok(tags) => {
                let at = now() / 1000;
                let answer = Answer { url, at, tags };
                self.keep_answer(id, &answer);
                (Some(answer), None)
            }
            Err(error) => {
                let last = self.last_answer(id).filter(|last| last.url == url);
                let EngineError { code, detail, .. } = error;
                (last, Some(Unanswered { code, detail }))
            }
        };
        let checked_at = answer.as_ref().map(|answer| rfc3339(answer.at as i64));
        let tags = answer.map(|answer| answer.tags).unwrap_or_default();
        Ok(ServerTags {
            remote: Some(remote),
            tags: with_subjects(&git, tags).await?,
            checked_at,
            problem,
        })
    }

    pub async fn push_tags(
        &self,
        id: &str,
        names: &[String],
        remote: Option<&str>,
        allow_unsigned: bool,
        accepted: &[String],
        seen: Option<&str>,
    ) -> Result<()> {
        let underway = self.transfers.begin(id, Kind::Tag, false);
        let transfer = underway.handle();
        let result = async {
            let (git, _remote) = transfer.unless_stopped(self.git_with_remote(id)).await?;
            let git = git.reporting_to(transfer);
            git.tell(Step::Checking);
            git.is_still(seen).await?;
            let before = Before::PushTags {
                names: names.to_vec(),
                remote: remote.map(str::to_owned),
            };
            transfer
                .unless_stopped(self.stop_secrets(id, &before, accepted))
                .await?;
            git.push_tags(names, remote, allow_unsigned).await
        }
        .await;
        if result
            .as_ref()
            .is_err_and(|error| matches!(error.code, "tag_unsigned" | "git_state_changed"))
        {
            return result;
        }
        underway.finish(result)
    }

    /// Brings tags that are only on the server. Like every fetch, it does not
    /// keep anybody from committing meanwhile.
    pub async fn fetch_tags(
        &self,
        id: &str,
        names: &[String],
        remote: Option<&str>,
        seen: Option<&str>,
    ) -> Result<()> {
        let (git, _remote) = self.git_with_remote(id).await?;
        git.is_still(seen).await?;
        git.fetch_tags(names, remote).await
    }

    pub(super) fn server_tags_folder(&self) -> PathBuf {
        self.home.data.join("tags")
    }

    /// All folders of a repository have the same tags.
    fn answer_file(&self, id: &str) -> PathBuf {
        let project = self.project_id(id);
        self.server_tags_folder().join(format!("{project}.json"))
    }

    /// Only for the time without a connection, so it may be missing.
    fn keep_answer(&self, id: &str, answer: &Answer) {
        if let Err(error) = write_json(&self.answer_file(id), answer) {
            tracing::warn!(code = error.code, "tags of the server were not kept");
        }
    }

    fn last_answer(&self, id: &str) -> Option<Answer> {
        read_json(&self.answer_file(id)).unwrap_or_else(|error| {
            tracing::warn!(code = error.code, "kept tags cannot be read");
            None
        })
    }
}

async fn with_subjects(git: &Git, tags: Vec<RemoteTag>) -> Result<Vec<ServerTag>> {
    let commits: Vec<&str> = tags.iter().map(|tag| tag.commit.as_str()).collect();
    let subjects = git.subjects(&commits).await?;
    let named = tags.into_iter().map(|tag| ServerTag {
        subject: subjects.get(&tag.commit).cloned(),
        tag,
    });
    Ok(named.collect())
}
