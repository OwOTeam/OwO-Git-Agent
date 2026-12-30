//! How an item stands. It is worked out every time from the task it became, so
//! there is no second record that could say something else.

use std::collections::{BTreeMap, BTreeSet};

use serde::Serialize;

use super::order::all_before;
use super::{Batch, Behind, Course, Phase, Problem};
use crate::task::State;

/// What was looked up for a batch.
#[derive(Debug, Clone, Default)]
pub struct Known {
    /// The tasks that there are, by the item. One that is missing was removed.
    pub tasks: BTreeMap<u32, State>,
    /// Commits that the project has in the history of its HEAD.
    pub merged: BTreeSet<String>,
    /// Why nothing should begin from HEAD by itself just now.
    pub obstacle: Option<Obstacle>,
}

/// HEAD is not what the user goes on with. Whatever began from there would be
/// built on something half done.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Obstacle {
    /// The branch of a task is checked out in the project, maybe to look at it.
    TaskBranch,
    /// A merge, a rebase or something like it is not finished.
    Operation,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(tag = "state", rename_all = "snake_case")]
pub enum Standing {
    /// The user does not want it to be done.
    Left,
    /// Nobody has started it.
    Open,
    /// Begins as soon as there is room.
    Queued,
    Waits {
        on: Vec<u32>,
    },
    /// All of these are accepted, but the project does not have them yet.
    Merge {
        on: Vec<u32>,
    },
    /// It could begin, but the project is not ready for it.
    Paused {
        by: Obstacle,
    },
    Working,
    /// The user has to answer, or to look at the result.
    Yours {
        asks: bool,
    },
    /// Accepted. The project does not have it yet.
    Taken,
    Done,
    /// The user has to decide how it goes on.
    Held {
        why: Why,
    },
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(tag = "reason", rename_all = "snake_case")]
pub enum Why {
    /// One that comes before ended like this.
    Before {
        item: u32,
        how: End,
    },
    Own {
        how: End,
    },
    /// It could not begin, or nobody knows whether it did.
    Problem {
        code: String,
        detail: String,
    },
    Stopped,
    Interrupted,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum End {
    Stopped,
    Failed,
    /// The user threw the result away.
    Discarded,
    /// The task is not in the list any more.
    Removed,
}

impl Batch {
    pub fn standings(&self, known: &Known) -> BTreeMap<u32, Standing> {
        let own: BTreeMap<u32, Standing> = self
            .courses
            .iter()
            .filter_map(|(id, course)| {
                Some((*id, begun(course, known.tasks.get(id).copied(), known)?))
            })
            .collect();
        let behind = self.behind();
        let items = self.items.iter();
        items
            .map(|item| {
                let standing = match own.get(&item.id) {
                    Some(own) => own.clone(),
                    None if !item.chosen => Standing::Left,
                    None => self.not_begun(item.id, &behind, &own, known.obstacle),
                };
                (item.id, standing)
            })
            .collect()
    }

    fn not_begun(
        &self,
        id: u32,
        behind: &[Behind],
        own: &BTreeMap<u32, Standing>,
        obstacle: Option<Obstacle>,
    ) -> Standing {
        let course = self.courses.get(&id).cloned().unwrap_or_default();
        if let Some(Problem { code, detail }) = course.problem {
            return held(Why::Problem { code, detail });
        }
        // What was changed after the start waits for another one.
        let is_released = course.fixed.is_some() && (course.asked || self.phase == Phase::Going);
        if !is_released {
            return match self.phase {
                Phase::New | Phase::Going => Standing::Open,
                Phase::Stopped => held(Why::Stopped),
                Phase::Interrupted => held(Why::Interrupted),
            };
        }
        if course.asked {
            return Standing::Queued;
        }
        let open = self.open_before(id, behind, own);
        for item in &open {
            if let Some(Standing::Held {
                why: Why::Own { how },
            }) = own.get(item)
            {
                return held(Why::Before {
                    item: *item,
                    how: *how,
                });
            }
        }
        if open.is_empty() {
            return obstacle.map_or(Standing::Queued, |by| Standing::Paused { by });
        }
        if open
            .iter()
            .all(|item| own.get(item) == Some(&Standing::Taken))
        {
            return Standing::Merge { on: open };
        }
        Standing::Waits { on: open }
    }

