//! Lines with Git in the terminal of an agent outside, held until the user has
//! decided (ADR-0072): in which projects the user wants that, and what becomes
//! of a line. The switch for the hook itself is in `hooks.rs`.
//!
//! Every program of the user can send a line. That only makes a question
//! appear: the answer goes back to whoever asked, and nothing runs here.
//!
//! The service is there, so a doubt means that the user is asked. Only what is
//! certainly about something else runs without that.

use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};

use owo_git_domain::board::Agent;
use owo_git_domain::git_command::{Change, InLine, Operation, shown};
use owo_git_domain::hold::{Held, Verdict};
use owo_git_domain::model::RepoEntry;
use owo_git_domain::plan::period_name;
use owo_git_domain::requests::HELD;
use owo_git_domain::time::rfc3339;
use owo_git_domain::visits::Visitor;
use serde::Serialize;

use super::consents::Consents;
use super::plans::PROGRAMS;
use super::proposals::{Hand, Proposal, Step};
use super::requests::{CLOSING, Deadline, Question, Settled};
use super::{Workspace, lock};
use crate::error::{EngineError, Result};
use crate::git::{About, Git, Wish};
use crate::hold::{
    self, Answer, Gate, Proof, ReserveGates, Seen, Spot, around, changes, folder, spot,
};
use crate::store::Home;
use crate::true_path::true_path;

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
    reserves: ReserveGates,
}

/// A line that ran without a question.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct MissedView {
    pub at: String,
    /// For saying which ones the user has seen. Seconds since 1970.
    pub seconds: i64,
    pub agent: Agent,
    /// `None` if nobody knows where it ran.
    pub project: Option<String>,
    pub project_name: Option<String>,
    pub operations: Vec<Operation>,
    /// The list was full then, so this stands for all that came after it.
    pub full: bool,
}

/// The commands of a line that are about one folder of a project.
struct Lot {
    repo: RepoEntry,
    git: Git,
    steps: Vec<Step>,
}

/// What a line is about.
#[derive(Default)]
struct Lots {
    held: Vec<Lot>,
    /// Something is certainly about nothing that is held.
    others: bool,
    /// Commands of which only the shell knows where they run.
    lost: Vec<Operation>,
    /// One is taken for a command where the agent is, which is only a guess.
    guessed: bool,
}

