//! What a push brings to a branch on a remote, and what it would bring after a
//! merge or rebase. Only reads what is known here.

use owo_git_domain::advice::Strategy;
use owo_git_domain::branch_rules::Arrival;

use super::Git;
use crate::error::Result;

/// Signatures of more commits are not looked at.
const MOST_SIGNATURES: &str = "--max-count=500";

impl Git {
    /// The commit in use, pushed to `branch` of `remote`.
    pub async fn arrival(&self, remote: &str, branch: &str) -> Result<Arrival> {
        let old = self.last_known(remote, branch).await;
        let mut arrival = self
            .brings(remote, branch, old.as_deref(), &["HEAD"])
            .await?;
        if let Some(old) = &old {
            arrival.replaces = self.count(&[old, "--not", "HEAD"]).await? > 0;
        }
        Ok(arrival)
    }

    /// The same, once `source` is brought in. `None` if the branch is not there
    /// yet: then nobody can have made rules for it that matter now.
    pub async fn arrival_after(
        &self,
        remote: &str,
        branch: &str,
        source: &str,
        strategy: Strategy,
    ) -> Result<Option<Arrival>> {
        let Some(old) = self.last_known(remote, branch).await else {
            return Ok(None);
        };
        let ours = self.resolve("HEAD").await?;
        let theirs = self.resolve(source).await?;
        if strategy == Strategy::Rebase {
            // The commits from here are written again. Whether they will be
            // signed is not known yet, and merges among them disappear.
            let theirs = [theirs.as_str()];
            let mut arrival = self.brings(remote, branch, Some(&old), &theirs).await?;
            arrival.commits += self.count(&[&ours, "--not", theirs[0]]).await?;
            arrival.replaces = self.count(&[&old, "--not", theirs[0]]).await? > 0;
            return Ok(Some(arrival));
        }
        let both = [ours.as_str(), theirs.as_str()];
        let mut arrival = self.brings(remote, branch, Some(&old), &both).await?;
        let diverged = self.count(&[&ours, "--not", &theirs]).await? > 0
            && self.count(&[&theirs, "--not", &ours]).await? > 0;
        if diverged {
            arrival.commits += 1;
            arrival.merges += 1;
        }
        Ok(Some(arrival))
    }

    /// Where the branch was the last time somebody looked.
    async fn last_known(&self, remote: &str, branch: &str) -> Option<String> {
        self.resolve(&format!("refs/remotes/{remote}/{branch}"))
            .await
            .ok()
    }

    async fn brings(
        &self,
        remote: &str,
        branch: &str,
        old: Option<&str>,
        tips: &[&str],
    ) -> Result<Arrival> {
        // What a new branch shares with others on the remote is not new there.
        let others = format!("--remotes={remote}");
        let mut range = tips.to_vec();
        range.extend(["--not", old.unwrap_or(&others)]);
        let mut merges = vec!["--merges"];
        merges.extend(&range);
        let mut newest = vec!["rev-list", MOST_SIGNATURES];
        newest.extend(&range);
        let ids: Vec<String> = self
            .line(&newest)
            .await?
            .lines()
            .map(str::to_owned)
            .collect();
        let objects = self.signed_objects(&ids).await?;
        let unsigned = objects.iter().filter(|object| object.kind.is_none());
        Ok(Arrival {
            branch: branch.to_owned(),
            creates: old.is_none(),
            commits: self.count(&range).await?,
            merges: self.count(&merges).await?,
            unsigned: unsigned.count() as u32,
            ..Arrival::default()
        })
    }
}
