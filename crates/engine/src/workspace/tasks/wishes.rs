//! An agent wants to change something with Git. The user sees beforehand what
//! will happen, and decides.

use std::sync::atomic::Ordering;
use std::time::Duration;

use owo_git_domain::diff::fingerprint;
use owo_git_domain::git_command::{Effect, Operation, effect, only_git, written};
use owo_git_domain::rehearsal::{Rehearsal, Traces};
use owo_git_domain::task::{Permission, State, Step};
use tokio::sync::oneshot;

use super::super::{Workspace, lock};
use super::live::Live;
use crate::error::{EngineError, Result};
use crate::git::{Git, Wish};

/// Programs that run a command for an agent give up after two minutes. Then
/// the agent repeats the command, and waits for the same question.
const PATIENCE: Duration = Duration::from_secs(100);

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Verdict {
    Go {
        /// The user knows whether there are secrets in it.
        checked: bool,
    },
    /// The reason is for the agent.
    No(&'static str),
    /// The user has not decided yet.
    Wait,
}

impl Workspace {
    /// Asks the user about a command, unless they do not want to be asked.
    pub async fn git_wish(&self, token: &str, wish: Wish) -> Result<Verdict> {
        let live = self.tasks.of_token(token);
        let live = live.ok_or_else(|| EngineError::code("signed_out"))?;
        live.is_guarded.store(true, Ordering::Relaxed);
        let operation = match effect(&wish.args) {
            Effect::Looks => return Ok(Verdict::Go { checked: false }),
            Effect::Does(operation) => operation,
            Effect::Unknown => Operation::Other,
        };
        // Its question was left out, so this is the only one there will be.
        let owed = live.settle(&wish.args);
        let task = live.task();
        if task.permission == Permission::Plan {
            return Ok(Verdict::No(
                "This task only makes a plan. Nothing may be changed.",
            ));
        }
        if operation == Operation::Push && !task.push {
            return Ok(Verdict::No("The user does not allow pushing in this task."));
        }
        let folder = match &task.tree {
            Some(tree) => tree.folder.clone(),
            None => self.repo(&live.project())?.path.into(),
        };
        let git = Git::new(folder);
        // What an agent does elsewhere, such as in the folder of a test, is not
        // rehearsed. But nothing that was promised to be asked about is left out.
        let here = git.is_meant_by(&wish).await;
        // Secrets are a reason to ask even if the user does not want to be asked
        // about this kind of command.
        let secrets = if here {
            self.traces(&live.project(), &git, &wish).await
        } else {
            None
        };
        if owed || secrets.is_some() || (here && self.settings().rehearse.wants(operation)) {
            let ask = self.ask_about_wish(&live, &git, operation, &wish, secrets);
            let verdict = ask.await?;
            if !matches!(verdict, Verdict::Go { .. }) {
                return Ok(verdict);
            }
        }
        if here {
            git.keep_before(operation, &wish.args).await?;
        }
        Ok(Verdict::Go { checked: here })
    }

    async fn ask_about_wish(
        &self,
        live: &Live,
        git: &Git,
        operation: Operation,
        wish: &Wish,
        secrets: Option<Traces>,
    ) -> Result<Verdict> {
        let id = name_of(wish);
        // The same command again: the answer may have come in between.
        if let Some(allowed) = live.take_decision(&id) {
            return Ok(verdict(allowed));
        }
        let answer = match live.wait_again(&id) {
            Some(answer) => answer,
            None => {
                let rehearsal = git.rehearse_wish(wish).await?;
                let mut rehearsal = rehearsal.unwrap_or_else(|| Rehearsal {
                    unknown: Some("elsewhere".to_owned()),
                    ..Rehearsal::default()
                });
                rehearsal.secrets = secrets;
                live.ask_git(&id, operation, &written(&wish.args), rehearsal)?
            }
        };
        Ok(match tokio::time::timeout(PATIENCE, answer).await {
            Ok(Ok(allowed)) => {
                live.take_decision(&id);
                verdict(allowed)
            }
            // The task was stopped.
            Ok(Err(_)) => Verdict::No("The user stopped the task."),
            Err(_) => Verdict::Wait,
        })
    }

    /// The question about a rehearsal says more than the one about a command,
    /// so there is only that one. But a shell can find another `git` before
    /// ours. Until ours has been heard of, nothing is taken for granted.
    pub fn is_asked_later(&self, live: &Live, line: &str) -> bool {
        if !live.is_guarded.load(Ordering::Relaxed) {
            return false;
        }
        let Some(args) = only_git(line) else {
            return false;
        };
        let Effect::Does(operation) = effect(&args) else {
            return false;
        };
        let later = self.settings().rehearse.wants(operation);
        if later {
            live.owe(args);
        }
        later
    }
}

fn verdict(allowed: bool) -> Verdict {
    if allowed {
        Verdict::Go { checked: true }
    } else {
        Verdict::No("The user looked at the preview and said no. Do not try another way.")
    }
}

/// The same for the same command in the same place.
fn name_of(wish: &Wish) -> String {
    let words = wish.args.join("\0");
    let mut text = format!("{}\0{words}\0", wish.folder.display()).into_bytes();
    text.extend(&wish.input);
    fingerprint(&text)
}

impl Live {
    /// A question about these words was left out, because this program asks as
    /// soon as they arrive.
    fn owe(&self, args: Vec<String>) {
        lock(&self.owed).push(args);
    }

    fn settle(&self, args: &[String]) -> bool {
        let mut owed = lock(&self.owed);
        let at = owed.iter().position(|known| known == args);
        at.map(|at| owed.remove(at)).is_some()
    }

    fn ask_git(
        &self,
        id: &str,
        operation: Operation,
        command: &str,
        rehearsal: Rehearsal,
    ) -> Result<oneshot::Receiver<bool>> {
        let command = self.short(command);
        self.change(|task| {
            // Asked and answered before: this is another time.
            task.steps.push(Step::Git {
                id: id.to_owned(),
                operation,
                command,
                rehearsal: Box::new(rehearsal),
                allowed: None,
                unanswered: false,
            });
            task.state = State::Asking;
        })?;
        Ok(self.listen(id))
    }

    fn wait_again(&self, id: &str) -> Option<oneshot::Receiver<bool>> {
        let open = lock(&self.task)
            .steps
            .iter()
            .any(|step| matches!(step, Step::Git { id: known, allowed: None, .. } if known == id));
        open.then(|| self.listen(id))
    }
}
