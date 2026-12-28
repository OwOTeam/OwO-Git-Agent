//! What the user can want, and how it is done in the copy.

use owo_git_domain::git_command::Operation;
use owo_git_domain::tidy::TidyStep;
use serde::Deserialize;

use crate::error::{EngineError, Result};
use crate::git::{Decision, Git, NewTag, OperationKind, OperationStep, PushMode, ResetMode};
use crate::workspace::WikiPlace;

/// What the user wants to do.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(tag = "does", rename_all = "snake_case", deny_unknown_fields)]
pub enum Plan {
    Pull,
    Push {
        mode: PushMode,
    },
    Switch {
        name: String,
        #[serde(default)]
        remote: bool,
    },
    Branch {
        name: String,
        start: Option<String>,
    },
    DeleteBranch {
        name: String,
    },
    DeleteRemoteBranch {
        name: String,
    },
    Prune {
        name: String,
    },
    Stash {
        #[serde(default)]
        message: String,
    },
    Unstash {
        index: u32,
    },
    Restore {
        backup: String,
    },
    /// Of a merge or rebase that waits for the user.
    Step {
        step: OperationStep,
        message: Option<String>,
        decision: Option<Decision>,
    },
    Pick {
        commit: String,
    },
    Revert {
        commit: String,
    },
    Reset {
        commit: String,
        mode: ResetMode,
    },
    Tidy {
        head: String,
        steps: Vec<TidyStep>,
    },
    Tag {
        name: String,
        target: Option<String>,
        #[serde(default)]
        message: String,
    },
    SignTag {
        name: String,
    },
    /// To and from the main remote if none is named.
    PushTags {
        names: Vec<String>,
        #[serde(default)]
        remote: Option<String>,
    },
    FetchTags {
        names: Vec<String>,
        #[serde(default)]
        remote: Option<String>,
    },
    /// On GitHub, it is sent there right away.
    CommitWiki {
        place: WikiPlace,
        message: String,
    },
    SyncWiki,
    /// Only this file.
    CommitFile {
        path: String,
        message: String,
    },
}

impl Plan {
    pub(super) fn meets_remote(&self) -> bool {
        self.sends_only()
            || matches!(
                self,
                Plan::Pull
                    | Plan::Prune { .. }
                    | Plan::FetchTags { .. }
                    | Plan::SyncWiki
                    | Plan::CommitWiki { .. }
            )
    }

    pub(super) fn sends_only(&self) -> bool {
        matches!(
            self,
            Plan::Push { .. } | Plan::PushTags { .. } | Plan::DeleteRemoteBranch { .. }
        )
    }

    /// Its trial only asks the remote. That takes time and changes nothing
    /// here, so committing can go on meanwhile.
    pub(super) fn only_asks(&self) -> bool {
        self.sends_only() || matches!(self, Plan::Prune { .. } | Plan::FetchTags { .. })
    }

    /// The kind for which the user can switch previews off.
    pub(super) async fn operation(&self, git: &Git) -> Result<Operation> {
        Ok(match self {
            Plan::Pull => Operation::Pull,
            Plan::Push { .. } | Plan::PushTags { .. } | Plan::DeleteRemoteBranch { .. } => {
                Operation::Push
            }
            Plan::SyncWiki => Operation::Push,
            Plan::CommitWiki { .. } | Plan::CommitFile { .. } => Operation::Commit,
            Plan::Switch { .. } => Operation::Switch,
            Plan::Branch { .. } | Plan::DeleteBranch { .. } => Operation::Branch,
            Plan::Prune { .. } | Plan::FetchTags { .. } => Operation::Fetch,
            Plan::Stash { .. } | Plan::Unstash { .. } => Operation::Stash,
            Plan::Restore { .. } => Operation::Restore,
            Plan::Pick { .. } => Operation::Pick,
            Plan::Revert { .. } => Operation::Revert,
            Plan::Reset { .. } => Operation::Reset,
            Plan::Tidy { .. } => Operation::Rebase,
            Plan::Tag { .. } | Plan::SignTag { .. } => Operation::Tag,
            Plan::Step { .. } => match git.operation().await?.map(|running| running.kind) {
                Some(OperationKind::Merge) => Operation::Merge,
                Some(OperationKind::Rebase) => Operation::Rebase,
                Some(OperationKind::CherryPick) => Operation::Pick,
                Some(OperationKind::Revert) => Operation::Revert,
                None => return Err(EngineError::code("no_operation")),
            },
        })
    }

    /// Does it in the copy. Signing would ask for a password, so tags are not
    /// signed there.
    pub(super) async fn carry_out(&self, git: &Git, folder: &str) -> Result<()> {
        match self {
            Plan::Pull => git.forward().await?,
            Plan::Switch { name, remote } => git.switch(name, *remote).await?,
            Plan::Branch { name, start } => git.create_branch(name, start.as_deref()).await?,
            Plan::DeleteBranch { name } => git.delete_branch(name, true).await?,
            Plan::Stash { message } => git.stash(message).await?,
            Plan::Unstash { index } => drop(git.unstash(*index).await?),
            Plan::Restore { backup } => git.restore_backup(backup).await?,
            Plan::Step {
                step,
                message,
                decision,
            } => {
                git.prepare_step(*step, message.as_deref(), decision.as_ref())
                    .await?;
                git.advance_step(*step, message.as_deref(), decision.as_ref())
                    .await?;
            }
            Plan::Pick { commit } => drop(git.pick(commit).await?),
            Plan::Revert { commit } => drop(git.revert(commit).await?),
            Plan::Reset { commit, mode } => git.reset(commit, *mode).await?,
            Plan::Tidy { head, steps } => drop(git.tidy(head, steps, true).await?),
            Plan::Tag {
                name,
                target,
                message,
            } => {
                let tag = NewTag {
                    name: name.clone(),
                    target: target.clone(),
                    message: message.clone(),
                    sign: false,
                };
                git.create_tag(&tag).await?;
            }
            Plan::SignTag { name } => git.renew_tag(name, false).await?,
            Plan::CommitWiki { message, .. } => drop(git.commit_folder(folder, message).await?),
            Plan::CommitFile { path, message } => drop(git.commit_folder(path, message).await?),
            Plan::SyncWiki => {}
            // Tried with the remote itself.
            Plan::Push { .. }
            | Plan::PushTags { .. }
            | Plan::FetchTags { .. }
            | Plan::DeleteRemoteBranch { .. }
            | Plan::Prune { .. } => return Err(EngineError::code("bad_request")),
        }
        Ok(())
    }
}

impl super::Workspace {
    /// A continuation may commit, including resolutions chosen in the question.
    pub async fn step(
        &self,
        id: &str,
        plan: &Plan,
        seen: Option<&str>,
        accepted: &[String],
    ) -> Result<crate::git::Integration> {
        let Plan::Step {
            step,
            message,
            decision,
        } = plan
        else {
            return Err(EngineError::code("bad_request"));
        };
        let (git, _guard) = self.git_exclusive(id).await?;
        git.is_still(seen).await?;
        git.prepare_step(*step, message.as_deref(), decision.as_ref())
            .await?;
        if message.is_some() || decision.as_ref().is_some_and(|choice| choice.stage) {
            self.stop_turns(id, accepted).await?;
            self.stop_secrets(id, &crate::workspace::Before::Commit, accepted)
                .await?;
        }
        let done = git
            .advance_step(*step, message.as_deref(), decision.as_ref())
            .await?;
        self.look_back(id, false);
        Ok(done)
    }
}
