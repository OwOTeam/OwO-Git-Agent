//! A conflict about the commit of a submodule. There is no file to take from a
//! side: `git checkout --theirs` reports success and does nothing, and adding
//! the folder notes the commit that happens to be open in it.

use super::Git;
use crate::error::Result;

/// How Git marks a submodule in its lists.
const SUBMODULE: &str = "160000 ";

impl Git {
    /// The commit on our side and on theirs. `None` for the whole if it is not
    /// about a submodule, and for a side that no longer has it.
    pub(super) async fn submodule_sides(&self, path: &str) -> Result<Option<[Option<String>; 2]>> {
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
        Ok(Some([side("2"), side("3")]))
    }

    /// Notes the commit, or takes the submodule out of the project. Its folder
    /// stays as it is, because it can hold work that is nowhere else.
    pub(super) async fn settle_submodule(&self, path: &str, commit: Option<&str>) -> Result<()> {
        match commit {
            Some(commit) => {
                let entry = format!("160000,{commit},{path}");
                self.run(&["update-index", "--cacheinfo", &entry]).await?;
            }
            None => {
                self.run(&["update-index", "--force-remove", "--", path])
                    .await?;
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
}
