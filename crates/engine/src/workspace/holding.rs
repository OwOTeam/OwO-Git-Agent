//! Lines with Git in the terminal of an agent outside, held until the user has
//! decided (ADR-0072): in which projects the user wants that, and what becomes
//! of a line. The switch for the hook itself is in `hooks.rs`.
//!
//! Every program of the user can send a line. That only makes a question
//! appear: the answer goes back to whoever asked, and nothing runs here.

use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};

use owo_git_domain::board::Agent;
use owo_git_domain::git_command::{Change, shown};
use owo_git_domain::hold::{Held, Verdict};
use owo_git_domain::model::RepoEntry;
use owo_git_domain::requests::HELD;
use owo_git_domain::time::rfc3339;
use owo_git_domain::visits::Visitor;
use serde::Serialize;

use super::consents::Consents;
use super::proposals::{Hand, Proposal, Step};
use super::requests::{Question, Settled};
use super::{Workspace, lock};
use crate::error::{EngineError, Result};
use crate::git::{About, Git, Wish};
use crate::hold::{self, Answer, Gate, Seen, changes, folder};
use crate::store::Home;

/// For the agent.
const TOO_MANY: &str = "Nothing was done. Too many commands wait for the user already. \
    Wait until they have decided about those, and try again.";

pub(super) struct Holding {
    pub consents: Consents,
    /// Seconds until silence is a "no". Only tests have less.
    limit: u64,
    gate: Mutex<Opening>,
}

#[derive(Default)]
struct Opening {
    /// Set while the service runs.
    port: Option<u16>,
    gate: Option<Gate>,
}

/// A line that ran without a question.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct MissedView {
    pub at: String,
    /// For saying which ones the user has seen. Seconds since 1970.
    pub seconds: i64,
    pub agent: Agent,
    pub project: String,
    pub project_name: String,
    pub operations: Vec<owo_git_domain::git_command::Operation>,
}

/// The commands of a line that are about one folder of a project.
struct Lot {
    repo: RepoEntry,
    git: Git,
    steps: Vec<Step>,
    /// Something in the line is about another one.
    others: bool,
}

impl Holding {
    pub fn open(home: &Home) -> Result<Self> {
        Ok(Holding {
            consents: Consents::open(home, hold::HELD)?,
            limit: HELD,
            gate: Mutex::default(),
        })
    }
}

impl Workspace {
    /// The user wants to be asked before agents outside change something with
    /// Git in a project, or not any more. A work tree has no switch of its own.
    pub fn hold(&self, id: &str, on: bool) -> Result<()> {
        self.set_held(&self.project(id)?.id, on)
    }

    pub(super) fn set_held(&self, id: &str, on: bool) -> Result<()> {
        self.holding.consents.set(id, on)?;
        self.open_gate_if_wanted()
    }

    pub fn is_held(&self, id: &str) -> bool {
        self.holding.consents.has(id)
    }

    /// The service can be asked on this port from now on.
    pub fn open_gate(&self, port: u16) -> Result<()> {
        self.holding.consents.keep_only(&self.repos())?;
        lock(&self.holding.gate).port = Some(port);
        self.open_gate_if_wanted()
    }

    /// The service ends.
    pub fn close_gate(&self) {
        let mut opening = lock(&self.holding.gate);
        opening.port = None;
        if let Some(gate) = opening.gate.take() {
            gate.close(&self.home);
        }
    }

    fn open_gate_if_wanted(&self) -> Result<()> {
        // Two switches at once: whoever comes last here decides.
        let mut opening = lock(&self.holding.gate);
        let is_wanted = !self.holding.consents.is_empty();
        match (opening.port, &opening.gate) {
            (Some(port), None) if is_wanted => {
                opening.gate = Some(Gate::open(&self.home, port)?);
            }
            (_, Some(gate)) if !is_wanted => {
                gate.close(&self.home);
                opening.gate = None;
            }
            _ => {}
        }
        Ok(())
    }

    /// Waits for the user. An error means that something here did not work, and
    /// then the line runs. Nothing of it gets into the log.
    pub async fn hold_line(self: &Arc<Self>, key: &str, held: Held) -> Result<Answer> {
        let gate = lock(&self.holding.gate).gate.clone();
        let gate = gate.filter(|gate| gate.accepts(key));
        let gate = gate.ok_or_else(|| EngineError::code("signed_out"))?;
        let verdict = self.verdict_on(held).await?;
        let proof = gate.answer;
        Ok(Answer { verdict, proof })
    }

