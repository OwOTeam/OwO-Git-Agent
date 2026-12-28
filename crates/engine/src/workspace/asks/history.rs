//! One short critical section for starting, stopping, and deleting. No
//! process is started before its private record has been replaced on disk.
mod files;
#[cfg(test)]
mod tests;

use std::path::PathBuf;

use owo_git_domain::board::Agent;
use owo_git_domain::redact::hidden;
use owo_git_domain::time::{rfc3339, seconds};
use owo_git_domain::usage::{Paid, Tokens};
use serde::{Deserialize, Serialize};
use tokio_util::sync::CancellationToken;

use super::{Asker, Deadline, PayerView, Workspace, lock};
use crate::agents::{TurnState, Used};
use crate::error::{EngineError, Result};
use crate::ledger::now;
use crate::store::Home;
use crate::workspace::relay::Projects;

const HOUR: i64 = 3600;
const LIMIT: usize = 10;

#[derive(Default, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct History {
    asks: Vec<Ask>,
    // Clearing the text must not buy another ten questions.
    starts: Vec<i64>,
}

#[derive(Serialize)]
pub struct AsksView {
    pub asks: Vec<Ask>,
    pub left_this_hour: usize,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum State {
    Running,
    Done,
    Stopped,
    Failed,
}

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Ask {
    pub id: String,
    pub asker: Asker,
    pub agent: Agent,
    pub talk: String,
    pub title: String,
    pub question: String,
    #[serde(default)]
    pub talk_tokens: Option<u64>,
    pub answer: Option<String>,
    pub state: State,
    pub error: Option<String>,
    pub tokens: Option<Tokens>,
    pub payer: PayerView,
    pub cost: Option<u64>,
    pub started_at: String,
    pub ended_at: Option<String>,
}

impl History {
    fn room(&self) -> Result<()> {
        if self.starts.len() >= LIMIT
            && let Some(first) = self.starts.iter().min()
        {
            return Err(EngineError::new("ask_too_many", rfc3339(first + HOUR)));
        }
        Ok(())
    }

    fn view(self) -> AsksView {
        AsksView {
            asks: self.asks,
            left_this_hour: LIMIT.saturating_sub(self.starts.len()),
        }
    }
}

pub(in crate::workspace) fn recover(home: &Home, registry: &Projects) -> Result<()> {
    let dir = home.data.join("asks");
    if !dir.try_exists()? {
        return Ok(());
    }
    for entry in std::fs::read_dir(dir)? {
        let entry = entry?;
        let path = entry.path();
        let Some(ext) = path.extension().and_then(|ext| ext.to_str()) else {
            continue;
        };
        let damaged = ext.strip_prefix("damaged-").is_some_and(project_id);
        if (!matches!(ext, "json" | "blocked") && !damaged) || !entry.file_type()?.is_file() {
            continue;
        }
        let Some(id) = path.file_stem().and_then(|id| id.to_str()) else {
            continue;
        };
        if !project_id(id) {
            continue;
        }
        if registry.get(id).is_err() {
            if let Err(error) = std::fs::remove_file(&path) {
                tracing::warn!(kind = ?error.kind(), "could not remove question history");
            }
        } else if ext == "json"
            && let Err(error) = files::recover_one(&path)
        {
            tracing::warn!(code = error.code, "could not recover question history");
        }
    }
    Ok(())
}

fn project_id(id: &str) -> bool {
    id.len() == 16 && id.bytes().all(|byte| byte.is_ascii_hexdigit())
}

impl History {
    fn stop_interrupted(&mut self) {
        for one in &mut self.asks {
            if one.state == State::Running {
                one.state = State::Stopped;
                one.ended_at = Some(rfc3339(now()));
                one.error = Some("ask_stopped".into());
            }
        }
    }
}

pub(in crate::workspace) struct Active {
    id: String,
    agent: Agent,
    talk: String,
    stop: CancellationToken,
}

/// Owned by the MCP future. Dropping the connection finalizes partial usage
/// and releases both slots, even if nobody is left to receive the answer.
pub(super) struct Running<'a> {
    workspace: &'a Workspace,
    file: PathBuf,
    id: String,
    project: String,
    agent: Agent,
    pub stop: CancellationToken,
    pub end: Deadline,
    pub used: Vec<Used>,
    pub started: TurnState,
    finished: bool,
}

impl Workspace {
    fn ask_file(&self, project: &str) -> PathBuf {
        self.home.data.join("asks").join(format!("{project}.json"))
    }

    pub fn asks(&self, project: &str) -> Result<AsksView> {
        let project = self.project(project)?;
        let _guard = lock(&self.asking);
        Ok(History::open(&self.ask_file(&project.id))?.view())
    }

    pub fn clear_asks(&self, project: &str) -> Result<()> {
        let project = self.project(project)?;
        let _guard = lock(&self.asking);
        let file = self.ask_file(&project.id);
        let mut history = History::open(&file)?;
        history.asks.retain(|one| one.state == State::Running);
        history.save(&file)?;
        self.requests.changed_reads();
        Ok(())
    }

