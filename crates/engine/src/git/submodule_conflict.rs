//! A conflict about the commit of a submodule. There is no file to take from a
//! side: `git checkout --theirs` reports success and does nothing, and adding
//! the folder notes the commit that happens to be open in it.

use owo_git_domain::diff::fingerprint;
use owo_git_domain::submodule::parse_declared;
use serde::Serialize;

use super::conflict::WholeFile;
use super::inspect::OperationKind;
use super::submodule::Home;
use super::submodule_edit::IN_FILE;
use super::{Git, check_revision};
use crate::error::{EngineError, Result};

/// How Git marks a submodule in its lists.
const SUBMODULE: &str = "160000 ";

/// The commits a submodule has on both sides.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct SubmoduleSides {
    /// `None` if a side does not have it any more.
    pub ours: Option<String>,
    pub theirs: Option<String>,
    /// Open in its folder. `None` if it is not downloaded.
    pub open: Option<String>,
}

impl SubmoduleSides {
    /// Identifies what the user saw.
    pub(super) fn version(&self) -> String {
        fingerprint(format!("{:?}", (&self.ours, &self.theirs, &self.open)).as_bytes())
    }
}

impl Git {
    /// `None` if the conflict is not about a submodule.
    pub(super) async fn submodule_sides(&self, path: &str) -> Result<Option<SubmoduleSides>> {
        let args = ["ls-files", "--unmerged", "-z", "--", path];
        let output = self.run(&args).await?;
        let output = String::from_utf8_lossy(&output);
        // Each record is "mode id stage<TAB>path".
        let records: Vec<&str> = output.split('\0').filter(|one| !one.is_empty()).collect();
        if records.is_empty() || !records.iter().all(|one| one.starts_with(SUBMODULE)) {
            return Ok(None);
        }
        let side = |stage: &str| {
            records.iter().find_map(|record| {
                let mut fields = record.split('\t').next()?.split(' ').skip(1);
                let id = fields.next()?;
                (fields.next() == Some(stage)).then(|| id.to_owned())
            })
        };
        let open = match self.submodule_home("", path).await? {
            Home::Open => Git::new(self.path().join(path)).head().await,
            _ => None,
        };
        Ok(Some(SubmoduleSides {
            ours: side("2"),
            theirs: side("3"),
            open,
        }))
    }

    /// Notes the commit of a side, or takes the submodule out of the project.
    /// Its folder stays as it is: it can hold work that is nowhere else.
    pub(super) async fn settle_submodule(
        &self,
        path: &str,
        choice: WholeFile,
        sides: &SubmoduleSides,
    ) -> Result<()> {
        let commit = match choice {
            WholeFile::Ours => sides.ours.as_deref(),
            WholeFile::Theirs => sides.theirs.as_deref(),
            WholeFile::Delete => None,
            WholeFile::AsIs => match &sides.open {
                Some(open) => Some(open.as_str()),
                None => return Err(EngineError::new("folder_missing", path)),
            },
        };
        let Some(commit) = commit else {
            self.run(&["update-index", "--force-remove", "--", path])
                .await?;
            return self.withdraw(path).await;
        };
        self.note_commit(path, commit).await?;
        // The side that removed it has also removed where it comes from.
        for (side, revision) in [
            (&sides.ours, Some("HEAD".to_owned())),
            (&sides.theirs, self.their_revision().await?),
        ] {
            if let (Some(_), Some(revision)) = (side, revision) {
                self.declare_like(path, &revision).await?;
            }
        }
        Ok(())
    }

    /// Returns whether it was about a submodule. Git cannot merge one again.
    pub(super) async fn reopen_submodule(&self, path: &str) -> Result<bool> {
        let args = ["ls-files", "--resolve-undo", "-z", "--", path];
        let before = self.run(&args).await?;
        if !before.starts_with(SUBMODULE.as_bytes()) {
            return Ok(false);
        }
        self.run(&["update-index", "--unresolve", "--", path])
            .await?;
        Ok(true)
    }

    /// The commit whose files are the other side. Nobody knows it for changes
    /// that were stashed.
    async fn their_revision(&self) -> Result<Option<String>> {
        let running = self.operation().await?.map(|running| running.kind);
        let name = running.map(|kind| match kind {
            OperationKind::Merge => "MERGE_HEAD",
            OperationKind::Rebase => "REBASE_HEAD",
            OperationKind::CherryPick => "CHERRY_PICK_HEAD",
            OperationKind::Revert => "REVERT_HEAD^",
        });
        Ok(name.map(str::to_owned))
    }

    /// Writes into `.gitmodules` what another commit says about a submodule, if
    /// nothing is there. A file with a conflict of its own is left alone.
    async fn declare_like(&self, path: &str, revision: &str) -> Result<()> {
        let known = self.declared_submodules().await?;
        if known.iter().any(|one| one.path == path) || self.submodule_file_is_free().await.is_err()
        {
            return Ok(());
        }
        check_revision(revision)?;
        let blob = format!("--blob={revision}:.gitmodules");
        // It has no such file, or a damaged one.
        let Ok(found) = self
            .run(&["config", "-z", &blob, "--get-regexp", r"^submodule\."])
            .await
        else {
            return Ok(());
        };
        let before = parse_declared(&found);
        let Some(entry) = before.into_iter().find(|one| one.path == path) else {
            return Ok(());
        };
        let fields = [
            ("path", Some(entry.path)),
            ("url", entry.url),
            ("branch", entry.branch),
        ];
        for (field, value) in fields {
            // Git would read these as options.
            let Some(value) = value.filter(|value| !value.starts_with('-')) else {
                continue;
            };
            let key = format!("submodule.{}.{field}", entry.name);
            let mut args = vec!["config"];
            args.extend(IN_FILE);
            args.extend([&key, value.as_str()]);
            self.run(&args).await?;
        }
        self.stage_declared().await
    }

    /// The reverse, for a submodule that is not wanted after all.
    async fn withdraw(&self, path: &str) -> Result<()> {
        let known = self.declared_submodules().await?;
        let entry = known.iter().find(|one| one.path == path);
        let Some(entry) = entry.filter(|one| !one.name.is_empty()) else {
            return Ok(());
        };
        if self.submodule_file_is_free().await.is_err() {
            return Ok(());
        }
        self.forget_entry(&IN_FILE, &entry.name).await?;
        self.stage_declared().await
    }
}