    /// What an item still waits for. In the order of the user, one that has not
    /// begun waits itself, so it stands for all that come before it. One that
    /// has begun, maybe by hand, does not: then those before it count as well.
    fn open_before(&self, id: u32, behind: &[Behind], own: &BTreeMap<u32, Standing>) -> Vec<u32> {
        let is_open = |id: u32| own.get(&id) != Some(&Standing::Done);
        let wanted = self.wanted();
        let before = |id: u32| wanted.get(&id).into_iter().flatten().copied();
        let of_files = behind.iter().filter(|one| one.item == id);
        let of_files = of_files.map(|one| one.after);
        let mut open: BTreeSet<u32> = of_files.filter(|id| is_open(*id)).collect();
        let mut seen = BTreeSet::new();
        let mut next: Vec<u32> = before(id).collect();
        while let Some(id) = next.pop() {
            if !seen.insert(id) {
                continue;
            }
            if is_open(id) {
                open.insert(id);
            }
            if own.contains_key(&id) {
                next.extend(before(id));
            }
        }
        open.into_iter().collect()
    }

    /// The items that begin now, in this order. Never more than there is room
    /// for; those that the user has started one by one go first.
    pub fn next(&self, known: &Known) -> Vec<u32> {
        let standings = self.standings(known);
        let works = |standing: &&Standing| {
            matches!(standing, Standing::Working | Standing::Yours { asks: true })
        };
        let busy = standings.values().filter(works).count();
        let room = (self.at_once as usize).saturating_sub(busy);
        let is_asked = |id: &u32| self.courses.get(id).is_some_and(|course| course.asked);
        let queued = self.items.iter().map(|item| item.id);
        let queued = queued.filter(|id| standings.get(id) == Some(&Standing::Queued));
        let (mut next, rest): (Vec<u32>, Vec<u32>) = queued.partition(is_asked);
        next.extend(rest);
        next.truncate(room);
        next
    }

    /// Commits that the project must have when this item begins. Asked before
    /// it counts as begun: after that, it waits for nobody.
    pub fn needs(&self, id: u32) -> Vec<String> {
        let mut before = all_before(&self.wanted(), id);
        let behind = self.behind().into_iter().filter(|one| one.item == id);
        before.extend(behind.map(|one| one.after));
        let courses = before.into_iter().filter_map(|id| self.courses.get(&id));
        let taken = courses.filter_map(|course| course.taken.as_ref());
        taken.filter_map(|taken| taken.commit.clone()).collect()
    }

    /// Whether an item could still begin without another click.
    pub fn can_follow(&self) -> bool {
        let is_released = |id: &u32| {
            let course = self.courses.get(id);
            course.is_some_and(|it| it.fixed.is_some() && it.task.is_none() && !it.starting)
        };
        self.phase == Phase::Going && self.items.iter().any(|item| is_released(&item.id))
    }

    /// Whether the item has a task that is still there for the user, or was
    /// accepted. Such an item stays as it was, and gets no second task.
    pub fn is_begun(&self, id: u32, known: &Known) -> bool {
        let Some(course) = self.courses.get(&id) else {
            return false;
        };
        let how = begun(course, known.tasks.get(&id).copied(), known);
        let is_over = matches!(
            how,
            Some(Standing::Held {
                why: Why::Own {
                    how: End::Discarded | End::Removed
                }
            })
        );
        how.is_some() && !is_over
    }
}

fn held(why: Why) -> Standing {
    Standing::Held { why }
}

/// `None` if there is no task, and none is being made.
fn begun(course: &Course, state: Option<State>, known: &Known) -> Option<Standing> {
    if course.starting {
        return Some(Standing::Working);
    }
    course.task.as_ref()?;
    let ended = |how| held(Why::Own { how });
    Some(match (state, &course.taken) {
        (Some(State::Working), _) => Standing::Working,
        (Some(State::Asking), _) => Standing::Yours { asks: true },
        (Some(State::Ready), _) => Standing::Yours { asks: false },
        (Some(State::Stopped), _) => ended(End::Stopped),
        (Some(State::Failed), _) => ended(End::Failed),
        (Some(State::Discarded), _) => ended(End::Discarded),
        (None, None) => ended(End::Removed),
        (Some(State::Accepted) | None, Some(taken)) => {
            let commit = taken.commit.as_ref();
            if commit.is_none_or(|commit| known.merged.contains(commit)) {
                Standing::Done
            } else {
                Standing::Taken
            }
        }
        // Nobody has noted which commit it was, so nobody can look for it.
        (Some(State::Accepted), None) => Standing::Taken,
    })
}
