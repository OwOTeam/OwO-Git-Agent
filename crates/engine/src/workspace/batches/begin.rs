//! Starts a batch, and lets one item follow the other.

use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;
use std::time::Duration;

use owo_git_domain::batch::{Batch, Fixed, Item, Known, Problem, Standing, Why};
use owo_git_domain::model::RepoEntry;

use super::super::Workspace;
use super::note::Note;
use super::{BatchStart, BatchView, SeenItem, shown};
use crate::error::{EngineError, Result};

/// How often HEAD is looked at while something waits for a merge: the user may
/// merge in a terminal, and nobody would tell.
const LOOK: Duration = Duration::from_secs(4);

/// What was settled for each item, or why it cannot begin.
type Settled = BTreeMap<u32, std::result::Result<Fixed, Problem>>;

pub(super) fn problem(error: &EngineError) -> Problem {
    Problem {
        code: error.code.to_owned(),
        detail: shown(&error.detail),
    }
}

impl Workspace {
    /// Runs as long as the service does, with or without a window. Looks at
    /// nothing at all while there is nothing that could follow.
    pub async fn watch_batches(self: &Arc<Self>) {
        // Said once for each project, not every few seconds.
        let mut troubled = BTreeSet::new();
        loop {
            let projects = self.batches.hold().going.clone();
            let mut looks_again = false;
            for project in projects {
                match self.go_on(&project).await {
                    Ok(waits) => {
                        looks_again |= waits;
                        troubled.remove(&project);
                    }
                    // Such as a full disk. It may be over in a moment.
                    Err(error) => {
                        looks_again = true;
                        if troubled.insert(project) {
                            tracing::warn!(code = error.code, "list of work not read or written");
                        }
                    }
                }
            }
            let news = self.batches.news.notified();
            if looks_again {
                let _ = tokio::time::timeout(LOOK, news).await;
            } else {
                news.await;
            }
        }
    }

    /// Starts everything in its order, or one item at once.
    pub async fn start_batch(
        self: &Arc<Self>,
        id: &str,
        batch: &str,
        start: BatchStart,
    ) -> Result<BatchView> {
        let project = self.project(id)?.id;
        let settled = self.settle_items(&project, batch, &start).await?;
        self.release_items(&project, batch, &start, settled)?;
        tracing::info!(batch, item = start.item, "work started");
        let begun = self.go_on(&project).await;
        // From now on, somebody has to watch it.
        self.batches.look();
        begun?;
        self.batch(&project, batch).await
    }

    /// Asking a provider takes time, so it happens on a copy.
    pub(super) async fn settle_items(
        &self,
        project: &str,
        batch: &str,
        start: &BatchStart,
    ) -> Result<Settled> {
        let repo = self.project(project)?;
        let (copy, wanted) = {
            let mut memory = self.batches.hold();
            let mut shelf = self.batches.read(&mut memory, project)?;
            let found = shelf.find_seen(batch, start.version)?;
            let wanted = self.wanted(project, found, start)?;
            (found.clone(), wanted)
        };
        let mut settled = Settled::new();
        for item in copy.items.iter().filter(|item| wanted.contains(&item.id)) {
            let seen = start.seen.iter().find(|seen| seen.item == item.id);
            let fixed = self.fix_item(&repo, &copy, item, seen).await;
            settled.insert(item.id, fixed.map_err(|error| problem(&error)));
        }
        Ok(settled)
    }

    /// Another window may have been faster in between. What it has begun stays.
    pub(super) fn release_items(
        &self,
        project: &str,
        batch: &str,
        start: &BatchStart,
        mut settled: Settled,
    ) -> Result<()> {
        let mut memory = self.batches.hold();
        let mut shelf = self.batches.read(&mut memory, project)?;
        let found = shelf.find_seen(batch, start.version)?;
        let wanted = self.wanted(project, found, start)?;
        settled.retain(|item, _| wanted.contains(item));
        found.release(start.item, settled);
        self.batches.write(&mut memory, project, &shelf)?;
        memory.going.insert(project.to_owned());
        Ok(())
    }

    /// The items a start is about. Notes which commands the user has seen.
    fn wanted(&self, project: &str, batch: &mut Batch, start: &BatchStart) -> Result<Vec<u32>> {
        let (known, _) = self.known(project, batch, &Known::default());
        let wanted = batch.to_start(start.item, &known)?;
        batch.see_checks(&seen_checks(batch, &start.seen), &wanted)?;
        Ok(wanted)
    }

