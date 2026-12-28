//! One task in memory: what happened so far, and the wires to its agent.

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::atomic::AtomicBool;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use owo_git_domain::rehearsal::Traces;
use owo_git_domain::task::{
    Outcome, Permission, State, Step, cut_off, finish, settle, without_folder,
};
use tokio::sync::{Notify, mpsc, oneshot};

use super::super::board::now_exactly;
use super::super::lock;
use crate::agents::{End, Event, Order};
use crate::error::{EngineError, Result};
use crate::store::second_of_task;

/// An agent reports many small things. Writing each one down at once would
/// slow it down, and little is lost if the computer goes off.
const PAUSE: Duration = Duration::from_secs(2);
/// The report of a tool and its request come on two ways. The report is given
/// this much time to arrive first.
const REPORT: Duration = Duration::from_millis(1500);

pub use super::record::{Task, Tree};
/// What a command depends on, and the secrets in it.
pub(super) type Basis = (String, Option<Traces>);

pub struct Live {
    pub task: Mutex<Task>,
    file: PathBuf,
    pub(super) opening: Mutex<Option<tokio_util::sync::CancellationToken>>,
    round: Mutex<Option<(String, tokio_util::sync::CancellationToken)>>,
    pub(super) stop_requested: AtomicBool,
    pub(super) starting: tokio::sync::Mutex<()>,
    /// Set while the agent runs.
    orders: Mutex<Option<mpsc::Sender<Order>>>,
    /// Requests that came through the tool and wait for an answer.
    waiting: Mutex<HashMap<String, oneshot::Sender<bool>>>,
    saved: Mutex<Instant>,
    /// Answers about Git that nobody has picked up yet.
    decided: Mutex<HashMap<String, bool>>,
    /// What the project was like when a question about Git was shown.
    pub(super) shown: Mutex<HashMap<String, Basis>>,
    /// Where the agent works. Left out of what it reports.
    place: Mutex<String>,
    /// Our stand-in for `git` has spoken, so the shell of the agent finds it.
    pub(super) is_guarded: AtomicBool,
    /// Commands that were let through and still have to be asked about.
    pub(super) owed: Mutex<Vec<Vec<String>>>,
    /// Set while the check runs. Ends it.
    checking: Mutex<Option<Arc<Notify>>>,
}

impl Task {
    pub(super) fn problem(&mut self, code: &str, detail: String) {
        if code == "nothing_done" {
            self.result = Some(super::TaskResult::NothingDone);
        }
        self.steps.push(Step::Problem {
            code: code.to_owned(),
            detail,
        });
        self.state = if code == "agent_reserve_reached" {
            State::Stopped
        } else {
            State::Failed
        };
    }
}

impl Live {
    pub fn new(task: Task, folder: &Path) -> Result<Self> {
        let live = Live {
            file: folder.join(format!("{}.json", task.id)),
            task: Mutex::new(task),
            opening: Default::default(),
            round: Default::default(),
            stop_requested: Default::default(),
            starting: Default::default(),
            orders: Mutex::default(),
            waiting: Mutex::default(),
            saved: Mutex::new(Instant::now()),
            decided: Mutex::default(),
            shown: Mutex::default(),
            place: Mutex::default(),
            is_guarded: AtomicBool::default(),
            owed: Mutex::default(),
            checking: Mutex::default(),
        };
        live.change(|_| ())?;
        Ok(live)
    }

    /// The process of a task that was running has ended with the service.
    pub fn read(file: PathBuf, routed: bool) -> Result<Option<Self>> {
        let Some(mut task) = Task::load(&file, routed)? else {
            return Ok(None);
        };
        if task.state.is_active() {
            task.state = State::Stopped;
            cut_off(&mut task.steps);
        }
        Ok(Some(Live {
            file,
            task: Mutex::new(task),
            opening: Default::default(),
            round: Default::default(),
            stop_requested: Default::default(),
            starting: Default::default(),
            orders: Mutex::default(),
            waiting: Mutex::default(),
            saved: Mutex::new(Instant::now()),
            decided: Mutex::default(),
            shown: Mutex::default(),
            place: Mutex::default(),
            is_guarded: AtomicBool::default(),
            owed: Mutex::default(),
            checking: Mutex::default(),
        }))
    }

    pub fn task(&self) -> Task {
        let opening = lock(&self.opening);
        let mut task = lock(&self.task).clone();
        if opening.is_some() {
            task.starting = true;
            task.state = State::Working;
        }
        task
    }

