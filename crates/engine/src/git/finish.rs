//! A resolved conflict is no longer an unmerged index entry. Its working
//! version can nevertheless differ from the one a continuation would commit.

use std::collections::HashSet;
use std::io::ErrorKind;

use serde::{Deserialize, Serialize};

use super::{Git, Integration, OperationKind, OperationStep, stamp};
use crate::error::{EngineError, Result};

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Pending {
    pub paths: Vec<String>,
    pub version: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Decision {
    pub pending: Pending,
    pub stage: bool,
}

impl Git {
    pub async fn merge_title(&self) -> Result<Option<String>> {
        let path = self.git_dir().await?.join("MERGE_MSG");
        Ok(
            super::inspect::read_line(&path)
                .and_then(|text| text.lines().next().map(str::to_owned)),
        )
    }

    /// Git keeps the previous stages even after resolving with an external
    /// editor. The conflict list in MERGE_MSG survives rebuilding the index.
    pub async fn pending_resolutions(&self) -> Result<Option<Pending>> {
        let status = self.status().await?;
        if !status.conflicts.is_empty() {
            return Err(EngineError::code("conflicts_left"));
        }
        if status.unstaged.is_empty() {
            return Ok(None);
        }
        let undo = self.run(&["ls-files", "--resolve-undo", "-z"]).await?;
        let undo = String::from_utf8_lossy(&undo);
        let mut known: HashSet<_> = undo
            .split('\0')
            .filter_map(|line| line.split_once('\t').map(|(_, path)| path))
            .collect();
        let dir = self.git_dir().await?;
        let message = super::inspect::read_line(&dir.join("MERGE_MSG")).unwrap_or_default();
        if let Some((_, conflicts)) = message.rsplit_once("\n# Conflicts:\n") {
            known.extend(
                conflicts
                    .lines()
                    .filter_map(|line| line.strip_prefix("#\t")),
            );
        }
        let mut paths = Vec::new();
        let mut parts = vec![self.state().await?.into_bytes()];
        for file in status.unstaged {
            if !known.contains(file.path.as_str()) || file.submodule.is_some() {
                continue;
            }
            let path = file.path;
            let place = self.inside(&path)?;
            self.real_folder(&path).await?;
            let hash = match tokio::fs::symlink_metadata(&place).await {
                Err(e) if e.kind() == ErrorKind::NotFound => Vec::new(),
                Err(e) => return Err(e.into()),
                Ok(info) if info.is_symlink() => tokio::fs::read_link(place)
                    .await?
                    .as_os_str()
                    .as_encoded_bytes()
                    .to_vec(),
                Ok(info) if info.is_file() => {
                    self.run(&["hash-object", "--no-filters", "--", &path])
                        .await?
                }
                _ => return Err(EngineError::new("bad_path", path)),
            };
            parts.push(path.as_bytes().to_vec());
            parts.push(hash);
            paths.push(path);
        }
        Ok((!paths.is_empty()).then(|| Pending {
            paths,
            version: stamp(&parts),
        }))
    }

    /// Check the exact file list and its contents, even with previews off.
    pub(crate) async fn check_step(
        &self,
        step: OperationStep,
        decision: Option<&Decision>,
    ) -> Result<Option<Pending>> {
        if step != OperationStep::Continue
            || self
                .operation()
                .await?
                .is_none_or(|op| op.kind == OperationKind::Revert)
        {
            if decision.is_some() {
                return Err(EngineError::code("bad_request"));
            }
            return Ok(None);
        }
        let pending = self.pending_resolutions().await?;
        if let Some(choice) = decision
            && pending.as_ref() != Some(&choice.pending)
        {
            return Err(EngineError::code("git_state_changed"));
        }
        Ok(pending)
    }

    pub(crate) async fn prepare_step(
        &self,
        step: OperationStep,
        message: Option<&str>,
        decision: Option<&Decision>,
    ) -> Result<()> {
        if let Some(text) = message {
            if step != OperationStep::Continue
                || !matches!(
                    self.operation().await?.map(|op| op.kind),
                    Some(OperationKind::Merge)
                )
            {
                return Err(EngineError::code("bad_request"));
            }
            if text.trim().is_empty() {
                return Err(EngineError::code("empty_message"));
            }
        }
        // The copy has normalized line endings and different refs. The real
        // folder was checked before making it, while holding the same lock.
        if !self.cut_off && self.check_step(step, decision).await?.is_some() && decision.is_none() {
            return Err(EngineError::code("git_outdated_view"));
        }
        if let Some(choice) = decision
            && choice.stage
        {
            self.stage(&choice.pending.paths).await?;
        }
        Ok(())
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
        decision: Option<&Decision>,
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
}