/// This folder of a project in which the user wants to be asked. `None` if a
/// command is about something else.
type Aim = Option<(RepoEntry, Git)>;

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
        ReserveGates::clear(&self.home);
        lock(&self.holding.gate).port = Some(port);
        self.refresh_reserve_gate();
        self.open_gate_if_wanted()
    }

    /// The service ends.
    pub fn close_gate(&self) {
        let mut opening = lock(&self.holding.gate);
        opening.port = None;
        opening.reserves.close(&self.home);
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

    /// Independent of the projects in which the user wants Git previews.
    pub(super) fn refresh_reserve_gate(&self) {
        let mut opening = lock(&self.holding.gate);
        let Some(port) = opening.port else {
            return;
        };
        // A connected caller can launch a target that has no hook of its own.
        let mut wanted = Vec::new();
        for program in PROGRAMS {
            if let Some(hit) = self.reserve_stop(program) {
                wanted.push((program, hit.expires_at));
            }
        }
        if !wanted.is_empty()
            && ![Agent::Claude, Agent::Codex]
                .into_iter()
                .any(|agent| self.hold_connected(agent))
        {
            wanted.clear();
        }
        if opening.reserves.publish(&self.home, port, &wanted).is_err() {
            tracing::warn!("reserve gate unavailable");
        }
    }

    /// For Git, the first word before the command arrives. For a reserve,
    /// check again and say everything here, without ever asking for the line.
    pub fn prove(&self, key: &str) -> Result<Proof> {
        if let Some(proof) = self.git_greeting(key) {
            return Ok(Proof {
                proof,
                reason: None,
            });
        }
        let reserve = lock(&self.holding.gate).reserves.answer(key);
        if let Some((agent, proof)) = reserve {
            let reason = self.reserve_stop(agent).map(|hit| {
                let name = agent.name();
                let period = period_name(Some(hit.minutes));
                let reset = rfc3339(hit.resets_at);
                tracing::info!(?agent, %period, "stopped at reserve");
                format!(
                    "The user reserved {}% of the {name} {period} quota. {}% remains. \
                     It resets at {reset}. Stop at a complete step, save your work, commit \
                     if authorized and tell the user what you completed. Do not switch tools, \
                     models, subagents or providers to get around this. Wait for the reset \
                     or for the user to allow more in OwO! Git Agent.",
                    hit.keep, hit.left
                )
            });
            return Ok(Proof { proof, reason });
        }
        let proof = self.gate_of(key)?.answer;
        Ok(Proof {
            proof,
            reason: None,
        })
    }

    /// Waits for the user. Only a wrong key is an error: whatever else does not
    /// work here, the line does not run without an answer.
    pub async fn hold_line(self: &Arc<Self>, key: &str, held: Held) -> Result<Answer> {
        let proof = self.gate_of(key)?.answer;
        let verdict = self.verdict_on(held).await;
        Ok(Answer { verdict, proof })
    }

    fn gate_of(&self, key: &str) -> Result<Gate> {
        let gate = lock(&self.holding.gate).gate.clone();
        let gate = gate.filter(|gate| gate.accepts(key));
        gate.ok_or_else(|| EngineError::code("signed_out"))
    }

    async fn verdict_on(self: &Arc<Self>, held: Held) -> Verdict {
        let (line, agent) = (shown(&held.line), held.who.agent);
        let start = PathBuf::from(&held.folder);
        let visitor = Visitor::new(&held.who.talk, named(agent), "");
        let unread = Held::unread(held.who.clone(), held.folder.clone(), &held.line);
        // It asks Git about short names, and waits for that.
        let found = tokio::task::spawn_blocking(move || changes(&held)).await;
        // It has crashed over the line, so nobody knows what is in there.
        let (changes, is_plain) = found.unwrap_or_else(|_| (changes(&unread).0, false));
        let lots = self.lots_of(&start, changes).await;
        if lots.held.is_empty() {
            if !lots.lost.is_empty() {
                hold::note_lost(&self.home, agent, lots.lost);
            }
            return Verdict::Free;
        }
        let is_lost = lots.guessed || !lots.lost.is_empty();
        let is_whole = is_plain && !lots.others && !is_lost;
        let parts = lots.held.into_iter();
        let parts: Vec<(RepoEntry, Proposal)> = parts
            .map(|lot| (lot.repo, Proposal::of(lot.git, lot.steps)))
            .collect();
        let question = Question {
            visitor: &visitor,
            parts: &parts,
            hand: Hand::Agent,
            line: Some(line),
            others: lots.others || !is_plain,
            lost: is_lost,
            ends: Deadline::after(self.holding.limit),
        };
        match self.settle(&question).await {
            Ok(Settled::No(reason)) => Verdict::No { reason },
            Ok(Settled::Ready | Settled::Ended { .. }) if is_whole => Verdict::Go,
            Ok(Settled::Ready | Settled::Ended { .. }) => Verdict::Partly,
            Err(error) => Verdict::No {
                reason: match error.code {
                    "too_many_requests" => TOO_MANY.to_owned(),
                    "cancelled" => CLOSING.to_owned(),
                    code => format!(
                        "Nothing was done, because the user could not be asked: {code}. Tell them."
                    ),
                },
            },
        }
    }

    async fn lots_of(&self, start: &Path, changes: Vec<Change>) -> Lots {
        let repos = self.repos().into_iter();
        let repos: Vec<RepoEntry> = repos.filter(|repo| self.is_held(&repo.id)).collect();
        let mut lots = Lots::default();
        for Change { command, operation } in changes {
            let spot = spot(start, &command);
            // If nobody knows the place, it can be where the agent is.
            let is_unsure = matches!(spot, Spot::Missing | Spot::Unknown);
            let place = match is_unsure {
                true => start.to_path_buf(),
                false => folder(start, &command),
            };
            if matches!(spot, Spot::Unknown) {
                lots.lost.push(operation);
            }
            let InLine { args, input, .. } = command;
            let wish = Wish {
                args,
                folder: place,
                input: input.unwrap_or_default().into_bytes(),
                editor: false,
            };
            let aim = match is_unsure {
                true => around(start).project(&repos),
                false => aim_of(&spot, &repos, &wish).await,
            };
            let Some((repo, git)) = aim else {
                lots.others |= !matches!(spot, Spot::Unknown);
                continue;
            };
            lots.guessed |= is_unsure;
            let step = Step {
                operation: git.operation_of(&wish.args, operation).await,
                wish,
                certain: command.certain && !is_unsure,
            };
            let is_same =
                |lot: &&mut Lot| true_path(lot.git.path()).ok() == true_path(git.path()).ok();
            match lots.held.iter_mut().find(is_same) {
                Some(lot) => lot.steps.push(step),
                None => lots.held.push(Lot {
                    repo,
                    git,
                    steps: vec![step],
                }),
            }
        }
        lots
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
            let name = match &missed.project {
                Some(id) => Some(repos.iter().find(|repo| repo.id == *id)?.name.clone()),
                None => None,
            };
            Some(MissedView {
                at: rfc3339(missed.at),
                seconds: missed.at,
                agent: missed.agent,
                project: missed.project,
                project_name: name,
                operations: missed.operations,
                full: missed.full,
            })
        });
        missed.collect()
    }

    pub fn forget_missed(&self, seen: Seen) -> Result<()> {
        hold::forget(&self.home, seen)
    }
}

/// Asks Git, which knows more than its files say. If it does not answer, they
/// decide.
async fn aim_of(spot: &Spot, held: &[RepoEntry], wish: &Wish) -> Aim {
    let mut is_known = true;
    for repo in held {
        let git = Git::new(&repo.path);
        match git.about(wish).await {
            // Its storage alone: nobody can show that, so it is asked about.
            About::Here(_) | About::Storage => return Some((repo.clone(), git)),
            About::Beside(other) => return Some((repo.clone(), other)),
            About::Elsewhere => {}
            About::Unknown => is_known = false,
        }
    }
    match is_known {
        true => None,
        false => spot.project(held),
    }
}

/// As the two call themselves elsewhere, see `domain/visits.rs`.
fn named(agent: Agent) -> &'static str {
    match agent {
        Agent::Claude => "claude-code",
        Agent::Codex => "codex-mcp-client",
    }
}
