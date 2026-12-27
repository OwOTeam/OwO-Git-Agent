//! A Git command that a model or an agent wants. It is checked, the user sees
//! what it will do, and then this program carries it out. Or the agent does, in
//! its own terminal: then it can be a line with several commands.

use std::path::{Path, PathBuf};

use owo_git_domain::git_command::{Operation, parts, written};
use owo_git_domain::hidden::revealed;
use owo_git_domain::hold::weightiest;
use owo_git_domain::prompt::limit;
use owo_git_domain::proposal::{self, IN_GIT_FOLDER};
use owo_git_domain::redact::Masked;
use owo_git_domain::rehearsal::{Rehearsal, Traces};
use serde_json::json;

use super::Workspace;
use super::lookups::MOST_CHARS;
use super::requests::Trouble;
use crate::error::{EngineError, Result};
use crate::git::{Git, Reach, Wish};

/// One command of it.
#[derive(Clone)]
pub(super) struct Step {
    pub operation: Operation,
    pub wish: Wish,
    /// Nobody knows what the shell makes of it otherwise.
    pub certain: bool,
}

#[derive(Clone)]
pub(super) struct Proposal {
    /// The one that matters most.
    pub operation: Operation,
    /// One after the other. There is at least one.
    steps: Vec<Step>,
    git: Git,
}

/// What the user decides about: the command, and what it does at that moment.
#[derive(Clone)]
pub(super) struct Seen {
    /// Stands for everything the command depends on. `None` if nobody could look.
    basis: Option<String>,
    secrets: Option<Traces>,
    pub branch: Option<String>,
    /// `None` if the user does not want to see it.
    pub rehearsal: Option<Box<Rehearsal>>,
    /// Commands that come after what the rehearsal shows.
    pub unseen: Vec<String>,
    /// Why nothing could be shown, although something should be.
    pub trouble: Option<Trouble>,
}

/// Who runs the command after the user has agreed.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Hand {
    This,
    /// The agent, as soon as it hears of the yes.
    Agent,
}

pub(super) enum Carried {
    /// It would do something else now than what the user has agreed to.
    Changed,
    /// Everything is saved, and the agent can go on.
    Ready,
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
        let step = Step {
            operation: git.operation_of(&args, operation).await,
            wish: Wish {
                args,
                folder,
                input: Vec::new(),
                editor: false,
            },
            certain: true,
        };
        Ok(Ok(Proposal::of(git, vec![step])))
    }

    /// Commands that an agent is about to run itself. `git` is the folder of the
    /// project that all of them are about.
    pub fn of(git: Git, steps: Vec<Step>) -> Proposal {
        let operations: Vec<Operation> = steps.iter().map(|step| step.operation).collect();
        Proposal {
            operation: weightiest(&operations),
            steps,
            git,
        }
    }

    pub fn git(&self) -> &Git {
        &self.git
    }

    pub fn steps(&self) -> &[Step] {
        &self.steps
    }

    pub fn written(&self) -> String {
        let written = self.steps.iter().map(|step| written(&step.wish.args));
        written.collect::<Vec<_>>().join("\n")
    }

    /// Only the name, such as `git push`. It can be read on a locked screen.
    pub fn brief(&self) -> String {
        let is_it = |step: &&Step| step.operation == self.operation;
        let step = self.steps.iter().rfind(is_it);
        let name = step.and_then(|step| parts(&step.wish.args));
        // What a short name stands for can be a whole line.
        let name = name.map(|parts| parts.name);
        let name = name.filter(|name| name.bytes().all(|b| b.is_ascii_lowercase() || b == b'-'));
        name.map_or_else(|| "git".to_owned(), |name| format!("git {name}"))
    }

    /// The folder it begins in, from the top. Empty for the top itself.
    pub fn place(&self) -> String {
        let folder = self.steps.first().map(|step| &step.wish.folder);
        let inside = folder.map_or(Path::new(""), PathBuf::as_path);
        let inside = inside.strip_prefix(self.git.path());
        inside
            .map(|inside| inside.to_string_lossy().replace('\\', "/"))
            .unwrap_or_default()
    }
}

impl Proposal {
    fn wishes(&self) -> Vec<Wish> {
        self.steps.iter().map(|step| step.wish.clone()).collect()
    }

    /// Everything the commands depend on. What a later one finds, an earlier one
    /// has made, so together they depend on all there is.
    async fn basis(&self) -> Result<String> {
        if let [step] = &self.steps[..]
            && step.certain
        {
            return self.git.basis(step.operation, &step.wish.args).await;
        }
        let mut all = String::new();
        for step in &self.steps {
            all += &self.git.basis(Operation::Other, &step.wish.args).await?;
        }
        Ok(all)
    }

    /// Says how many of the commands it shows.
    async fn rehearse(&self) -> Result<(Rehearsal, usize)> {
        let certain = self.steps.iter().take_while(|step| step.certain);
        let wishes: Vec<Wish> = certain.map(|step| step.wish.clone()).collect();
        if wishes.is_empty() {
            let still = Git::still(&self.git.moment().await?, Some("line"));
            return Ok((still, 0));
        }
        let found = self.git.rehearse_row(&wishes).await?;
        // In a submodule, for example.
        let elsewhere = || Rehearsal {
            unknown: Some("elsewhere".to_owned()),
            ..Rehearsal::default()
        };
        Ok(found.unwrap_or_else(|| (elsewhere(), 0)))
    }
}

