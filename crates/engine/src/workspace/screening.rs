//! Keeps secrets out of commits and pushes. The service checks every time, so
//! no part of the interface can forget it.

use std::collections::BTreeMap;
use std::path::Path;

use owo_git_domain::rehearsal::{Trace, Traces};
use owo_git_domain::secrets::{Found, Kind, Level, Report, Service, hint};
use serde::{Deserialize, Serialize};

use super::Workspace;
use super::board::now;
use super::wiki::WikiPlace;
use crate::error::{EngineError, Result};
use crate::git::{Git, Wish};
pub(super) use crate::keyed::digest;
use crate::keyed::new_key;
use crate::store::{new_entry, read_json, write_json};
use crate::true_path::real;

const MARKS: &str = "not-secret.json";
/// Name of the key in the store for secrets.
const KEY: &str = "secret-marks";
/// Stands in the list of what the user accepts if nothing could be checked.
const UNCHECKED: &str = "unchecked";
/// More places than this do not help with a question about a command.
const MOST_TRACES: usize = 20;

/// What is about to happen.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(tag = "before", rename_all = "snake_case", deny_unknown_fields)]
pub enum Before {
    Commit,
    Amend,
    Push,
    PushTags {
        names: Vec<String>,
        /// The main one if none is named.
        #[serde(default)]
        remote: Option<String>,
    },
    CommitWiki {
        place: WikiPlace,
    },
    PushWiki,
    /// Only this file.
    CommitFile {
        path: String,
    },
    /// Taking over what a task did in a folder of its own.
    Task {
        task: String,
    },
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Finding {
    /// The same secret in the same file has the same id.
    pub id: String,
    pub commit: Option<String>,
    pub path: String,
    /// None if the whole file is meant.
    pub line: Option<usize>,
    pub level: Level,
    pub kind: Kind,
    pub service: Service,
    /// The first letters of a long key. Never the secret.
    pub hint: String,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize)]
pub struct Screening {
    pub findings: Vec<Finding>,
    /// Further ones that are not in the list.
    pub more: usize,
    /// Files with settings that could not be read as text.
    pub unread: Vec<String>,
    /// Nothing could be checked. That is not the same as nothing found.
    pub failed: bool,
}

/// Something the user said is not a secret.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Mark {
    pub id: String,
    pub path: String,
    pub kind: Kind,
    #[serde(default)]
    pub at: String,
}

/// By project.
#[derive(Debug, Default, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Marks {
    projects: BTreeMap<String, Vec<Mark>>,
}

impl Workspace {
    /// What the user should see before a commit or a push.
    pub async fn look_for_secrets(&self, id: &str, before: &Before) -> Result<Screening> {
        let report = match before {
            Before::Commit => self.git(id)?.screen_staged(false).await,
            Before::Amend => self.git(id)?.screen_staged(true).await,
            Before::Push => self.git(id)?.screen_unpushed(None, None).await,
            Before::PushTags { names, remote } => {
                let git = self.git(id)?;
                git.screen_unpushed(Some(names), remote.as_deref()).await
            }
            Before::CommitWiki { place } => {
                let shelf = self.shelf(id, *place).await?;
                shelf.git.screen_folder(&shelf.folder).await
            }
            Before::CommitFile { path } => self.git(id)?.screen_folder(path).await,
            Before::PushWiki => {
                let shelf = self.shelf(id, WikiPlace::Github).await?;
                // The first time, it only comes from there.
                if !shelf.git.path().join(".git").exists() {
                    return Ok(Screening::default());
                }
                shelf.git.screen_unpushed(None, None).await
            }
            Before::Task { task } => match self.task_tree(id, task)? {
                Some(folder) => Git::new(folder).screen_folder("").await,
                None => return Ok(Screening::default()),
            },
        };
        match report {
            Ok(report) => self.screening(id, report).await,
            Err(error) => {
                tracing::warn!(code = error.code, "secrets not checked");
                Ok(Screening {
                    failed: true,
                    ..Screening::default()
                })
            }
        }
    }

    /// Refuses to go on with anything the user has not seen and accepted.
    pub(super) async fn stop_secrets(
        &self,
        id: &str,
        before: &Before,
        accepted: &[String],
    ) -> Result<()> {
        let screening = self.look_for_secrets(id, before).await?;
        let unknown = |id: &str| !accepted.iter().any(|known| known == id);
        if screening.failed && unknown(UNCHECKED) {
            return Err(EngineError::code("secrets_unchecked"));
        }
        let open = screening.findings.iter().filter(|one| unknown(&one.id));
        match open.count() {
            0 => Ok(()),
            count => Err(EngineError::new("secrets_found", count.to_string())),
        }
    }

