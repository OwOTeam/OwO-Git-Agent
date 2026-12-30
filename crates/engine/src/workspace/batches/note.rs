//! What has happened to a list and has to be written into its file, now or as
//! soon as that is possible.

use owo_git_domain::batch::{Batch, Problem, Taken};

pub(super) enum Note {
    /// The user has stopped all of it.
    Halted {
        batch: String,
    },
    Begun {
        batch: String,
        item: u32,
        how: Begun,
    },
    Accepted {
        task: String,
        taken: Taken,
    },
}

/// What came of an item that was beginning.
pub(super) enum Begun {
    Task(String),
    /// It is as if nobody had tried.
    Again,
    Problem(Problem),
}

impl Note {
    /// Does nothing if the list is gone. The file never has a part of this, so
    /// it is the same however often it is read.
    pub fn apply(&self, batches: &mut [Batch]) {
        match self {
            Note::Halted { batch } => {
                if let Some(batch) = batches.iter_mut().find(|one| one.id == *batch) {
                    batch.halt();
                }
            }
            Note::Begun { batch, item, how } => {
                let Some(batch) = batches.iter_mut().find(|one| one.id == *batch) else {
                    return;
                };
                let course = batch.course(*item);
                course.starting = false;
                match how {
                    Begun::Task(task) => {
                        course.task = Some(task.clone());
                        course.asked = false;
                    }
                    Begun::Again => {}
                    Begun::Problem(problem) => {
                        course.problem = Some(problem.clone());
                        course.asked = false;
                    }
                }
            }
            Note::Accepted { task, taken } => {
                let mut courses = batches.iter_mut().flat_map(|it| it.courses.values_mut());
                if let Some(course) = courses.find(|it| it.task.as_ref() == Some(task)) {
                    course.taken = Some(taken.clone());
                }
            }
        }
    }
}
