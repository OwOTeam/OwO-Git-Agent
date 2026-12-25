//! Commands that move or rebuild commits. Each one keeps a backup first.

use owo_git_domain::history::{Commit, LOG_FORMAT, parse_log};
use owo_git_domain::tidy::{TidyError, TidyStep, Todo, plan};
use serde::{Deserialize, Serialize};

use super::spare::Writes;
use super::{Git, Integration};
use crate::error::{EngineError, Result};

/// More commits than this are not something to tidy up by hand.
const MAX_TIDY: u32 = 50;

/// What happens to the changes when a branch goes back to an older commit.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ResetMode {
    /// They stay and are staged.
    Soft,
    /// They stay and are not staged.
    Mixed,
    /// They go away. A backup keeps them.
    Hard,
}

/// Commits that exist only on this computer, so nobody misses the old ones.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Unpublished {
    pub head: String,
    /// Oldest first, as they were made.
    pub commits: Vec<Commit>,
    /// Older commits were left out because of a merge or because of their number.
    pub more: bool,
}

impl Git {
    /// Repeats the change of a commit on the current branch.
    pub async fn pick(&self, revision: &str) -> Result<Integration> {
        self.repeat("cherry-pick", revision).await
    }

    /// Makes a commit that takes back another one.
    pub async fn revert(&self, revision: &str) -> Result<Integration> {
        self.repeat("revert", revision).await
    }

    async fn repeat(&self, command: &str, revision: &str) -> Result<Integration> {
        let detail = self.commit_detail(revision).await?;
        self.refuse_during_operation().await?;
        let commits = [detail.commit.id.clone()];
        self.spare(&[match command {
            "revert" => Writes::Backwards(&commits),
            _ => Writes::Commits(&commits),
        }])
        .await?;
        self.backup(command).await?;
        let mut args = vec![command];
        if command == "revert" {
            args.push("--no-edit");
        }
        if detail.commit.parents.len() > 1 {
            // What the merge changed on the branch it was made on.
            args.extend(["--mainline", "1"]);
        }
        args.push(&detail.commit.id);
        self.advance(&args, &[]).await
    }

    async fn refuse_during_operation(&self) -> Result<()> {
        if self.operation().await?.is_some() {
            return Err(EngineError::code("operation_running"));
        }
        Ok(())
    }

    /// Moves the current branch to another commit.
    pub async fn reset(&self, revision: &str, mode: ResetMode) -> Result<()> {
        let target = self.resolve(revision).await?;
        self.refuse_during_operation().await?;
        if mode == ResetMode::Hard {
            self.spare(&[Writes::All(&target)]).await?;
        }
        self.backup("reset").await?;
        let flag = match mode {
            ResetMode::Soft => "--soft",
            ResetMode::Mixed => "--mixed",
            ResetMode::Hard => {
                self.backup_changes().await?;
                "--hard"
            }
        };
        self.run(&["reset", "--quiet", flag, &target]).await?;
        Ok(())
    }

    /// Commits that may still be rewritten: not on any remote, and in one line.
    pub async fn unpublished(&self) -> Result<Unpublished> {
        let head = self
            .head()
            .await
            .ok_or_else(|| EngineError::code("git_nothing_to_tidy"))?;
        // One more tells whether something was left out.
        let limit = format!("--max-count={}", MAX_TIDY + 1);
        let args = [
            "log",
            "-z",
            LOG_FORMAT,
            &limit,
            "HEAD",
            "--not",
            "--remotes",
        ];
        let mut commits = parse_log(&self.run(&args).await?);
        let merge = commits.iter().position(|commit| commit.parents.len() > 1);
        let end = merge.unwrap_or(commits.len()).min(MAX_TIDY as usize);
        let more = end < commits.len();
        commits.truncate(end);
        commits.reverse();
        Ok(Unpublished {
            head,
            commits,
            more,
        })
    }

    /// Rebuilds the unpublished commits as `steps` say, oldest first.
    pub async fn tidy(
        &self,
        head: &str,
        steps: &[TidyStep],
        autostash: bool,
    ) -> Result<Integration> {
        self.refuse_during_operation().await?;
        let known = self.unpublished().await?;
        if known.commits.is_empty() {
            return Err(EngineError::code("git_nothing_to_tidy"));
        }
        if known.head != head {
            return Err(EngineError::code("git_history_changed"));
        }
        let ids: Vec<String> = known
            .commits
            .iter()
            .map(|commit| commit.id.clone())
            .collect();
        let todos = plan(steps, &ids).map_err(|error| match error {
            TidyError::OtherCommits => EngineError::code("git_history_changed"),
            TidyError::NothingToJoin => {
                EngineError::new("bad_request", "the first commit has nothing to join")
            }
            TidyError::EmptyMessage => EngineError::code("empty_message"),
        })?;
        if self.status().await?.has_tracked_changes() && !autostash {
            return Err(EngineError::code("git_dirty"));
        }
        let mut list = String::new();
        for todo in &todos {
            list.push_str(&match todo {
                Todo::Pick(id) => format!("pick {id}\n"),
                Todo::Fixup(id) => format!("fixup {id}\n"),
                Todo::Nothing => "noop\n".to_owned(),
                // The text is kept as an object of the repository. Unlike a
                // temporary file it is still there if a conflict interrupts.
                Todo::Message(text) => format!(
                    "exec git cat-file blob {} | git commit --amend --quiet --no-verify --allow-empty --file=-\n",
                    self.store_text(text).await?
                ),
            });
        }
        // Git asks an "editor" for the list. This one writes ours into the file.
        let editor = format!(
            "write() {{ git cat-file blob {} > \"$1\"; }}; write",
            self.store_text(&list).await?
        );
        let env = [("GIT_SEQUENCE_EDITOR", editor.as_str())];
        // Git passes over the first commits that stay as they are.
        let same = todos.iter().zip(&ids);
        let same = same.take_while(|(todo, id)| matches!(todo, Todo::Pick(it) if it == *id));
        let same = same.count();
        let first = known.commits[0].parents.first();
        let start = same.checked_sub(1).map(|at| &ids[at]).or(first);
        let mut writes = vec![Writes::Commits(&ids[same..])];
        if same < ids.len() {
            writes.extend(start.map(|start| Writes::Between(head, start)));
        }
        if autostash {
            writes.push(Writes::All(head));
        }
        self.spare(&writes).await?;
        self.backup("tidy").await?;
        let mut args = vec!["rebase", "--interactive", "--quiet", "--no-autosquash"];
        if autostash {
            args.push("--autostash");
        }
        let base = known
            .commits
            .first()
            .and_then(|first| first.parents.first());
        args.push(base.map_or("--root", String::as_str));
        self.advance(&args, &env).await
    }

    async fn store_text(&self, text: &str) -> Result<String> {
        let args = ["hash-object", "-w", "--stdin"];
        let id = self.run_with_input(&args, text.as_bytes()).await?;
        Ok(String::from_utf8_lossy(&id).trim().to_owned())
    }
}