    /// What commands of an agent or a model would commit or push. The user sees
    /// it with the question about them.
    pub(super) async fn traces(&self, id: &str, git: &Git, wishes: &[Wish]) -> Option<Traces> {
        let found = match git.screen_wishes(wishes).await {
            Ok(report) => self.screening(id, report).await,
            Err(error) => Err(error),
        };
        let found = found.unwrap_or_else(|error| {
            tracing::warn!(code = error.code, "secrets not checked");
            Screening {
                failed: true,
                ..Screening::default()
            }
        });
        if found.findings.is_empty() && !found.failed {
            return None;
        }
        let more = found.more + found.findings.len().saturating_sub(MOST_TRACES);
        let places = found.findings.into_iter().take(MOST_TRACES);
        let places = places.map(|one| Trace {
            path: one.path,
            line: one.line,
            kind: one.kind,
        });
        Some(Traces {
            places: places.collect(),
            more,
            failed: found.failed,
        })
    }

    /// For the Git hook: `index` is what Git is about to commit. The folder can
    /// be one the program does not know.
    pub async fn secrets_in_index(
        &self,
        root: &Path,
        index: Option<&Path>,
    ) -> Result<Vec<Finding>> {
        let git = Git::new(root).with_index(index.map(Path::to_path_buf));
        let report = git.screen_staged(false).await?;
        let id = new_entry(&real(root)).id;
        Ok(self.screening(&id, report).await?.findings)
    }

    pub fn not_secret(&self, id: &str) -> Result<Vec<Mark>> {
        let id = self.project_id(id);
        Ok(self.marks()?.projects.remove(&id).unwrap_or_default())
    }

    /// Remembers that these are not secrets.
    pub async fn mark_not_secret(&self, id: &str, new: Vec<Mark>) -> Result<()> {
        let id = self.project(id)?.id;
        let _guard = self.marks_lock.lock().await;
        let mut marks = self.marks()?;
        let known = marks.projects.entry(id).or_default();
        for mark in new {
            if !known.iter().any(|one| one.id == mark.id) {
                known.push(Mark { at: now(), ..mark });
            }
        }
        self.save_marks(&marks)
    }

    pub async fn mark_secret_again(&self, id: &str, ids: &[String]) -> Result<()> {
        let id = self.project_id(id);
        let _guard = self.marks_lock.lock().await;
        let mut marks = self.marks()?;
        if let Some(known) = marks.projects.get_mut(&id) {
            known.retain(|mark| !ids.contains(&mark.id));
        }
        self.save_marks(&marks)
    }

    fn marks(&self) -> Result<Marks> {
        Ok(read_json(&self.home.data.join(MARKS))?.unwrap_or_default())
    }

    fn save_marks(&self, marks: &Marks) -> Result<()> {
        write_json(&self.home.data.join(MARKS), marks)
    }

    async fn screening(&self, id: &str, report: Report) -> Result<Screening> {
        if report.found.is_empty() {
            return Ok(Screening {
                unread: report.unread,
                ..Screening::default()
            });
        }
        let key = self.marks_key().await?;
        let known = self.not_secret(id)?;
        let mut findings: Vec<Finding> = report
            .found
            .iter()
            .map(|found| finding(&key, found))
            .filter(|one| !known.iter().any(|mark| mark.id == one.id))
            .collect();
        findings.sort_by_key(|one| std::cmp::Reverse(one.level));
        Ok(Screening {
            findings,
            more: report.more,
            unread: report.unread,
            failed: false,
        })
    }

    /// Made once for this computer. A plain digest of a weak password could be
    /// guessed; with this key, the file with the marks says nothing.
    pub(super) async fn marks_key(&self) -> Result<Vec<u8>> {
        let _guard = self.marks_lock.lock().await;
        // A new key would make all marks invalid, so only if there is certainly none.
        if let Some((key, _)) = self.secrets.get(KEY).await? {
            return Ok(key.into_bytes());
        }
        let key = new_key()?;
        self.secrets.set(KEY, &key).await?;
        Ok(key.into_bytes())
    }
}

fn finding(key: &[u8], found: &Found) -> Finding {
    Finding {
        id: digest(key, &[&found.path, &found.secret]),
        commit: found.commit.clone(),
        path: found.path.clone(),
        line: (found.line > 0).then_some(found.line),
        level: found.level,
        kind: found.kind,
        service: found.service,
        hint: hint_of(found),
    }
}

pub(super) fn hint_of(found: &Found) -> String {
    match found.kind {
        Kind::File | Kind::PrivateKey => String::new(),
        _ => hint(&found.secret),
    }
}