    pub fn change<T>(&self, change: impl FnOnce(&mut Task) -> T) -> Result<T> {
        let mut task = lock(&self.task);
        let result = change(&mut task);
        task.updated_at = now_exactly();
        self.save(&mut task)?;
        Ok(result)
    }

    pub(super) fn restore(&self, previous: Task) -> Result<()> {
        let mut task = lock(&self.task);
        *task = previous;
        self.save(&mut task)
    }

    fn save(&self, task: &mut Task) -> Result<()> {
        task.write(&self.file)?;
        *lock(&self.saved) = Instant::now();
        Ok(())
    }

    /// The folder of a task is called like its project.
    pub fn project(&self) -> String {
        let folder = self.file.parent().and_then(Path::file_name);
        folder.unwrap_or_default().to_string_lossy().into_owned()
    }

    // Keep the task open for another attempt if the last write fails.
    pub(super) fn finish_discard(&self) -> Result<Task> {
        let mut task = lock(&self.task);
        let previous = task.state;
        let updated = std::mem::replace(&mut task.updated_at, now_exactly());
        task.state = State::Discarded;
        if let Err(error) = self.save(&mut task) {
            task.state = previous;
            task.updated_at = updated;
            return Err(error);
        }
        Ok(task.clone())
    }

    pub fn delete(&self) -> Result<()> {
        for file in [second_of_task(&self.file), self.file.clone()] {
            if let Err(error) = std::fs::remove_file(file)
                && error.kind() != std::io::ErrorKind::NotFound
            {
                return Err(error.into());
            }
        }
        Ok(())
    }

    pub(super) fn open_round(&self, connection: &str) {
        self.disconnect();
        *lock(&self.round) = Some((connection.to_owned(), Default::default()));
    }

    // Register a waiter under the same lock that clears it on disconnect.
    pub(in crate::workspace) fn in_round<T>(
        &self,
        connection: &str,
        f: impl FnOnce(&tokio_util::sync::CancellationToken) -> T,
    ) -> Result<T> {
        let round = lock(&self.round);
        let (_, stop) = round
            .as_ref()
            .filter(|(id, _)| id == connection)
            .ok_or_else(|| EngineError::code("signed_out"))?;
        Ok(f(stop))
    }

    pub fn connect(&self, orders: mpsc::Sender<Order>, place: &Path) {
        *lock(&self.place) = place.to_string_lossy().into_owned();
        *lock(&self.orders) = Some(orders);
    }

    pub(super) fn checks_with(&self, stop: Option<Arc<Notify>>) {
        *lock(&self.checking) = stop;
    }

    /// Returns false if no check is running.
    pub(super) fn stop_check(&self) -> bool {
        let checking = lock(&self.checking);
        if let Some(stop) = checking.as_ref() {
            stop.notify_one();
        }
        checking.is_some()
    }

    /// Without the wire, the process ends, and nobody waits any more.
    pub fn disconnect(&self) {
        let mut round = lock(&self.round);
        if let Some((_, cancel)) = round.take() {
            cancel.cancel();
        }
        self.is_guarded
            .store(false, std::sync::atomic::Ordering::Release);
        lock(&self.shown).clear();
        *lock(&self.orders) = None;
        lock(&self.waiting).clear();
        lock(&self.decided).clear();
        lock(&self.owed).clear();
    }

    pub async fn order(&self, order: Order) -> Result<()> {
        let orders = lock(&self.orders).clone();
        let orders = orders.ok_or_else(|| EngineError::code("agent_failed"))?;
        let sent = orders.send(order).await;
        sent.map_err(|_| EngineError::code("agent_failed"))
    }

    /// Asks the user and waits, however long it takes.
    pub async fn ask(&self, connection: &str, id: &str, name: &str, about: &str) -> Result<bool> {
        let stop = self.in_round(connection, Clone::clone)?;
        tokio::select! {
            () = stop.cancelled() => return Ok(false),
            () = self.wait_for_report(id) => {}
        }
        let answer = self.in_round(connection, |_| {
            let answer = self.listen(id);
            self.request(id, name, about)?;
            Ok::<_, EngineError>(answer)
        })??;
        // The sender goes away when the agent is stopped.
        Ok(answer.await.unwrap_or(false))
    }

    pub(super) fn listen(&self, id: &str) -> oneshot::Receiver<bool> {
        let (sender, answer) = oneshot::channel();
        lock(&self.waiting).insert(id.to_owned(), sender);
        answer
    }

