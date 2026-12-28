//! Brings another branch in: rehearses it first, then merges or rebases.

use std::collections::HashSet;
use std::path::Path;

use owo_git_domain::advice::{Advice, Situation, Strategy, is_main_line, recommend};
use owo_git_domain::history::Commit;
use owo_git_domain::submodule::Step;
use serde::{Deserialize, Serialize};

use super::inspect::{CommitRef, OperationKind};
use super::run::{Network, failure};
use super::{Git, check_revision};
use crate::error::{EngineError, Result};

/// A rebase longer than this is not rehearsed to the end.
const MAX_REHEARSED_COMMITS: usize = 200;
const LISTED_COMMITS: u32 = 30;
const LISTED_FILES: usize = 50;

/// Where a rehearsed rebase would stop first.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct RebaseStop {
    pub step: usize,
    pub commit: CommitRef,
    pub files: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct IntegrationPreview {
    /// The state it was made from. See `is_still`.
    pub seen: String,
    pub source: String,
    pub branch: Option<String>,
    pub ahead: u32,
    pub behind: u32,
    /// Commits a rebase would rewrite although a remote already has them.
    pub published: u32,
    pub merge_conflicts: Vec<String>,
    /// Commits a rebase would apply again.
    pub rebase_steps: usize,
    pub rebase_stop: Option<RebaseStop>,
    pub rebase_unknown: bool,
    /// Files changed on both sides. Git may combine them without a conflict
    /// and the result can still be wrong, so they deserve a look.
    pub changed_on_both: Vec<String>,
    /// Submodules that have to be updated afterwards.
    pub submodules: Vec<Step>,
    /// Uncommitted changes are present.
    pub dirty: bool,
    pub incoming: Vec<Commit>,
    pub local: Vec<Commit>,
    pub advice: Advice,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Integration {
    Done,
    /// Git stopped and waits for the conflicts to be resolved.
    Conflicts,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum OperationStep {
    Continue,
    Skip,
    Abort,
}

/// Rehearsals write their objects into a folder that is deleted afterwards,
/// so looking at a preview does not grow the repository.
pub(super) struct Scratch {
    folder: tempfile::TempDir,
    objects: String,
}

impl Scratch {
    pub(super) fn env(&self) -> [(&'static str, &str); 2] {
        // Made from a text by `scratch`, so it is one.
        let folder = self.folder.path().to_str().unwrap_or_default();
        [
            ("GIT_OBJECT_DIRECTORY", folder),
            ("GIT_ALTERNATE_OBJECT_DIRECTORIES", &self.objects),
        ]
    }
}

impl Git {
    pub async fn preview(&self, source: &str) -> Result<IntegrationPreview> {
        let seen = self.state().await?;
        let theirs = self.resolve(source).await?;
        let ours = self.resolve("HEAD").await?;
        let status = self.status().await?;
        let base = self.line(&["merge-base", &ours, &theirs]).await.ok();
        let ahead = self.count(&[&ours, "--not", &theirs]).await?;
        let behind = self.count(&[&theirs, "--not", &ours]).await?;
        let published = ahead - self.count(&[&ours, "--not", &theirs, "--remotes"]).await?;
        let local_merges = self.count(&["--merges", &ours, "--not", &theirs]).await?;

        // If neither way is possible, there is nothing to compare.
        if behind > 0
            && let Err(error) = self.spare_integrating(source, Strategy::Merge).await
            && self
                .spare_integrating(source, Strategy::Rebase)
                .await
                .is_err()
        {
            return Err(error);
        }
        let scratch = self.scratch().await?;
        let diverged = ahead > 0 && behind > 0;
        let merge_conflicts = if diverged && base.is_some() {
            self.rehearse(&scratch, &ours, &theirs, None).await?.1
        } else {
            Vec::new()
        };
        let commits = if diverged && base.is_some() {
            self.commits_to_replay(&ours, &theirs).await?
        } else {
            Vec::new()
        };
        let rebase_unknown = commits.len() > MAX_REHEARSED_COMMITS;
        let rebase_stop = if rebase_unknown {
            None
        } else {
            self.rehearse_rebase(&scratch, &theirs, &commits).await?
        };

        let situation = Situation {
            ahead,
            behind,
            published,
            local_merges,
            merge_conflicts: merge_conflicts.len(),
            rebase_conflicts: rebase_stop.is_some(),
            rebase_unknown,
            on_main_line: status.branch.as_deref().is_some_and(is_main_line),
            source_is_upstream: status.upstream.as_deref() == Some(source),
            shares_history: base.is_some(),
        };
        Ok(IntegrationPreview {
            seen,
            source: source.to_owned(),
            changed_on_both: match &base {
                Some(base) if diverged => self.changed_on_both(base, &ours, &theirs).await?,
                _ => Vec::new(),
            },
            submodules: match &base {
                Some(base) => self.steps_to_bring(base, &ours, &theirs).await?,
                None => Vec::new(),
            },
            dirty: status.has_tracked_changes(),
            branch: status.branch,
            ahead,
            behind,
            published,
            merge_conflicts,
            rebase_steps: commits.len(),
            rebase_stop,
            rebase_unknown,
            incoming: self
                .range(&format!("{ours}..{theirs}"), "", LISTED_COMMITS)
                .await?,
            local: self
                .range(&format!("{theirs}..{ours}"), "", LISTED_COMMITS)
                .await?,
            advice: recommend(&situation),
        })
    }

    pub(super) async fn count(&self, revisions: &[&str]) -> Result<u32> {
        let mut args = vec!["rev-list", "--count"];
        args.extend(revisions);
        let line = self.line(&args).await?;
        line.parse()
            .map_err(|_| EngineError::new("git_failed", line))
    }

    /// The commits `git rebase` would pick, oldest first. Merges are dropped,
    /// and so are changes the other side already contains.
    pub(super) async fn commits_to_replay(&self, ours: &str, theirs: &str) -> Result<Vec<String>> {
        let range = format!("{theirs}...{ours}");
        let args = [
            "rev-list",
            "--reverse",
            "--topo-order",
            "--no-merges",
            "--right-only",
            "--cherry-pick",
            &range,
        ];
        Ok(self.line(&args).await?.lines().map(str::to_owned).collect())
    }

    async fn rehearse_rebase(
        &self,
        scratch: &Scratch,
        onto: &str,
        commits: &[String],
    ) -> Result<Option<RebaseStop>> {
        let mut current = self
            .line(&["rev-parse", &format!("{onto}^{{tree}}")])
            .await?;
        for (index, commit) in commits.iter().enumerate() {
            let parent = match self.resolve(&format!("{commit}^")).await {
                Ok(parent) => parent,
                Err(_) => self.empty_tree().await?,
            };
            let (tree, files) = self
                .rehearse(scratch, &current, commit, Some(&parent))
                .await?;
            if !files.is_empty() {
                return Ok(Some(RebaseStop {
                    step: index + 1,
                    commit: self.commit_ref(commit).await?,
                    files,
                }));
            }
            current = tree;
        }
        Ok(None)
    }

    /// Merges two commits or trees in memory. Returns the resulting tree and
    /// the conflicted files.
    pub(super) async fn rehearse(
        &self,
        scratch: &Scratch,
        ours: &str,
        theirs: &str,
        base: Option<&str>,
    ) -> Result<(String, Vec<String>)> {
        let base = base.map(|base| format!("--merge-base={base}"));
        let mut args = vec![
            "merge-tree",
            "--write-tree",
            "-z",
            "--name-only",
            "--no-messages",
        ];
        args.extend(base.as_deref());
        args.extend([ours, theirs]);
        let output = self
            .execute(&args, None, &scratch.env(), Network::None)
            .await?;
        // 0 means clean and 1 means conflicts. Anything else is a failure.
        if !matches!(output.status.code(), Some(0 | 1)) {
            return Err(failure(&output));
        }
        let text = String::from_utf8_lossy(&output.stdout);
        let mut fields = text.split('\0').filter(|field| !field.is_empty());
        let tree = fields.next().unwrap_or_default().to_owned();
        let mut files: Vec<String> = fields.map(str::to_owned).collect();
        files.dedup();
        Ok((tree, files))
    }

    pub(super) async fn scratch(&self) -> Result<Scratch> {
        let objects = self.line(&["rev-parse", "--git-path", "objects"]).await?;
        let objects = self.path().join(Path::new(&objects));
        Ok(Scratch {
            folder: tempfile::tempdir()?,
            objects: objects.to_string_lossy().into_owned(),
        })
    }

    async fn changed_on_both(&self, base: &str, ours: &str, theirs: &str) -> Result<Vec<String>> {
        let ours = self.changed_files(base, ours).await?;
        let theirs = self.changed_files(base, theirs).await?;
        let theirs: HashSet<&String> = theirs.iter().collect();
        let both = ours.iter().filter(|path| theirs.contains(path));
        Ok(both.take(LISTED_FILES).cloned().collect())
    }

    async fn changed_files(&self, from: &str, to: &str) -> Result<Vec<String>> {
        let output = self.run(&["diff", "--name-only", "-z", from, to]).await?;
        let text = String::from_utf8_lossy(&output);
        let names = text.split('\0').filter(|name| !name.is_empty());
        Ok(names.map(str::to_owned).collect())
    }

    /// Carries out a merge, rebase or fast-forward. `autostash` puts
    /// uncommitted changes aside and brings them back afterwards.
    pub async fn integrate(
        &self,
        source: &str,
        strategy: Strategy,
        autostash: bool,
    ) -> Result<Integration> {
        check_revision(source)?;
        self.resolve(source).await?;
        if self.operation().await?.is_some() {
            return Err(EngineError::code("operation_running"));
        }
        if self.status().await?.has_tracked_changes() && !autostash {
            return Err(EngineError::code("git_dirty"));
        }
        let (action, mut args) = match strategy {
            Strategy::Nothing => return Ok(Integration::Done),
            Strategy::FastForward => ("merge", vec!["merge", "--ff-only", "--quiet"]),
            Strategy::Merge => ("merge", vec!["merge", "--no-edit", "--no-ff", "--quiet"]),
            Strategy::Rebase => ("rebase", vec!["rebase", "--quiet"]),
        };
        self.spare_integrating(source, strategy).await?;
        self.backup(action).await?;
        if autostash {
            args.push("--autostash");
        }
        args.push(source);
        self.advance(&args, &[]).await
    }

    /// Continues, skips a commit, or goes back to the state before.
    pub async fn step_operation(&self, step: OperationStep) -> Result<Integration> {
        self.prepare_step(step, None, None).await?;
        self.advance_step(step, None, None).await
    }

    pub(crate) async fn advance_step(
        &self,
        step: OperationStep,
        message: Option<&str>,
        decision: Option<&super::Decision>,
    ) -> Result<Integration> {
        let operation = self
            .operation()
            .await?
            .ok_or_else(|| EngineError::code("no_operation"))?;
        let command = match operation.kind {
            OperationKind::Merge => "merge",
            OperationKind::Rebase => "rebase",
            OperationKind::CherryPick => "cherry-pick",
            OperationKind::Revert => "revert",
        };
        let flag = match step {
            OperationStep::Continue => {
                if !self.status().await?.conflicts.is_empty() {
                    return Err(EngineError::code("conflicts_left"));
                }
                "--continue"
            }
            OperationStep::Skip if operation.kind == OperationKind::Merge => {
                return Err(EngineError::code("bad_request"));
            }
            OperationStep::Skip => "--skip",
            OperationStep::Abort => "--abort",
        };
        let keep = decision.filter(|d| !d.stage && operation.kind == OperationKind::Rebase);
        let paths = keep.map_or(&[][..], |d| d.pending.paths.as_slice());
        self.spare_stepping(operation.kind, step, paths).await?;
        match (operation.kind, step) {
            (OperationKind::Merge, _) => {}
            // The commits that were moved so far, with the conflicts resolved in them.
            (OperationKind::Rebase, OperationStep::Abort) => self.backup_loose(None).await?,
            (OperationKind::Rebase, _) => self.backup_unmoved().await?,
            (_, OperationStep::Abort) => self.backup_sequence().await?,
            _ => {}
        }
        if let Some(text) = message {
            if operation.kind != OperationKind::Merge || step != OperationStep::Continue {
                return Err(EngineError::code("bad_request"));
            }
            self.commit(text, false).await?;
            return Ok(Integration::Done);
        }
        if !paths.is_empty() {
            return self.rebase_staged(paths).await;
        }
        self.advance(&[command, flag], &[]).await
    }

    /// Runs a command that may stop with conflicts, which is not a failure.
    pub(super) async fn advance(&self, args: &[&str], env: &[(&str, &str)]) -> Result<Integration> {
        let output = self.execute(args, None, env, Network::None).await?;
        // Checked even after success: bringing back stashed changes can leave
        // conflicts, and Git reports success then.
        if !self.status().await?.conflicts.is_empty() {
            return Ok(Integration::Conflicts);
        }
        if output.status.success() {
            return Ok(Integration::Done);
        }
        let error = failure(&output);
        // A picked commit whose changes are already present.
        if self.operation().await?.is_some() && self.nothing_staged().await? {
            return Err(EngineError::new("empty_commit", error.detail));
        }
        Err(error)
    }

    async fn nothing_staged(&self) -> Result<bool> {
        Ok(self.status().await?.staged.is_empty())
    }
}
