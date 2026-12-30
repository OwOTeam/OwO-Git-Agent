//! What the user may change in a batch, and what a start settles.

use std::collections::{BTreeMap, BTreeSet};

use serde::Deserialize;

use super::order::{bridge, circle};
use super::{
    Batch, Course, Fixed, Item, Known, MOST_AT_ONCE, MOST_ITEMS, Phase, Problem, USUAL_AT_ONCE,
};
use crate::hidden::revealed;
use crate::task::{Permission, route, title};

const TITLE_CHARS: usize = 200;
const TEXT_CHARS: usize = 20_000;
const REQUEST_CHARS: usize = 100_000;
const MOST_FILES: usize = 50;
const PATH_CHARS: usize = 500;

/// A code of the registry, and what it is about.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Refusal {
    pub code: &'static str,
    pub about: String,
}

fn refused(code: &'static str, about: impl Into<String>) -> Refusal {
    Refusal {
        code,
        about: about.into(),
    }
}

fn wrong(what: &str) -> Refusal {
    refused("bad_request", what)
}

fn usual_at_once() -> u32 {
    USUAL_AT_ONCE
}

/// All that a page can say about a batch.
#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Draft {
    /// Empty: the first item gives the name.
    #[serde(default)]
    pub title: String,
    #[serde(default)]
    pub request: String,
    pub permission: Permission,
    #[serde(default)]
    pub push: bool,
    #[serde(default = "usual_at_once")]
    pub at_once: u32,
    pub items: Vec<Item>,
}

impl Draft {
    pub fn into_batch(self, id: String, now: String) -> Result<Batch, Refusal> {
        let mut batch = Batch {
            id,
            version: 0,
            title: String::new(),
            request: String::new(),
            permission: self.permission,
            push: self.push,
            at_once: self.at_once,
            phase: Phase::New,
            items: Vec::new(),
            courses: BTreeMap::new(),
            created_at: now.clone(),
            updated_at: now.clone(),
        };
        batch.revise(self, &Known::default(), now)?;
        Ok(batch)
    }
}

impl Batch {
    /// Takes over what the user has changed. An item that has a task stays as
    /// it was. One that waits and is different now needs another start.
    pub fn revise(&mut self, draft: Draft, known: &Known, now: String) -> Result<(), Refusal> {
        // Nobody is there to say yes, so "everything is allowed" is not offered.
        if !matches!(draft.permission, Permission::Manual | Permission::Auto) {
            return Err(wrong("permission"));
        }
        if !(1..=MOST_AT_ONCE).contains(&draft.at_once) {
            return Err(wrong("at_once"));
        }
        if draft.items.is_empty() || draft.items.len() > MOST_ITEMS {
            return Err(wrong("items"));
        }
        if draft.request.chars().count() > REQUEST_CHARS {
            return Err(wrong("request"));
        }
        let mut items = draft.items;
        let mut ids = BTreeSet::new();
        for item in &mut items {
            tidy(item)?;
            if item.id == 0 || !ids.insert(item.id) {
                return Err(wrong("id"));
            }
            self.keep_doubt(item);
        }
        for old in &self.items {
            let new = items.iter().find(|item| item.id == old.id);
            if self.is_begun(old.id, known) && !new.is_some_and(|new| is_same_work(old, new)) {
                return Err(refused("batch_item_begun", revealed(&old.title)));
            }
        }

        let removed = self.items.iter().filter(|old| !ids.contains(&old.id));
        let mut gone: BTreeMap<u32, Vec<u32>> =
            removed.map(|old| (old.id, old.after.clone())).collect();
        let left = items.iter().filter(|item| !item.chosen);
        gone.extend(left.map(|item| (item.id, item.after.clone())));
        bridge(&mut items, &gone);
        let is_known = |id: &u32| ids.contains(id);
        if !items.iter().flat_map(|item| &item.after).all(is_known) {
            return Err(wrong("after"));
        }
        if let Some(id) = circle(&items) {
            let item = items.iter().find(|item| item.id == id);
            let name = item.map(|item| revealed(&item.title)).unwrap_or_default();
            return Err(refused("batch_circle", name));
        }

        let is_other = draft.permission != self.permission || draft.push != self.push;
        let ids_begun = self.courses.keys().copied();
        let begun: BTreeSet<u32> = ids_begun.filter(|id| self.is_begun(*id, known)).collect();
        let mut courses = std::mem::take(&mut self.courses);
        courses.retain(|id, _| ids.contains(id));
        for item in &items {
            let is_begun = begun.contains(&item.id);
            let was_same = self
                .item(item.id)
                .is_some_and(|old| is_same_work(old, item));
            let is_new = !was_same || !item.chosen;
            if !is_begun && is_new {
                // Other words do not tell whether there is a task already.
                let old = courses.remove(&item.id);
                if let Some(old) = old.filter(|old| item.chosen && old.is_doubtful()) {
                    let kept = Course {
                        problem: old.problem,
                        ..Course::default()
                    };
                    courses.insert(item.id, kept);
                }
            } else if let Some(course) = courses.get_mut(&item.id)
                && is_other
                && !is_begun
            {
                course.fixed = None;
                course.asked = false;
            }
        }
        self.courses = courses;
        self.title = match draft.title.trim() {
            "" => title(&items[0].title),
            name => title(name),
        };
        self.request = draft.request.trim().to_owned();
        self.permission = draft.permission;
        self.push = draft.push;
        self.at_once = draft.at_once;
        self.items = items;
        self.version += 1;
        self.updated_at = now;
        Ok(())
    }

