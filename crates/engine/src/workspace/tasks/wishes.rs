//! An agent wants to change something with Git. The user sees beforehand what
//! will happen, and decides.

use std::borrow::Cow;
use std::slice::from_ref;
use std::sync::atomic::Ordering;
use std::time::Duration;

use owo_git_domain::diff::fingerprint;
use owo_git_domain::git_command::{Effect, Operation, effect, only_git, written};
use owo_git_domain::proposal::IN_GIT_FOLDER;
use owo_git_domain::rehearsal::{Rehearsal, Traces};
use owo_git_domain::task::{Permission, State, Step};
use owo_git_domain::trial::{can_be_tried, only_adds};
use tokio::sync::oneshot;
use tokio::time::Instant;

use super::super::{Workspace, lock};
use super::live::{Basis, Live};
use crate::error::{EngineError, Result};
use crate::git::{About, Git, ONLY_IN_A_FOLDER, Reach, Wish};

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
    No(Cow<'static, str>),
    /// The user has not decided yet.
    Wait,
}

impl Workspace {
    /// Asks the user about a command, unless they do not want to be asked.
    pub async fn git_wish(&self, token: &str, wish: Wish) -> Result<Verdict> {
        let (live, connection) = self.git_access(token)?;
        let stop = live.in_round(&connection, |stop| {
            live.is_guarded.store(true, Ordering::Release);
            stop.clone()
        })?;
        tokio::select! {
            biased;
            () = stop.cancelled()=>Err(EngineError::code("signed_out")),
            result = self.current_wish(&live, &connection, wish)=>result,
        }
    }

    async fn current_wish(&self, live: &Live, connection: &str, wish: Wish) -> Result<Verdict> {
        let operation = match effect(&wish.args) {
            Effect::Looks => return Ok(Verdict::Go { checked: false }),
            Effect::Does(operation) => operation,
            Effect::Unknown => Operation::Other,
        };
        // Its question was left out, so this is the only one there will be.
        let owed = live.in_round(connection, |_| live.settle(&wish.args))?;
        let task = live.task();
        if task.permission == Permission::Plan {
            return Ok(no("This task only makes a plan. Nothing may be changed."));
        }
        if operation == Operation::Push && !task.push {
            return Ok(no("The user does not allow pushing in this task."));
        }
        let folder = match &task.tree {
            Some(tree) => tree.folder.clone(),
            None => self.repo(&live.project())?.path.into(),
        };
        let mut git = Git::new(folder);
        let mut shown = wish.args.clone();
        // The project can be open in more than one folder, and what is not
        // committed in the others is not in a backup either.
        match git.about(&wish).await {
            About::Beside(other) => {
                git = other;
                let place = wish.folder.to_string_lossy().into_owned();
                shown.splice(0..0, ["-C".to_owned(), place]);
            }
            About::Storage => return Ok(no(ONLY_IN_A_FOLDER)),
            About::Here(_) | About::Elsewhere | About::Unknown => {}
        }
        let inside = git.folder_of(&wish).await;
        // What an agent does elsewhere, such as in the folder of a test, is not
        // rehearsed. But nothing that was promised to be asked about is left out.
        let here = inside.is_some();
        let folder = inside.as_ref().unwrap_or(&wish.folder);
        if git.reach(folder, &wish.args).await? == Reach::GitFolder {
            return Ok(no(IN_GIT_FOLDER));
        }
        let operation = git.operation_of(&wish.args, operation).await;
        // Secrets are a reason to ask even if the user does not want to be asked
        // about this kind of command.
        let secrets = if here {
            self.traces(&live.project(), &git, from_ref(&wish)).await
        } else {
            None
        };
        let wanted = here && self.settings().rehearse.wants(operation);
        let asks = owed || secrets.is_some() || wanted;
        // What nobody can try out is asked about even if nobody wants to see it.
        // After a failure, the question fails in the same way and says why.
        if asks || (here && !git.passes_unseen(&wish).await.unwrap_or(false)) {
            let line = written(&shown);
            let ask = self.ask_about_wish(
                live,
                connection,
                &git,
                operation,
                (&wish, &line),
                (here, secrets),
            );
            match ask.await {
                Ok(Verdict::Go { .. }) => {}
                Err(error) => return refused(error),
                other => return other,
            }
        }
        if here {
            // Somebody may have gone on working since the question, also in a
            // folder that `basis` does not know.
            if let Err(error) = git.spares_apart(&wish).await {
                return refused(error);
            }
            git.keep_before(operation, &wish.words()).await?;
        }
        Ok(Verdict::Go { checked: here })
    }

