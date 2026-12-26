//! Every push of the program. If it is cut off, the server is asked what has
//! arrived: nobody here can know.

use std::process::Output;
use std::sync::Arc;
use std::time::Duration;

use owo_git_domain::failure::was_answered;
use owo_git_domain::pushed::Sent;
use owo_git_domain::transfer::{Kind, Step};
use tokio::time::Instant;

use super::Git;
use super::run::{Network, failure};
use crate::error::{EngineError, Result};
use crate::transfer::{Handed, Transfer};

/// A server can take that long until it has worked through everything.
const ASKING: Duration = Duration::from_secs(30);
const PAUSE: Duration = Duration::from_secs(3);

enum Fate {
    Arrived,
    NotThere,
    Unknown,
}

impl Git {
    /// Carries out `git push` with these words. `None` if it was cut off, but
    /// the server has everything.
    pub(super) async fn deliver(&self, words: &[String]) -> Result<Option<Output>> {
        // Afterwards it matters how far it came, also if nobody watches.
        let watched = self.transfer.clone();
        let transfer = watched.clone();
        let transfer = transfer.unwrap_or_else(|| Arc::new(Transfer::new(Kind::Push)));
        let git = self.clone().reporting_to(&transfer);
        let alone = self.alone_on_push().await?;
        if watched.is_some() && self.runs_hook_before_push().await {
            git.tell(Step::Hook);
        }
        let mut args = vec!["push", "--progress"];
        args.extend(alone.iter().chain(words).map(String::as_str));
        let (error, output) = match git.execute(&args, None, &[], Network::Foreground).await {
            Ok(output) if output.status.success() => return Ok(Some(output)),
            Ok(output) => (failure(&output), Some(output)),
            Err(error) => (error, None),
        };
        let handed = transfer.handed();
        // A tag may point to an object that is already on the server. In that
        // case Git can send the ref without reporting any object progress.
        let ref_only = transfer.kind() == Kind::Tag;
        let nobody_knows = match (&output, error.code) {
            // The line broke. Git was heard to its end, so whatever it had not
            // handed over by then cannot be there.
            (Some(output), "git_network") => {
                (handed == Handed::All || (ref_only && handed == Handed::Nothing))
                    && !is_answered(output)
            }
            // We have ended it. Deleting sends nothing, and an agent can switch
            // the numbers off.
            (None, "git_timeout" | "transfer_stopped") => {
                let certain = watched.is_some() && !ref_only && !deletes(words);
                !certain || handed != Handed::Nothing
            }
            _ => false,
        };
        if !nobody_knows {
            return as_it_was(error, output);
        }
        transfer.at(Step::Asking);
        match self.fate_of(words, handed != Handed::Part).await {
            Fate::Arrived => {
                transfer.has_arrived();
                Ok(None)
            }
            Fate::NotThere => as_it_was(error, output),
            Fate::Unknown => Err(EngineError::code("push_unconfirmed")),
        }
    }

    /// Tries the same push once more without sending anything: if there is
    /// nothing left to do, it has arrived. As long as the server may still
    /// work on it, "no" is not the last word.
    async fn fate_of(&self, words: &[String], may_come: bool) -> Fate {
        let git = self.unwatched();
        let until = Instant::now() + ASKING;
        loop {
            let answer = tokio::time::timeout_at(until, git.try_push(words)).await;
            let Ok(answer) = answer else {
                return match may_come {
                    true => Fate::Unknown,
                    false => Fate::NotThere,
                };
            };
            match answer {
                Ok(to) if !to.iter().flat_map(|there| &there.refs).any(Sent::changes) => {
                    return Fate::Arrived;
                }
                // MATCHED: "error: unable to delete 'a': remote ref does not exist"
                Err(error)
                    if deletes(words) && error.detail.contains("remote ref does not exist") =>
                {
                    return Fate::Arrived;
                }
                // Something was missing at the end, so it cannot be there,
                // even if the server cannot be reached any more.
                _ if !may_come => return Fate::NotThere,
                _ => {}
            }
            if Instant::now() + PAUSE >= until {
                return Fate::Unknown;
            }
            tokio::time::sleep(PAUSE).await;
        }
    }

    /// Git was ended before it could write down where the branch is on the
    /// server now. Without that, the push would seem to be missing.
    pub(super) async fn catch_up(&self, remote: &str, branch: &str, first: bool) {
        let git = self.unwatched();
        let args = ["fetch", "--quiet", remote];
        let asking = git.run_network(&args, Network::Foreground);
        if !matches!(tokio::time::timeout(ASKING, asking).await, Ok(Ok(_))) || !first {
            return;
        }
        let upstream = format!("{remote}/{branch}");
        if let Err(error) = git.set_upstream(branch, Some(&upstream)).await {
            tracing::warn!(code = error.code, "the branch does not follow its new one");
        }
    }

    /// The same repository for questions in between.
    fn unwatched(&self) -> Git {
        Git {
            transfer: None,
            patience: None,
            ..self.clone()
        }
    }
}

/// What Git has said itself says more than its code.
fn as_it_was(error: EngineError, output: Option<Output>) -> Result<Option<Output>> {
    match output {
        Some(output) => Ok(Some(output)),
        None => Err(error),
    }
}

/// An agent can ask for the table in the other form.
fn is_answered(output: &Output) -> bool {
    let tables = [&output.stderr, &output.stdout];
    let mut tables = tables
        .map(|table| String::from_utf8_lossy(table))
        .into_iter();
    tables.any(|table| was_answered(&table))
}

fn deletes(words: &[String]) -> bool {
    words.iter().any(|word| word == "--delete")
}