    pub fn stop_ask(&self, id: &str) -> Result<()> {
        let running = lock(&self.asking);
        let active = running
            .iter()
            .find(|one| one.id == id)
            .ok_or_else(|| EngineError::code("request_over"))?;
        active.stop.cancel();
        Ok(())
    }

    pub(super) fn available(&self, project: &str, agent: Agent, talk: &str) -> Result<()> {
        let running = lock(&self.asking);
        room(&running, agent, talk)?;
        History::open(&self.ask_file(project))?.room()
    }

    pub(super) fn begin_ask(&self, project: &str, ask: Ask, end: Deadline) -> Result<Running<'_>> {
        let mut running = lock(&self.asking);
        room(&running, ask.agent, &ask.talk)?;
        let file = self.ask_file(project);
        let mut history = History::open(&file)?;
        history.room()?;
        let id = ask.id.clone();
        let stop = CancellationToken::new();
        let agent = ask.agent;
        let active = Active {
            id: id.clone(),
            agent,
            talk: ask.talk.clone(),
            stop: stop.clone(),
        };
        history
            .starts
            .push(seconds(&ask.started_at).ok_or_else(|| EngineError::code("ask_failed"))?);
        history.asks.insert(0, ask);
        history.save(&file)?;
        running.push(active);
        self.requests.changed_reads();
        Ok(Running {
            workspace: self,
            file,
            id,
            project: project.into(),
            agent,
            stop,
            end,
            used: Vec::new(),
            started: TurnState::Reserved,
            finished: false,
        })
    }
}

fn room(running: &[Active], agent: Agent, talk: &str) -> Result<()> {
    if running.len() >= 2
        || running
            .iter()
            .any(|one| one.agent == agent && one.talk == talk)
    {
        return Err(EngineError::code("ask_busy"));
    }
    Ok(())
}

impl Running<'_> {
    pub fn finish(&mut self, result: &Result<String>) -> Result<()> {
        let mut running = lock(&self.workspace.asking);
        running.retain(|one| one.id != self.id);
        self.finished = true;
        self.workspace.requests.changed_reads();
        // The model may already have charged for this turn even if the
        // history file disappeared or became unreadable while waiting.
        if self.started != TurnState::Reserved {
            if self.used.is_empty() && self.started == TurnState::Accepted {
                self.used.push(Used::default());
            }
            for used in &mut self.used {
                used.model = hidden(&used.model);
                self.workspace.ledger.task(self.agent, &self.project, used);
            }
        }
        let mut history = History::open(&self.file)?;
        let one = history
            .asks
            .iter_mut()
            .find(|one| one.id == self.id)
            .ok_or_else(|| EngineError::code("ask_failed"))?;
        if self.started == TurnState::Reserved {
            if let Some(at) = history
                .starts
                .iter()
                .position(|time| Some(*time) == seconds(&one.started_at))
            {
                history.starts.remove(at);
            }
        } else if !self.used.is_empty() {
            one.bill(&self.used);
        }
        one.ended_at = Some(rfc3339(now()));
        let stopped = self.stop.is_cancelled();
        if stopped {
            one.state = State::Stopped;
            one.error = Some("ask_stopped".into());
        } else {
            match result {
                Ok(answer) => {
                    one.state = State::Done;
                    one.answer = Some(answer.clone());
                }
                Err(error) => {
                    one.state = match error.code {
                        "ask_failed" | "ask_used_tool" | "ask_too_slow" | "ask_version" => {
                            State::Failed
                        }
                        _ => State::Stopped,
                    };
                    let why = match error.code {
                        "talk_consent_needed" => "ask_denied",
                        code => code,
                    };
                    one.error = Some(why.to_owned());
                }
            }
        }
        history.save(&self.file)?;
        if stopped {
            return Err(EngineError::code("ask_stopped"));
        }
        Ok(())
    }
}

impl Drop for Running<'_> {
    fn drop(&mut self) {
        if !self.finished {
            let code = if self.end.is_over() {
                "ask_too_slow"
            } else {
                "ask_stopped"
            };
            let _ = self.finish(&Err(EngineError::code(code)));
        }
    }
}

impl Ask {
    fn bill(&mut self, used: &[Used]) {
        self.tokens = used.iter().try_fold(Tokens::default(), |mut total, entry| {
            if entry.tokens == Tokens::default() {
                return None;
            }
            total += entry.tokens;
            Some(total)
        });
        let payer = PayerView::from(used[0].paid);
        if used.iter().any(|one| PayerView::from(one.paid) != payer) {
            self.payer = PayerView::Unknown;
        } else if payer != PayerView::Unknown || self.payer != PayerView::Metered {
            self.payer = payer;
        }
        self.cost = used.iter().try_fold(0u64, |sum, entry| match entry.paid? {
            Paid::Plan => Some(sum),
            Paid::Key | Paid::Credits => sum.checked_add(entry.cost?),
        });
    }
}