    async fn ask_about_wish(
        &self,
        live: &Live,
        connection: &str,
        git: &Git,
        operation: Operation,
        (wish, line): (&Wish, &str),
        (here, secrets): (bool, Option<Traces>),
    ) -> Result<Verdict> {
        let id = name_of(wish);
        let until = Instant::now() + PATIENCE;
        let project = live.project();
        // What the user agrees to: the command, and what it does.
        let look = async |secrets: Option<Traces>| -> Result<Basis> {
            let state = match here {
                true => git.basis(operation, &wish.args).await?,
                false => String::new(),
            };
            Ok((state, secrets))
        };
        let mut known = Some(secrets);
        loop {
            // The same command again: the answer may have come in between.
            let decided = match live.in_round(connection, |_| live.take_decision(&id))? {
                Some(allowed) => Some(allowed),
                None => {
                    let answer = match live.in_round(connection, |_| live.wait_again(&id))? {
                        Some(answer) => answer,
                        None => {
                            let secrets = match known.take() {
                                Some(secrets) => secrets,
                                None => self.traces(&project, git, from_ref(wish)).await,
                            };
                            let basis = look(secrets.clone()).await?;
                            let rehearsal = git.rehearse_wish(wish).await?;
                            let mut rehearsal = rehearsal.unwrap_or_else(|| Rehearsal {
                                unknown: Some("elsewhere".to_owned()),
                                ..Rehearsal::default()
                            });
                            rehearsal.secrets = secrets;
                            live.in_round(connection, |_| {
                                lock(&live.shown).insert(id.clone(), basis);
                                live.ask_git(&id, operation, line, rehearsal.revealed())
                            })??
                        }
                    };
                    match tokio::time::timeout_at(until, answer).await {
                        Ok(Ok(allowed)) => {
                            live.in_round(connection, |_| live.take_decision(&id))?;
                            Some(allowed)
                        }
                        // The task was stopped.
                        Ok(Err(_)) => return Ok(no("The user stopped the task.")),
                        Err(_) => None,
                    }
                }
            };
            let Some(allowed) = decided else {
                return Ok(Verdict::Wait);
            };
            let shown = live.in_round(connection, |_| lock(&live.shown).remove(&id))?;
            if !allowed {
                return Ok(verdict(false));
            }
            let secrets = match here {
                true => self.traces(&project, git, from_ref(wish)).await,
                false => None,
            };
            if !here || shown == Some(look(secrets).await?) {
                return Ok(verdict(true));
            }
            // Something else happened meanwhile, and the command would do
            // something else now. So it is another question.
        }
    }

    /// The question about a rehearsal says more than the one about a command,
    /// so there is only that one. But a shell can find another `git` before
    /// ours. Until ours has been heard of, nothing is taken for granted.
    pub fn is_asked_later(&self, live: &Live, line: &str) -> bool {
        if !live.is_guarded.load(Ordering::Acquire) {
            return false;
        }
        let Some(args) = only_git(line) else {
            return false;
        };
        let Effect::Does(operation) = effect(&args) else {
            return false;
        };
        let later =
            self.settings().rehearse.wants(operation) || !(can_be_tried(&args) || only_adds(&args));
        if later {
            live.owe(args);
        }
        later
    }
}

fn no(why: &'static str) -> Verdict {
    Verdict::No(Cow::Borrowed(why))
}

/// To keep something is an answer for the agent. Everything else is an error.
fn refused(error: EngineError) -> Result<Verdict> {
    let why = error.what_is_kept().ok_or(error)?;
    Ok(Verdict::No(why.into()))
}

fn verdict(allowed: bool) -> Verdict {
    if allowed {
        Verdict::Go { checked: true }
    } else {
        no("The user looked at the preview and said no. Do not try another way.")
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