    /// A page cannot say that a command was seen, nor that it was not
    /// suggested after all, as long as it is the same command.
    fn keep_doubt(&self, item: &mut Item) {
        let Some(check) = &mut item.check else { return };
        check.seen = false;
        let old = self.item(item.id).and_then(|old| old.check.as_ref());
        if let Some(old) = old.filter(|old| old.command == check.command) {
            check.suggested |= old.suggested;
            check.seen = old.seen;
        }
    }

    /// Which items a start is about: one, or all that wait. One that may have
    /// a task already is only started by itself, after the user has looked.
    pub fn to_start(&self, one: Option<u32>, known: &Known) -> Result<Vec<u32>, Refusal> {
        let Some(id) = one else {
            let items = self.items.iter().filter(|item| item.chosen);
            let is_left_out = |id| {
                let course = self.courses.get(&id);
                course.is_some_and(|it| it.starting || it.task.is_some() || it.is_doubtful())
            };
            let ids = items.map(|item| item.id);
            return Ok(ids.filter(|id| !is_left_out(*id)).collect());
        };
        let item = self.item(id).filter(|item| item.chosen);
        let item = item.ok_or_else(|| wrong("item"))?;
        if self.is_begun(id, known) {
            return Err(refused("batch_item_begun", revealed(&item.title)));
        }
        Ok(vec![id])
    }

    /// The user agrees to the suggested commands they were shown, by the item.
    pub fn see_checks(&mut self, seen: &BTreeSet<u32>, of: &[u32]) -> Result<(), Refusal> {
        for item in self.items.iter_mut().filter(|item| of.contains(&item.id)) {
            let Some(check) = &mut item.check else {
                continue;
            };
            check.seen |= seen.contains(&item.id);
            if check.is_unseen() {
                return Err(refused("batch_check_unseen", revealed(&item.title)));
            }
        }
        Ok(())
    }

    /// From now on, these items may begin. What is wrong with one of them
    /// holds up only itself and those that wait for it.
    pub fn release(&mut self, one: Option<u32>, items: BTreeMap<u32, Result<Fixed, Problem>>) {
        for (id, fixed) in items {
            let course = self.course(id);
            // One that was thrown away or removed begins from the start.
            course.task = None;
            course.taken = None;
            course.asked = one.is_some() && fixed.is_ok();
            match fixed {
                Ok(fixed) => {
                    course.fixed = Some(fixed);
                    course.problem = None;
                }
                Err(problem) => {
                    course.fixed = None;
                    course.problem = Some(problem);
                }
            }
        }
        if one.is_none() {
            self.phase = Phase::Going;
        }
    }
}

/// The order may change even for what has begun, and marks are no work.
fn is_same_work(old: &Item, new: &Item) -> bool {
    let plain = |item: &Item| {
        let mut item = Item {
            after: Vec::new(),
            ..item.clone()
        };
        if let Some(check) = &mut item.check {
            check.suggested = false;
            check.seen = false;
        }
        item
    };
    plain(old) == plain(new)
}

fn tidy(item: &mut Item) -> Result<(), Refusal> {
    for text in [
        &mut item.title,
        &mut item.what,
        &mut item.done_when,
        &mut item.why,
    ] {
        *text = text.trim().to_owned();
        if text.chars().count() > TEXT_CHARS {
            return Err(wrong("text"));
        }
    }
    let is_long = item.title.chars().count() > TITLE_CHARS;
    if item.title.is_empty() || is_long || item.title.contains(['\n', '\r']) {
        return Err(wrong("title"));
    }
    for file in &mut item.files {
        *file = file.trim().to_owned();
    }
    item.files.retain(|file| !file.is_empty());
    if item.files.len() > MOST_FILES || !item.files.iter().all(|file| is_inside(file)) {
        return Err(wrong("files"));
    }
    if let Some(route) = &item.who.route {
        route::validate(route).map_err(|code| refused(code, ""))?;
        item.who.agent = route::executor(&route.provider);
        item.who.model = None;
    }
    item.who.model = item.who.model.take().map(|model| model.tidy());
    if item.who.model.as_ref().is_some_and(|it| !it.is_valid()) {
        return Err(refused("agent_model_invalid", ""));
    }
    if let Some(check) = &item.check
        && !check.check().is_valid()
    {
        return Err(wrong("check"));
    }
    Ok(())
}

/// A path that is seen from the project. It is only compared, never opened.
fn is_inside(path: &str) -> bool {
    let has_drive = path.chars().nth(1) == Some(':');
    let is_absolute = has_drive || path.starts_with(['/', '\\', '~']);
    let leaves = path.split(['/', '\\']).any(|part| part == "..");
    path.chars().count() <= PATH_CHARS
        && !is_absolute
        && !leaves
        && !path.contains(char::is_control)
}