    async fn verdict_on(self: &Arc<Self>, held: Held) -> Result<Verdict> {
        let line = shown(&held.line);
        let start = PathBuf::from(&held.folder);
        let visitor = Visitor::new(&held.who.talk, named(held.who.agent), "");
        // It asks Git about short names, and waits for that.
        let found = tokio::task::spawn_blocking(move || changes(&held)).await;
        let (changes, is_plain) = found.map_err(|_| EngineError::code("cancelled"))?;
        let Some(lot) = self.lot_of(&start, changes).await else {
            return Ok(Verdict::Free);
        };
        let proposal = Proposal::of(lot.git, lot.steps);
        let question = Question {
            visitor: &visitor,
            repo: &lot.repo,
            proposal: &proposal,
            hand: Hand::Agent,
            line: Some(line),
            others: lot.others || !is_plain,
            limit: self.holding.limit,
        };
        match self.settle(&question).await {
            Ok(Settled::No(reason)) => Ok(Verdict::No { reason }),
            Ok(Settled::Ready | Settled::Ended { .. }) => Ok(Verdict::Go),
            Err(error) if error.code == "too_many_requests" => Ok(Verdict::No {
                reason: TOO_MANY.to_owned(),
            }),
            Err(error) => Err(error),
        }
    }

    /// `None` if nothing in the line is about a project that is held.
    async fn lot_of(&self, start: &Path, changes: Vec<Change>) -> Option<Lot> {
        let mut lot: Option<Lot> = None;
        for Change { command, operation } in changes {
            // It would fail there, unless something else in the line makes it.
            let (mut place, mut certain) = (folder(start, &command), command.certain);
            if !place.is_dir() {
                (place, certain) = (start.to_path_buf(), false);
            }
            let wish = Wish {
                args: command.args,
                folder: place,
                input: command.input.unwrap_or_default().into_bytes(),
                editor: false,
            };
            let Some((repo, git)) = self.held_project(&wish).await else {
                continue;
            };
            let operation = git.operation_of(&wish.args, operation).await;
            let step = Step {
                operation,
                wish,
                certain,
            };
            match &mut lot {
                None => {
                    lot = Some(Lot {
                        repo,
                        git,
                        steps: vec![step],
                        others: false,
                    });
                }
                Some(lot) if lot.git.path() == git.path() => lot.steps.push(step),
                Some(lot) => lot.others = true,
            }
        }
        lot
    }

    /// The project a command is about, and the folder of it.
    async fn held_project(&self, wish: &Wish) -> Option<(RepoEntry, Git)> {
        let repos = self.repos().into_iter();
        for repo in repos.filter(|repo| self.is_held(&repo.id)) {
            let git = Git::new(&repo.path);
            match git.about(wish).await {
                // Its storage alone: nobody can show that, so it is asked about.
                About::Here(_) | About::Storage => return Some((repo, git)),
                About::Beside(other) => return Some((repo, other)),
                About::Elsewhere => {}
            }
        }
        None
    }

    /// Nobody waits ten minutes for a test.
    #[must_use]
    pub fn with_hold_limit(mut self, seconds: u64) -> Self {
        self.holding.limit = seconds;
        self
    }

    /// Whether an agent stands still until the user has decided.
    pub fn holds_a_line(&self) -> bool {
        self.requests.holds_a_line()
    }

    /// What ran without a question, the latest first.
    pub fn missed_lines(&self) -> Vec<MissedView> {
        let repos = self.repos();
        let missed = hold::missed(&self.home).into_iter().filter_map(|missed| {
            // Of a project that was removed from the list, nobody wants to hear.
            let repo = repos.iter().find(|repo| repo.id == missed.project)?;
            Some(MissedView {
                at: rfc3339(missed.at),
                seconds: missed.at,
                agent: missed.agent,
                project: missed.project,
                project_name: repo.name.clone(),
                operations: missed.operations,
            })
        });
        missed.collect()
    }

    pub fn forget_missed(&self, seen: Seen) -> Result<()> {
        hold::forget(&self.home, seen)
    }
}

/// As the two call themselves elsewhere, see `domain/visits.rs`.
fn named(agent: Agent) -> &'static str {
    match agent {
        Agent::Claude => "claude-code",
        Agent::Codex => "codex-mcp-client",
    }
}