impl Workspace {
    /// What the user sees before deciding. For the hand of this program, nothing
    /// happens if that does not work. An agent could go on all the same, so there
    /// the user is asked in any case, and hears why there is nothing to see.
    pub(super) async fn show_proposal(
        &self,
        project: &str,
        proposal: &Proposal,
        hand: Hand,
    ) -> Result<Seen> {
        let git = &proposal.git;
        // First, so that a change in the meantime counts as one.
        let basis = proposal.basis().await;
        let secrets = self.traces(project, git, &proposal.wishes()).await;
        let shown = self.look_at(proposal, secrets.is_some()).await;
        let branch = git.status().await.map(|status| status.branch);
        // A refusal says what would be lost, and comes before everything else.
        let (kept, others): (Vec<_>, Vec<_>) = [
            shown.as_ref().err(),
            basis.as_ref().err(),
            branch.as_ref().err(),
        ]
        .into_iter()
        .flatten()
        .partition(|error| error.what_is_kept().is_some());
        let first = kept.first().or(others.first()).copied().cloned();
        let trouble = match first {
            Some(error) if hand == Hand::This || !kept.is_empty() => return Err(error),
            error => error.map(Trouble::from),
        };
        let (rehearsal, unseen) = shown.unwrap_or_else(|_| {
            let nothing = Rehearsal {
                unknown: Some("failed".to_owned()),
                ..Rehearsal::default()
            };
            (Some(nothing), Vec::new())
        });
        let rehearsal = rehearsal.map(|rehearsal| Rehearsal {
            secrets: secrets.clone(),
            ..rehearsal
        });
        Ok(Seen {
            basis: basis.ok(),
            secrets,
            branch: branch.ok().flatten().map(|branch| revealed(&branch)),
            rehearsal: rehearsal.map(|rehearsal| Box::new(rehearsal.revealed())),
            unseen,
            trouble,
        })
    }

    /// The preview, and the commands that come after what it shows. `None` if the
    /// user does not want to see it.
    async fn look_at(
        &self,
        proposal: &Proposal,
        has_secrets: bool,
    ) -> Result<(Option<Rehearsal>, Vec<String>)> {
        let git = &proposal.git;
        // If nobody can say what it does, the user hears that in any case.
        let mut is_shown = has_secrets;
        for step in &proposal.steps {
            is_shown = is_shown
                || !step.certain
                || self.settings().rehearse.wants(step.operation)
                || git.folder_of(&step.wish).await.is_none()
                || !git.passes_unseen(&step.wish).await?;
        }
        if !is_shown {
            return Ok((None, Vec::new()));
        }
        let (rehearsal, shown) = proposal.rehearse().await?;
        // If nothing can be shown, that goes for all of them.
        let unseen = proposal.steps.iter().skip(shown).filter(|_| shown > 0);
        let unseen = unseen.map(|step| written(&step.wish.args)).collect();
        Ok((Some(rehearsal), unseen))
    }

    /// Only call it after the user has agreed, and in a task of its own:
    /// nothing may stop Git in the middle. For the hand of the agent, it only
    /// looks again and saves what the commands take away.
    pub(super) async fn carry_out_proposal(
        &self,
        project: &str,
        proposal: &Proposal,
        seen: &Seen,
        hand: Hand,
    ) -> Result<Carried> {
        let Proposal { steps, git, .. } = proposal;
        let is = |step: &Step, operations: &[Operation]| operations.contains(&step.operation);
        let contacts = [Operation::Fetch, Operation::Pull, Operation::Push];
        let _remote = if steps.iter().any(|step| is(step, &contacts)) {
            Some(self.lock_remote(project).await)
        } else {
            None
        };
        let only_there = [Operation::Fetch, Operation::Push];
        let _own = if steps.iter().all(|step| is(step, &only_there)) {
            None
        } else {
            Some(self.lock_changes(project).await)
        };
        // It may have been removed from the list.
        self.repo(project)?;
        // Others go on working while the user decides. Secrets are looked for
        // again, whatever the settings say about the preview.
        let secrets = self.traces(project, git, &proposal.wishes()).await;
        let basis = match proposal.basis().await {
            Ok(basis) => Some(basis),
            Err(error) if hand == Hand::This => return Err(error),
            // If nobody could look before either, the user knows that.
            Err(_) => None,
        };
        if basis != seen.basis || secrets != seen.secrets {
            return Ok(Carried::Changed);
        }
        for step in steps {
            git.spares_apart(&step.wish).await?;
        }
        for step in steps {
            git.keep_before(step.operation, &step.wish.words()).await?;
            if !step.certain {
                // It can take away something else than what its words say.
                git.keep_before(Operation::Other, &step.wish.words())
                    .await?;
            }
        }
        if hand == Hand::Agent {
            return Ok(Carried::Ready);
        }
        let [Step { wish, .. }] = &steps[..] else {
            return Err(EngineError::new("bad_request", "args"));
        };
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
