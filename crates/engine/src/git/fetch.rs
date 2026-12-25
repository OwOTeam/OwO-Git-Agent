//! Gets new commits from the remotes.

use std::collections::HashMap;
use std::process::Output;

use owo_git_domain::address::github_repository;
use owo_git_domain::failure::classify;
use owo_git_domain::remote::Remote;

use super::Git;
use super::run::Network;
use crate::error::{EngineError, Result};
use crate::transfer::Peer;

impl Git {
    /// Gets new commits from every remote. Local branches and files stay as
    /// they are.
    ///
    /// One after the other, because `git fetch --all` does not say how far it
    /// is. If one fails, the others are still asked.
    pub async fn fetch(&self, background: bool) -> Result<()> {
        let network = if background {
            Network::Background
        } else {
            Network::Foreground
        };
        let remotes = self.remotes_to_fetch().await?;
        let count = remotes.len();
        let mut failed: Option<EngineError> = None;
        for (at, remote) in remotes.iter().enumerate() {
            if let Some(transfer) = &self.transfer {
                transfer.meets(Peer {
                    name: remote.name.clone(),
                    github: github_repository(&remote.url).is_some(),
                    number: at + 1,
                    count,
                });
            }
            let Err(mut error) = self.fetch_from(&remote.name, at > 0, network).await else {
                continue;
            };
            if error.code == "transfer_stopped" {
                return Err(error);
            }
            // The user may be waiting for the remote, and the next try comes
            // soon.
            let gives_up = background && error.code == "git_timeout";
            if count > 1 {
                let name = &remote.name;
                // As Git itself says it.
                error.detail += &format!("\nerror: could not fetch {name}");
            }
            match &mut failed {
                Some(first) => first.detail += &format!("\n{}", error.detail),
                None => failed = Some(error),
            }
            if gives_up {
                break;
            }
        }
        failed.map_or(Ok(()), Err)
    }

    async fn fetch_from(&self, remote: &str, more: bool, network: Network) -> Result<()> {
        let mut args = Vec::new();
        if network == Network::Foreground {
            // Git says nothing about less than a hundred objects, however
            // large they are, unless they stay together as they came.
            args.extend(["-c", "fetch.unpackLimit=1"]);
        }
        args.extend(["fetch", "--progress"]);
        if more {
            args.push("--append");
        }
        args.push(remote);
        let output = self.execute(&args, None, &[], network).await?;
        match output.status.success() {
            true => Ok(()),
            false => Err(not_fetched(&output)),
        }
    }

    /// The user can leave remotes out, and `git fetch --all` heeds that.
    async fn remotes_to_fetch(&self) -> Result<Vec<Remote>> {
        let pattern = r"^remote\..*\.(skipfetchall|skipdefaultupdate)$";
        let args = ["config", "-z", "--type=bool", "--get-regexp", pattern];
        // Git answers "no" with an error when nothing matches.
        let output = self.execute(&args, None, &[], Network::None).await?;
        let text = String::from_utf8_lossy(&output.stdout);
        let mut skipped = HashMap::new();
        for entry in text.split('\0') {
            if let Some((key, value)) = entry.split_once('\n')
                && let Some((name, _)) = key.rsplit_once('.')
            {
                // Both names mean the same. The last word counts.
                skipped.insert(name.to_owned(), value == "true");
            }
        }
        let mut remotes = self.remotes().await?;
        remotes.retain(|remote| {
            let key = format!("remote.{}", remote.name);
            !skipped.get(&key).copied().unwrap_or(false)
        });
        Ok(remotes)
    }
}

/// The table of branches says `[rejected]`, too, and that would look like a
/// push that was refused.
fn not_fetched(output: &Output) -> EngineError {
    let told = String::from_utf8_lossy(&output.stderr);
    let in_table = |line: &&str| line.starts_with(' ') || line.starts_with("From ");
    let reason: Vec<&str> = told.lines().filter(|line| !in_table(line)).collect();
    EngineError::new(classify(&reason.join("\n")), told.trim())
}
