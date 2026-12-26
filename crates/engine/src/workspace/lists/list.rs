//! One to-do list of a project: what is in it, and adding lines in a way that
//! can be taken back.

use std::collections::BTreeMap;
use std::path::Path;

use owo_git_domain::board::insertion::{Insertion, insertion};
use owo_git_domain::board::lines::stamp;
use owo_git_domain::board::shelf::{Candidate, candidates};
use owo_git_domain::board::writing::{HEADING, Task, known, moved, written};
use owo_git_domain::board::{Finding, paper};

use super::super::papers::read_text;
use super::TaskPlace;
use crate::error::{EngineError, Result};
use crate::git::Git;

/// A list as it is now.
pub(super) struct List {
    file: Candidate,
    pub(super) place: TaskPlace,
    text: String,
    pub(super) findings: Vec<Finding>,
}

/// What the board has to know about lines that were just written.
#[derive(Default)]
pub(super) struct Written {
    pub(super) found: Vec<Finding>,
    /// Lines with the same words as a new one can get another id.
    pub(super) moved: BTreeMap<String, String>,
    /// Everything that the list says now.
    pub(super) all: Vec<Finding>,
}

/// The lines that were just written, to take them out again.
pub(super) struct Undo {
    path: String,
    created: Option<String>,
    first: usize,
    old: Vec<String>,
    new: Vec<String>,
}

impl List {
    pub(super) async fn open(git: &Git, place: TaskPlace) -> Result<Self> {
        let file = candidates(std::slice::from_ref(&place.path)).pop();
        let file = file.ok_or_else(|| EngineError::code("bad_request"))?;
        let text = match place.exists {
            true => read_text(&git.path().join(&place.path)).await?.0,
            false => HEADING.to_owned(),
        };
        let findings = paper::read(&file, &text, |_| String::new());
        Ok(List {
            file,
            place,
            text,
            findings,
        })
    }

    /// Empty if there is no such file yet.
    pub(super) fn stamp(&self) -> String {
        match self.place.exists {
            true => stamp(&self.text),
            false => String::new(),
        }
    }

    /// What is new, and what the list has already.
    pub(super) fn sort_out(&self, tasks: Vec<Task>) -> (Vec<Task>, Vec<(Task, &Finding)>) {
        let (mut fresh, mut same) = (Vec::new(), Vec::new());
        for task in tasks {
            match known(&self.file, &self.findings, &task) {
                Some(finding) => same.push((task, finding)),
                None => fresh.push(task),
            }
        }
        (fresh, same)
    }

    /// The new lines, and what the board will read in them.
    pub(super) fn with(&self, tasks: &[Task]) -> Result<(Insertion, Vec<Finding>)> {
        let new = insertion(&self.text, tasks);
        let mut lines: Vec<&str> = self.text.lines().collect();
        lines.splice(new.after..new.after, new.lines.iter().map(String::as_str));
        let findings = paper::read(&self.file, &lines.join("\n"), |_| String::new());
        let found = written(&findings, &new.tasks);
        let found = found.ok_or_else(|| EngineError::new("list_full", &self.place.path))?;
        Ok((new, found))
    }

    pub(super) async fn write(&self, git: &Git, tasks: &[Task]) -> Result<(Undo, Written)> {
        let (new, expected) = self.with(tasks)?;
        let path = self.place.path.clone();
        // The line above shows that this is still the right place.
        let above = new.after.checked_sub(1);
        let above = above.and_then(|index| self.text.lines().nth(index));
        let old: Vec<String> = above.map(str::to_owned).into_iter().collect();
        let mut undo = Undo {
            path,
            created: None,
            first: new.after.max(1),
            new: [&old[..], &new.lines].concat(),
            old,
        };
        if self.place.exists {
            let (old, new) = (&undo.old, &undo.new);
            git.edit_unchanged(&undo.path, &self.text, undo.first, old, new)
                .await?;
        } else {
            let text = format!("{}{}\n", self.text, new.lines.join("\n"));
            git.create_file(&undo.path, &text).await?;
            undo.created = Some(text);
        }
        match self.read_again(git.path(), &new).await {
            Some(now) if same_ids(&now.found, &expected) => Ok((undo, now)),
            _ => {
                let path = undo.path.clone();
                undo.carry_out(git).await;
                Err(EngineError::new("file_changed", path))
            }
        }
    }

    async fn read_again(&self, project: &Path, new: &Insertion) -> Option<Written> {
        let text = read_text(&project.join(&self.place.path)).await.ok()?.0;
        let findings = paper::read(&self.file, &text, |_| String::new());
        Some(Written {
            found: written(&findings, &new.tasks)?,
            moved: moved(&self.findings, &findings, new),
            all: findings,
        })
    }
}

fn same_ids(found: &[Finding], expected: &[Finding]) -> bool {
    let ids = |findings: &[Finding]| -> Vec<String> {
        findings.iter().map(|one| one.id.clone()).collect()
    };
    ids(found) == ids(expected)
}

impl Undo {
    pub(super) async fn carry_out(self, git: &Git) {
        let done = match &self.created {
            Some(text) => git.delete_file(&self.path, text).await,
            None => {
                git.edit_lines(&self.path, self.first, &self.new, &self.old)
                    .await
            }
        };
        // Then somebody else has changed the lines, and they stay.
        if let Err(error) = done {
            tracing::warn!(code = error.code, "new lines were not taken out again");
        }
    }
}
