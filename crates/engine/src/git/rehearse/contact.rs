//! Commands that talk to a remote. Git can tell what they would do.

use owo_git_domain::failure::classify;
use owo_git_domain::git_command::pushes_to;
use owo_git_domain::rehearsal::{Moment, Pointer, Rehearsal, sent_tags};

use crate::error::{EngineError, Result};
use crate::git::Git;
use crate::git::run::{Network, failure};

impl Git {
    pub(super) async fn rehearse_push(&self, rest: &[String], before: Moment) -> Result<Rehearsal> {
        let (after, told, fails) = self.ask_remote(rest, &before).await?;
        Ok(Rehearsal {
            tags: sent_tags(&told),
            fails: fails.map(|refused| refused.detail),
            ..self.compare_moments(&before, &after).await?
        })
    }

    /// Asks the remote what it would do, without sending anything: where the
    /// branches would be, what Git wrote, and why it would not work.
    async fn ask_remote(
        &self,
        rest: &[String],
        before: &Moment,
    ) -> Result<(Moment, String, Option<EngineError>)> {
        // The last word counts, so ours come after those of the agent. Hooks of
        // the project are programs, too.
        let alone = self.alone_on_push().await?;
        let mut args = vec!["push", "--porcelain"];
        args.extend(alone.iter().map(String::as_str));
        let end = rest
            .iter()
            .position(|word| word == "--")
            .unwrap_or(rest.len());
        args.extend(rest[..end].iter().map(String::as_str));
        args.extend(["--dry-run", "--no-verify"]);
        args.extend(rest[end..].iter().map(String::as_str));
        let output = self.execute(&args, None, &[], Network::Foreground).await?;
        let told = String::from_utf8_lossy(&output.stdout);
        let fails = (!output.status.success()).then(|| refusal(&failure(&output), &told));
        let after = self.pushed(before, &told, pushes_to(rest)).await;
        Ok((after, told.into_owned(), fails))
    }

    /// The same for a command of ours, which is known to be right. A refusal is
    /// the one that would come for real. Also tells whether anything is sent.
    pub async fn try_push(&self, words: &[String], before: &Moment) -> Result<(Moment, bool)> {
        let (after, told, fails) = self.ask_remote(words, before).await?;
        if let Some(refused) = fails {
            return Err(refused);
        }
        let sends = |line: &str| line.contains('\t') && !line.starts_with('=');
        Ok((after, told.lines().any(sends)))
    }

    /// What fetching would bring or take away.
    /// `input` are further names, if there are too many for the command line.
    pub async fn try_fetch(
        &self,
        words: &[String],
        input: Option<&str>,
        before: &Moment,
    ) -> Result<Moment> {
        match self.fetched(words, input, before).await? {
            (after, None) => Ok(after),
            (_, Some(refused)) => Err(refused),
        }
    }

    pub(super) async fn rehearse_fetch(
        &self,
        rest: &[String],
        before: Moment,
    ) -> Result<Rehearsal> {
        let (after, fails) = self.fetched(rest, None, &before).await?;
        Ok(Rehearsal {
            fails: fails.map(|refused| refused.detail),
            ..self.compare_moments(&before, &after).await?
        })
    }

    /// Asks the remote for news. The commits come along, but no branch moves.
    pub(super) async fn fetched(
        &self,
        rest: &[String],
        input: Option<&str>,
        before: &Moment,
    ) -> Result<(Moment, Option<EngineError>)> {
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
        let output = self
            .execute(&args, input.map(str::as_bytes), &[], Network::Foreground)
            .await?;
        let mut after = before.clone();
        if !output.status.success() {
            return Ok((after, Some(failure(&output))));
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
                if name.starts_with("refs/tags/") {
                    // A tag can be an object of its own, in front of the commit.
                    if let Ok(behind) = self.resolve(commit).await
                        && behind != commit
                    {
                        after.tags.insert(commit.to_owned(), behind);
                    }
                }
                after.pointers.push(Pointer {
                    name: name.to_owned(),
                    commit: commit.to_owned(),
                });
            }
        }
        Ok((after, None))
    }

    /// Reads lines such as `*\trefs/heads/a:refs/heads/a\t[new branch]`.
    async fn pushed(&self, before: &Moment, told: &str, remote: Option<&str>) -> Moment {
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
            let commit = match find(from) {
                // Such as `HEAD` or the number of a commit.
                None if flag != "-" => match self.resolve(from).await {
                    Ok(commit) => Some(commit),
                    Err(_) => continue,
                },
                commit => commit,
            };
            let is_it = |name: &str| {
                let place = name.strip_prefix("refs/remotes/");
                let place = place.and_then(|place| place.split_once('/'));
                place.is_some_and(|(_, name)| name == branch)
            };
            let known = after.pointers.iter().find(|p| is_it(&p.name));
            let name = match (remote, known) {
                (None, Some(known)) => known.name.clone(),
                (remote, _) => format!("refs/remotes/{}/{branch}", remote.unwrap_or("origin")),
            };
            after.pointers.retain(|p| p.name != name);
            if flag != "-"
                && let Some(commit) = commit
            {
                after.pointers.push(Pointer { name, commit });
            }
        }
        after
    }
}

/// With `--porcelain`, the reason for each branch is not among the errors.
fn refusal(error: &EngineError, told: &str) -> EngineError {
    let reasons = told.lines().filter(|line| line.starts_with('!'));
    let mut lines = vec![error.detail.as_str()];
    lines.extend(reasons);
    let detail = lines.join("\n");
    EngineError::new(classify(&detail), detail)
}