    /// Stops what works and begins nothing new. What was accepted stays.
    pub async fn stop_batch(&self, id: &str, batch: &str) -> Result<BatchView> {
        let project = self.project(id)?.id;
        let (tasks, noted) = {
            let mut memory = self.batches.hold();
            let mut shelf = self.batches.read(&mut memory, &project)?;
            let courses = shelf.find(batch)?.courses.values();
            let tasks: Vec<String> = courses.filter_map(|course| course.task.clone()).collect();
            let note = Note::Halted {
                batch: batch.to_owned(),
            };
            (tasks, self.batches.keep(&mut memory, &project, note))
        };
        for task in tasks {
            // One that has just ended needs no stop. The answer shows how all
            // of them stand.
            if let Err(error) = self.stop_task(&project, &task).await {
                tracing::warn!(code = error.code, %task, "not stopped");
            }
        }
        // They have to stop on a full disk, too. The user hears of it after that.
        noted?;
        self.batch(&project, batch).await
    }

    /// The model and the level as they count now, or what the user agreed to
    /// for a route. Both stay as they are until the item begins.
    async fn fix_item(
        &self,
        repo: &RepoEntry,
        batch: &Batch,
        item: &Item,
        seen: Option<&SeenItem>,
    ) -> Result<Fixed> {
        let course = batch.courses.get(&item.id);
        let before = course.and_then(|course| course.fixed.clone());
        if let Some(route) = &item.who.route {
            let seen = seen.and_then(|seen| seen.route.as_deref());
            if let (None, Some(before)) = (seen, &before) {
                return Ok(before.clone());
            }
            let permission = batch.permission;
            let receipts = self.agreed_receipts(repo, route, permission, seen);
            return Ok(Fixed {
                model: owo_git_domain::task::route::validate(route).map_err(EngineError::code)?,
                receipts: receipts.await?,
            });
        }
        self.may_see(repo, item.who.agent)?;
        if let Some(before) = before {
            return Ok(before);
        }
        let seen = seen.and_then(|seen| seen.model.clone());
        let model = self.model_for_task(repo, item.who.agent, item.who.model.clone(), seen)?;
        Ok(Fixed {
            model,
            receipts: Vec::new(),
        })
    }

    /// Begins whatever can begin. Returns whether something waits for Git, where
    /// nobody tells when it is over.
    pub(super) async fn go_on(self: &Arc<Self>, project: &str) -> Result<bool> {
        if self.project(project).is_err() {
            // Taken off the list. It goes on if the user puts it back.
            return Ok(false);
        }
        let batches = {
            let mut memory = self.batches.hold();
            self.batches.read(&mut memory, project)?.batches
        };
        let seen = self.ask_git(project, &batches).await;
        let mut begins = Vec::new();
        let (mut waits_for_git, mut can_follow) = (false, false);
        {
            let mut memory = self.batches.hold();
            if self.tasks_are_stopping() {
                return Ok(false);
            }
            let mut shelf = self.batches.read(&mut memory, project)?;
            for batch in &mut shelf.batches {
                let (known, _) = self.known(project, batch, &seen);
                let next = batch.next(&known);
                // Before any of them is marked: what has begun waits for nobody.
                // Whoever starts one by hand does not wait for the others.
                let is_asked = |item: &u32| batch.courses.get(item).is_some_and(|it| it.asked);
                let needs = next
                    .iter()
                    .map(|item| (!is_asked(item)).then(|| batch.needs(*item)));
                let needs: Vec<_> = needs.collect();
                for (item, needs) in next.into_iter().zip(needs) {
                    batch.course(item).starting = true;
                    begins.push((batch.id.clone(), item, needs));
                }
                for standing in batch.standings(&known).values() {
                    waits_for_git |=
                        matches!(standing, Standing::Merge { .. } | Standing::Paused { .. });
                    can_follow |= may_follow(standing);
                }
            }
            // Written down first. If that fails, nothing begins.
            let has_notes = memory.notes.iter().any(|(of, _)| of == project);
            if !begins.is_empty() || has_notes {
                self.batches.write(&mut memory, project, &shelf)?;
            }
            if !can_follow && begins.is_empty() {
                memory.going.remove(project);
            }
        }
        for (batch, item, needs) in begins {
            let (workspace, project) = (Arc::clone(self), project.to_owned());
            // Goes on without a window, and the service waits for it.
            self.changes.spawn(async move {
                let made = workspace.hand_over(&project, &batch, item, needs).await;
                workspace.conclude(&project, &batch, item, &made).await;
            });
        }
        Ok(waits_for_git)
    }
}

/// Whether an item could still begin without another click.
fn may_follow(standing: &Standing) -> bool {
    matches!(
        standing,
        Standing::Queued
            | Standing::Waits { .. }
            | Standing::Merge { .. }
            | Standing::Paused { .. }
            | Standing::Held {
                why: Why::Before { .. }
            }
    )
}

/// The items whose command was on screen as it is now.
fn seen_checks(batch: &Batch, seen: &[SeenItem]) -> BTreeSet<u32> {
    let agreed = seen.iter().filter(|one| {
        let item = batch.item(one.item);
        let check = item.and_then(|item| item.check.as_ref());
        check.is_some_and(|check| one.check.as_deref() == Some(&shown(&check.command)))
    });
    agreed.map(|one| one.item).collect()
}
