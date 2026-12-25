//! Commands that talk to a remote. Git can tell what they would do.

use owo_git_domain::failure::classify;
use owo_git_domain::git_command::pushes_to;
use owo_git_domain::pushed::{Destination, How, parse_push, tags, tips};
use owo_git_domain::rehearsal::{Moment, Pointer, Rehearsal};

use crate::error::{EngineError, Result};
use crate::git::Git;
use crate::git::run::{Network, failure};

impl Git {
    pub(super) async fn rehearse_push(&self, rest: &[String], before: Moment) -> Result<Rehearsal> {
        let (to, fails) = self.ask_remote(rest).await?;
        let after = self.after_push(&before, pushes_to(rest), &to).await;
        Ok(Rehearsal {
            tags: tags(&to),
            fails: fails.map(|refused| refused.detail),
            unpushed: self.unpushed_submodules(&tips(&to)).await?,
            ..self.compare_moments(&before, &after).await?
        })
    }

    /// Asks the remote what it would do, without sending anything: where the
    /// branches would be, and why it would not work.
    async fn ask_remote(&self, rest: &[String]) -> Result<(Vec<Destination>, Option<EngineError>)> {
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
        // With `--quiet`, Git would not say where anything goes.
        args.extend(["--dry-run", "--no-verify", "--no-quiet"]);
        args.extend(rest[end..].iter().map(String::as_str));
        let output = self.execute(&args, None, &[], Network::Foreground).await?;
        let told = String::from_utf8_lossy(&output.stdout);
        let fails = (!output.status.success()).then(|| refusal(&failure(&output), &told));
        Ok((parse_push(&told), fails))
    }

    /// The same for a command of ours, which is known to be right. A refusal is
    /// the one that would come for real.
    pub async fn try_push(&self, words: &[String]) -> Result<Vec<Destination>> {
        match self.ask_remote(words).await? {
            (to, None) => Ok(to),
            (_, Some(refused)) => Err(refused),
        }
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

    /// What is known about the remote after a push. Without its name, the first
    /// remote that has the branch is taken.
    pub async fn after_push(
        &self,
        before: &Moment,
        remote: Option<&str>,
        to: &[Destination],
    ) -> Moment {
        let mut after = before.clone();
        let find = |name: &str| {
            let mut pointers = before.pointers.iter();
            pointers.find(|p| p.name == name).map(|p| p.commit.clone())
        };
        for sent in to.iter().flat_map(|there| &there.refs) {
            let Some(branch) = sent.branch() else {
                continue;
            };
            let commit = match find(&sent.from) {
                // Such as `HEAD` or the number of a commit.
                None if sent.how != How::Deleted => match self.resolve(&sent.from).await {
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
            if let Some(commit) = commit.filter(|_| sent.how != How::Deleted) {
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
