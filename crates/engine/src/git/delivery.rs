//! Every push of the program. If it is cut off, the server is asked what has
//! arrived: nobody here can know.

use std::process::Output;
use std::sync::Arc;
use std::time::Duration;

use owo_git_domain::pushed::Sent;
use owo_git_domain::transfer::{Kind, Step};
use tokio::time::Instant;

use super::Git;
use super::run::Network;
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
        let mut args = vec!["push", "--progress"];
        args.extend(alone.iter().chain(words).map(String::as_str));
        let error = match git.execute(&args, None, &[], Network::Foreground).await {
            Ok(output) => return Ok(Some(output)),
            Err(error) => error,
        };
        let handed = transfer.handed();
        let cut_off = match error.code {
            "git_timeout" | "transfer_stopped" => true,
            // The connection was lost under way, not refused at the start.
            "git_network" => handed != Handed::Nothing,
            _ => false,
        };
        if !cut_off {
            return Err(error);
        }
        // Deleting sends nothing, and an agent can switch the numbers off.
        let certain = watched.is_some() && !deletes(words);
        if certain && handed == Handed::Nothing {
            return Err(error);
        }
        transfer.at(Step::Asking);
        match self.fate_of(words, handed != Handed::Part).await {
            Fate::Arrived => {
                transfer.has_arrived();
                Ok(None)
            }
            Fate::NotThere => Err(error),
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
            let Ok(answer) = tokio::time::timeout_at(until, git.try_push(words)).await else {
                return Fate::Unknown;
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

fn deletes(words: &[String]) -> bool {
    words.iter().any(|word| word == "--delete")
}
