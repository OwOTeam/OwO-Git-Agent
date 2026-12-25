//! What a push brings to a branch on a remote, and what it would bring after a
//! merge or rebase. Only reads what is known here.

use owo_git_domain::advice::Strategy;
use owo_git_domain::branch_rules::Arrival;
use owo_git_domain::pushed::{How, Sent};

use super::Git;
use crate::error::Result;

/// Signatures of more commits are not looked at.
const MOST_SIGNATURES: &str = "--max-count=500";

impl Git {
    /// What one branch gets, or loses, by a push that was tried before.
    pub async fn arrival(&self, remote: &str, sent: &Sent) -> Result<Arrival> {
        let branch = sent.branch().unwrap_or_default();
        if sent.how == How::Deleted {
            return Ok(Arrival {
                branch: branch.to_owned(),
                deletes: true,
                ..Arrival::default()
            });
        }
        let old = match &sent.old {
            // Somebody else can have put it there.
            Some(id) => self.resolve(id).await.ok(),
            None => None,
        };
        let from = self.resolve(&sent.from).await?;
        let tips = [from.as_str()];
        let arrival = self.brings(remote, branch, old.as_deref(), &tips).await?;
        Ok(Arrival {
            creates: sent.how == How::New,
            replaces: sent.how == How::Forced,
            guessed: sent.how != How::New && old.is_none(),
            ..arrival
        })
    }

    /// What a push brings once `source` is brought in. `there` says whether the
    /// remote has the branch.
    pub async fn arrival_after(
        &self,
        remote: &str,
        branch: &str,
        there: bool,
        source: &str,
        strategy: Strategy,
    ) -> Result<Arrival> {
        let old = match there {
            true => self.last_known(remote, branch).await,
            false => None,
        };
        let old = old.as_deref();
        let ours = self.resolve("HEAD").await?;
        let theirs = self.resolve(source).await?;
        let (ours, theirs) = (ours.as_str(), theirs.as_str());
        let mut arrival = if strategy == Strategy::Rebase {
            // The commits from here are written again. Whether they will be
            // signed is not known yet, and merges among them disappear.
            let mut arrival = self.brings(remote, branch, old, &[theirs]).await?;
            arrival.commits += self.count(&[ours, "--not", theirs]).await?;
            if let Some(old) = old {
                arrival.replaces = self.count(&[old, "--not", theirs]).await? > 0;
            }
            arrival
        } else {
            let mut arrival = self.brings(remote, branch, old, &[ours, theirs]).await?;
            let diverged = self.count(&[ours, "--not", theirs]).await? > 0
                && self.count(&[theirs, "--not", ours]).await? > 0;
            if diverged {
                arrival.commits += 1;
                arrival.merges += 1;
            }
            arrival
        };
        arrival.creates = !there;
        arrival.guessed = there && old.is_none();
        Ok(arrival)
    }

    /// Where the branch was the last time somebody looked.
    async fn last_known(&self, remote: &str, branch: &str) -> Option<String> {
        self.resolve(&format!("refs/remotes/{remote}/{branch}"))
            .await
            .ok()
    }

    /// Commits that are not there yet, as far as that is known here.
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
        let ids = self.line(&newest).await?;
        let ids: Vec<String> = ids.lines().map(str::to_owned).collect();
        let objects = self.signed_objects(&ids).await?;
        let unsigned = objects.iter().filter(|object| object.kind.is_none());
        Ok(Arrival {
            branch: branch.to_owned(),
            commits: self.count(&range).await?,
            merges: self.count(&merges).await?,
            unsigned: unsigned.count() as u32,
            ..Arrival::default()
        })
    }
}
