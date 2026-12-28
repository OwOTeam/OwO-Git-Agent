//! Compare HEAD to the actual rehearsal tree. Comparing the tips instead would
//! show the user's own changes as deletions on diverged branches.

use owo_git_domain::diff::{FileDiff, parse_diff};
use owo_git_domain::status::FileChange;

use super::Git;
use super::inspect::{DIFF_OPTIONS, parse_name_status};
use super::integrate::Scratch;
use super::run::{Network, success};
use crate::error::Result;

impl Git {
    pub(super) async fn merge_files(
        &self,
        scratch: &Scratch,
        ours: &str,
        tree: &str,
    ) -> Result<Vec<FileChange>> {
        let args = [
            "diff",
            "--name-status",
            "--find-renames",
            "-z",
            ours,
            tree,
            "--",
        ];
        let output = self
            .execute(&args, None, &scratch.env(), Network::None)
            .await?;
        Ok(parse_name_status(&success(output)?))
    }

    /// The original scratch folder is already gone. Recreate just the merge,
    /// without rehearsing the rebase or retaining anybody's files.
    pub async fn merge_diff(
        &self,
        source: &str,
        path: &str,
        old: Option<&str>,
    ) -> Result<FileDiff> {
        let ours = self.resolve("HEAD").await?;
        let theirs = self.resolve(source).await?;
        let scratch = self.scratch().await?;
        let tree = if self.count(&[&ours, "--not", &theirs]).await? == 0 {
            theirs
        } else {
            self.rehearse(&scratch, &ours, &theirs, None).await?.0
        };
        let mut args = vec!["diff"];
        args.extend(DIFF_OPTIONS);
        args.extend([&ours[..], &tree[..], "--"]);
        args.extend(old);
        args.push(path);
        let output = self
            .execute(&args, None, &scratch.env(), Network::None)
            .await?;
        Ok(parse_diff(path, &success(output)?))
    }
}