    pub(super) fn take_decision(&self, id: &str) -> Option<bool> {
        lock(&self.decided).remove(id)
    }

    async fn wait_for_report(&self, wanted: &str) {
        let since = Instant::now();
        let is_known = || {
            let task = lock(&self.task);
            let known = |step: &Step| matches!(step, Step::Tool { id, .. } if id == wanted);
            task.steps.iter().rev().any(known)
        };
        while !is_known() && since.elapsed() < REPORT {
            tokio::time::sleep(Duration::from_millis(20)).await;
        }
    }

    pub(super) fn short(&self, about: &str) -> String {
        without_folder(about, &lock(&self.place))
    }

    fn request(&self, id: &str, name: &str, about: &str) -> Result<()> {
        self.change(|task| {
            task.steps.push(Step::Request {
                id: id.to_owned(),
                name: name.to_owned(),
                about: self.short(about),
                allowed: None,
                unanswered: false,
            });
            task.state = State::Asking;
        })
    }

    pub async fn answer(&self, wanted: &str, allow: bool) -> Result<()> {
        let known = self.change(|task| {
            let open = task.steps.iter_mut().find_map(|step| match step {
                Step::Request { id, allowed, .. } | Step::Git { id, allowed, .. }
                    if id == wanted && allowed.is_none() =>
                {
                    Some(allowed)
                }
                _ => None,
            });
            let known = open.map(|allowed| *allowed = Some(allow)).is_some();
            if !allow {
                finish(&mut task.steps, wanted, Outcome::Refused);
            }
            let asks = |step: &Step| {
                matches!(
                    step,
                    Step::Request { allowed: None, .. } | Step::Git { allowed: None, .. }
                )
            };
            if task.state == State::Asking && !task.steps.iter().any(asks) {
                task.state = State::Working;
            }
            known
        })?;
        if !known {
            // Another window was faster.
            return Err(EngineError::code("git_outdated_view"));
        }
        let is_git = |step: &Step| matches!(step, Step::Git { id, .. } if id == wanted);
        if lock(&self.task).steps.iter().any(is_git) {
            // Kept until the command comes again, if nobody waits right now.
            lock(&self.decided).insert(wanted.to_owned(), allow);
            if let Some(sender) = lock(&self.waiting).remove(wanted) {
                let _ = sender.send(allow);
            }
            return Ok(());
        }
        let waiting = lock(&self.waiting).remove(wanted);
        if let Some(sender) = waiting {
            // If nobody listens, the agent has ended meanwhile.
            let _ = sender.send(allow);
            return Ok(());
        }
        let id = wanted.to_owned();
        self.order(Order::Answer { id, allow }).await
    }

    /// Writes down what the agent reported.
    pub fn follow(&self, event: Event) -> Result<()> {
        let ended = matches!(event, Event::Ended(_));
        if let Event::Asks { id, name, about } = &event {
            return self.request(id, name, about);
        }
        let urgent = ended || matches!(event, Event::Known(_));
        let mut task = lock(&self.task);
        match event {
            Event::Known(conversation) => task.conversation = Some(conversation),
            Event::Text(text) => task.steps.push(Step::Agent { text }),
            Event::Tool { id, name, about } => task.steps.push(Step::Tool {
                about: self.short(&about),
                id,
                name,
                outcome: Outcome::Running,
            }),
            Event::ToolEnded { id, outcome } => finish(&mut task.steps, &id, outcome),
            Event::Used(used) => {
                task.tokens += used.tokens;
                task.counted = used.total.or(task.counted);
            }
            Event::Works(model) => task.works = Some(model),
            Event::Ended(end) => {
                settle(&mut task.steps);
                if end == End::Done {
                    task.result = None;
                }
                match end {
                    // It is only ready after the check.
                    End::Done if task.check.is_some() && task.permission != Permission::Plan => {
                        task.state = State::Working
                    }
                    End::Done => task.state = State::Ready,
                    End::Stopped => task.state = State::Stopped,
                    End::Failed { code, detail } => task.problem(code, detail),
                };
            }
            // Handled elsewhere.
            Event::Asks { .. } | Event::Limits { .. } => {}
        }
        task.updated_at = now_exactly();
        if urgent || lock(&self.saved).elapsed() > PAUSE {
            self.save(&mut task)?;
        }
        Ok(())
    }
}
