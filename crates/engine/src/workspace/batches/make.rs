//! One item becomes a task, or the reason is noted why it does not.

use std::sync::Arc;

use owo_git_domain::batch::Phase;
use owo_git_domain::board::Agent;

use super::super::{NewTask, Program, Task, Workspace};
use super::begin::problem;
use super::note::{Begun, Note};
use crate::error::{EngineError, Result};

impl Workspace {
    /// Goes the way of every other task, with all its questions and checks.
    /// `needs` is `None` for one that the user has started by hand.
    pub(super) async fn hand_over(
        self: &Arc<Self>,
        project: &str,
        batch: &str,
        id: u32,
        needs: Option<Vec<String>>,
    ) -> Result<Task> {
        let repo = self.project(project)?;
        let (new, receipts) = {
            let mut memory = self.batches.hold();
            let mut shelf = self.batches.read(&mut memory, project)?;
            let batch = shelf.find(batch)?;
            let unknown = || EngineError::code("unknown_batch");
            let item = batch.item(id).ok_or_else(unknown)?;
            let course = batch.courses.get(&id).ok_or_else(unknown)?;
            if batch.phase == Phase::Stopped && !course.asked {
                return Err(EngineError::code("cancelled"));
            }
            let fixed = course.fixed.clone().unwrap_or_default();
            let new = NewTask {
                route: item.who.route.clone(),
                seen_route: None,
                agent: item.who.agent,
                permission: batch.permission,
                tree: true,
                push: batch.push,
                model: Some(fixed.model),
                seen_model: None,
                text: item.words(),
                check: item.check.as_ref().map(|check| check.check()),
                card: None,
                seen_board: None,
            };
            (new, fixed.receipts)
        };
        let needs = needs.as_deref();
        let Some(route) = new.route.clone() else {
            // Nobody is there to notice that the reserve is being used up.
            if needs.is_some() && self.is_quota_unknown(new.agent).await {
                return Err(EngineError::code("batch_quota_unknown"));
            }
            return self.begin_task_on(project, new, needs).await;
        };
        // Another item may finish the trial of the same model just now. Then
        // the other receipt counts, which the user has agreed to as well.
        let mut last = EngineError::code("relay_choice_changed");
        for _ in 0..2 {
            let receipt = self.receipt_now(&repo, &route, new.permission, &receipts);
            let new = NewTask {
                seen_route: Some(receipt.await?),
                ..new.clone()
            };
            match self.begin_task_on(project, new, needs).await {
                Err(error) if error.code == last.code => last = error,
                made => return made,
            }
        }
        Err(last)
    }

    async fn is_quota_unknown(&self, agent: Agent) -> bool {
        let program = Program::from(agent);
        self.check_plan(agent, true).await;
        let (_, answer) = self.plan_row(program.id());
        let is_unread = match answer {
            // The task itself says that the program is missing.
            Some(Err(error)) => error.code != "agent_not_found",
            Some(Ok(_)) => false,
            None => true,
        };
        is_unread && self.guard_view(program).stops_tasks()
    }

    /// Writes down what came of it. The user may have stopped everything in the
    /// meantime, or deleted the list. Then the new task is stopped as well.
    pub(super) async fn conclude(
        &self,
        project: &str,
        batch: &str,
        item: u32,
        made: &Result<Task>,
    ) {
        match made {
            Ok(task) => tracing::info!(batch, item, task = %task.id, "item begins"),
            Err(error) => tracing::info!(batch, item, code = error.code, "item does not begin"),
        }
        let is_unwanted = {
            let mut memory = self.batches.hold();
            let shelf = self.batches.read(&mut memory, project);
            // Decided first: a full disk must not let it work on.
            let is_unwanted = shelf.is_ok_and(|mut shelf| match shelf.find(batch) {
                Ok(batch) => batch.phase == Phase::Stopped && !batch.course(item).asked,
                Err(_) => true,
            });
            let how = match made {
                Ok(task) => Begun::Task(task.id.clone()),
                // HEAD is not what it needs any more, so it waits again.
                Err(error) if error.code == "git_outdated_view" => Begun::Again,
                Err(error)
                    if error.code == "cancelled" && (is_unwanted || self.tasks_are_stopping()) =>
                {
                    Begun::Again
                }
                Err(error) => Begun::Problem(problem(error)),
            };
            let note = Note::Begun {
                batch: batch.to_owned(),
                item,
                how,
            };
            if let Err(error) = self.batches.keep(&mut memory, project, note) {
                tracing::warn!(code = error.code, batch, item, "not written down yet");
            }
            is_unwanted
        };
        if let (true, Ok(task)) = (is_unwanted, made)
            && let Err(error) = self.stop_task(project, &task.id).await
        {
            tracing::warn!(code = error.code, task = %task.id, "not stopped");
        }
        self.batches.look();
    }
}
