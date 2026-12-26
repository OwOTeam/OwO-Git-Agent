//! One Git command that a model or an agent wants. It is checked, the user
//! sees what it will do, and then this program carries it out.

use std::path::PathBuf;

use owo_git_domain::git_command::{Operation, written};
use owo_git_domain::hidden::revealed;
use owo_git_domain::prompt::limit;
use owo_git_domain::proposal::{self, IN_GIT_FOLDER};
use owo_git_domain::redact::Masked;
use owo_git_domain::rehearsal::{Rehearsal, Traces};
use serde_json::json;

use super::Workspace;
use super::lookups::MOST_CHARS;
use crate::error::Result;
use crate::git::{Git, Reach, Wish};

#[derive(Clone)]
pub(super) struct Proposal {
    pub operation: Operation,
    wish: Wish,
    git: Git,
}

/// What the user decides about: the command, and what it does at that moment.
#[derive(Clone)]
pub(super) struct Seen {
    /// Stands for everything the command depends on.
    basis: String,
    secrets: Option<Traces>,
    pub branch: Option<String>,
    /// `None` if the user does not want to see it.
    pub rehearsal: Option<Box<Rehearsal>>,
}

pub(super) enum Carried {
    /// It would do something else now than what the user has agreed to.
    Changed,
    Ended {
        fine: bool,
        /// For whoever asked.
        said: String,
    },
}

impl Proposal {
    /// `git` is the project or one of its work trees, and `folder` a folder in
    /// it. If the command is not possible, the reason is for whoever asks.
    pub async fn read(
        git: Git,
        folder: PathBuf,
        args: Vec<String>,
    ) -> Result<std::result::Result<Proposal, String>> {
        let remotes = git.remotes().await?;
        let remotes: Vec<String> = remotes.into_iter().map(|remote| remote.name).collect();
        let operation = match proposal::check(&args, &remotes) {
            Ok(operation) => operation,
            Err(why) => return Ok(Err(why)),
        };
        let why = match git.reach(&folder, &args).await? {
            Reach::Project => None,
            Reach::GitFolder => Some(IN_GIT_FOLDER),
            Reach::Elsewhere => {
                Some("`mv` only works inside of the project, and not through links.")
            }
        };
        if let Some(why) = why {
            return Ok(Err(why.to_owned()));
        }
        Ok(Ok(Proposal {
            operation: git.operation_of(&args, operation).await,
            wish: Wish {
                args,
                folder,
                input: Vec::new(),
                editor: false,
            },
            git,
        }))
    }

    pub fn args(&self) -> &[String] {
        &self.wish.args
    }

    pub fn written(&self) -> String {
        written(&self.wish.args)
    }

    /// The folder it runs in, from the top. Empty for the top itself.
    pub fn place(&self) -> String {
        let inside = self.wish.folder.strip_prefix(self.git.path());
        inside
            .map(|inside| inside.to_string_lossy().replace('\\', "/"))
            .unwrap_or_default()
    }
}

impl Workspace {
    /// What the user sees before deciding.
    pub(super) async fn show_proposal(&self, project: &str, proposal: &Proposal) -> Result<Seen> {
        let Proposal {
            operation,
            wish,
            git,
        } = proposal;
        // First, so that a change in the meantime counts as one.
        let basis = git.basis(*operation, &wish.args).await?;
        let secrets = self.traces(project, git, wish).await;
        // If nobody can say what it does, the user hears that in any case.
        let is_shown = self.settings().rehearse.wants(*operation)
            || secrets.is_some()
            || git.folder_of(wish).await.is_none()
            || !git.passes_unseen(wish).await?;
        let rehearsal = if is_shown {
            let rehearsal = git.rehearse_wish(wish).await?;
            // In a submodule, for example.
            let elsewhere = || Rehearsal {
                unknown: Some("elsewhere".to_owned()),
                ..Rehearsal::default()
            };
            let rehearsal = Rehearsal {
                secrets: secrets.clone(),
                ..rehearsal.unwrap_or_else(elsewhere)
            };
            Some(Box::new(rehearsal.revealed()))
        } else {
            None
        };
        Ok(Seen {
            basis,
            secrets,
            branch: git.status().await?.branch.map(|branch| revealed(&branch)),
            rehearsal,
        })
    }

    /// Only call it after the user has agreed, and in a task of its own:
    /// nothing may stop Git in the middle.
    pub(super) async fn carry_out_proposal(
        &self,
        project: &str,
        proposal: &Proposal,
        seen: &Seen,
    ) -> Result<Carried> {
        let Proposal {
            operation,
            wish,
            git,
        } = proposal;
        let contact = matches!(
            operation,
            Operation::Fetch | Operation::Pull | Operation::Push
        );
        let _remote = if contact {
            Some(self.lock_remote(project).await)
        } else {
            None
        };
        let _own = if matches!(operation, Operation::Fetch | Operation::Push) {
            None
        } else {
            Some(self.lock_changes(project).await)
        };
        // It may have been removed from the list.
        self.repo(project)?;
        // Others go on working while the user decides. Secrets are looked for
        // again, whatever the settings say about the preview.
        let basis = git.basis(*operation, &wish.args).await?;
        if basis != seen.basis || self.traces(project, git, wish).await != seen.secrets {
            return Ok(Carried::Changed);
        }
        git.spares_apart(wish).await?;
        git.keep_before(*operation, &wish.words()).await?;
        let (fine, said) = git.carry_out(&wish.folder, &wish.args).await?;
        let after = git.status().await?;
        let answer = json!({
            "git_said": said, "branch": after.branch, "head": after.head,
            "ahead": after.ahead, "behind": after.behind,
            "running_operation": git.operation().await?,
            "files_in_conflict": after.conflicts.len(),
        });
        let text = serde_json::to_string_pretty(&answer).unwrap_or_default();
        let said = limit(&Masked::default().mask(&text), MOST_CHARS).0;
        Ok(Carried::Ended { fine, said })
    }
}
