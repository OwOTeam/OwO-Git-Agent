//! Commands that talk to a remote. Git can tell what they would do.

use owo_git_domain::rehearsal::{Moment, Pointer, Rehearsal, draw};

use crate::error::Result;
use crate::git::Git;
use crate::git::run::{Network, failure};

impl Git {
    /// Asks the remote what it would do, without sending anything.
    pub(super) async fn rehearse_push(&self, rest: &[String], before: Moment) -> Result<Rehearsal> {
        // The last word counts, so ours come after those of the agent. Hooks of
        // the project are programs, too.
        let mut args = vec!["push", "--porcelain"];
        let end = rest
            .iter()
            .position(|word| word == "--")
            .unwrap_or(rest.len());
        args.extend(rest[..end].iter().map(String::as_str));
        args.extend(["--dry-run", "--no-verify"]);
        args.extend(rest[end..].iter().map(String::as_str));
        let output = self.execute(&args, None, &[], Network::Foreground).await?;
        let fails = (!output.status.success()).then(|| failure(&output).detail);
        let after = self.pushed(&before, &String::from_utf8_lossy(&output.stdout));
        let commits = self.around(&before, &after).await?;
        let (before, after) = draw(&before, &after, &commits);
        Ok(Rehearsal {
            before,
            after,
            fails,
            ..Rehearsal::default()
        })
    }

    pub(super) async fn rehearse_fetch(
        &self,
        rest: &[String],
        before: Moment,
    ) -> Result<Rehearsal> {
        let (after, fails) = self.fetched(rest, &before).await?;
        let commits = self.around(&before, &after).await?;
        let (before, after) = draw(&before, &after, &commits);
        Ok(Rehearsal {
            before,
            after,
            fails,
            ..Rehearsal::default()
        })
    }

    /// Asks the remote for news. The commits come along, but no branch moves.
    pub(super) async fn fetched(
        &self,
        rest: &[String],
        before: &Moment,
    ) -> Result<(Moment, Option<String>)> {
        // Git would set `origin/HEAD`, even with `--dry-run`.
        let remotes = self.line(&["remote"]).await?;
        let settings: Vec<String> = remotes
            .lines()
            .map(|remote| format!("remote.{remote}.followRemoteHEAD=never"))
            .collect();
        let mut args: Vec<&str> = settings.iter().flat_map(|one| ["-c", one]).collect();
        args.extend(["fetch", "--porcelain"]);
        let end = rest
            .iter()
            .position(|word| word == "--")
            .unwrap_or(rest.len());
        args.extend(rest[..end].iter().map(String::as_str));
        args.push("--dry-run");
        args.extend(rest[end..].iter().map(String::as_str));
        let output = self.execute(&args, None, &[], Network::Foreground).await?;
        let mut after = before.clone();
        if !output.status.success() {
            return Ok((after, Some(failure(&output).detail)));
        }
        // Lines such as `* <old> <new> refs/remotes/origin/a`.
        for line in String::from_utf8_lossy(&output.stdout).lines() {
            let words: Vec<&str> = line
                .get(1..)
                .unwrap_or_default()
                .split_whitespace()
                .collect();
            let [_, commit, name] = words[..] else {
                continue;
            };
            if !name.starts_with("refs/") {
                continue;
            }
            after.pointers.retain(|p| p.name != name);
            if commit.bytes().any(|byte| byte != b'0') {
                after.pointers.push(Pointer {
                    name: name.to_owned(),
                    commit: commit.to_owned(),
                });
            }
        }
        Ok((after, None))
    }

    /// Reads lines such as `*\trefs/heads/a:refs/heads/a\t[new branch]`.
    fn pushed(&self, before: &Moment, told: &str) -> Moment {
        let mut after = before.clone();
        let find = |name: &str| {
            let mut pointers = before.pointers.iter();
            pointers.find(|p| p.name == name).map(|p| p.commit.clone())
        };
        for line in told.lines() {
            let mut fields = line.split('\t');
            let (Some(flag), Some(names)) = (fields.next(), fields.next()) else {
                continue;
            };
            let Some((from, to)) = names.split_once(':') else {
                continue;
            };
            let Some(branch) = to.strip_prefix("refs/heads/") else {
                continue;
            };
            let ending = format!("/{branch}");
            let known = after
                .pointers
                .iter()
                .find(|p| p.name.starts_with("refs/remotes/") && p.name.ends_with(&ending))
                .map(|p| p.name.clone());
            let name = known.unwrap_or_else(|| format!("refs/remotes/origin/{branch}"));
            after.pointers.retain(|p| p.name != name);
            if flag != "-"
                && let Some(commit) = find(from)
            {
                after.pointers.push(Pointer { name, commit });
            }
        }
        after
    }
}
