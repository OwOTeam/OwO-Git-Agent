//! What agents may use of this program (ADR-0024). Everything only reads,
//! except for permission requests, Git proposals and questions on copies.

mod conversations;
mod shape;

use std::path::Path;
use std::sync::Arc;

use owo_git_domain::model::{AiPolicy, RepoEntry};
use owo_git_domain::prompt::{MAX_CONTEXT_CHARS, limit};
use owo_git_domain::redact::Masked;
use owo_git_domain::task::Permission;
use owo_git_domain::visits::Visitor;
use serde_json::{Value, json};

pub use self::shape::Tool;
use self::shape::check_call;
pub(super) use self::shape::{Input, PATH, flag, list, number, text};
use super::assistant::facts;
use super::lookups::{COMMITS, DISK_USAGE, LINE_HISTORY, SHOW_COMMIT};
use super::quotas::QUOTAS;
use super::requests::{REQUEST, ToolTime};
use super::{Workspace, lock};
use crate::agents::subject;
use crate::error::{EngineError, Result};
use crate::git::Git;

/// Those an agent may use without asking, because they change nothing.
pub(super) const FREE_TOOLS: [&str; 13] = [
    "project_status",
    "preview_integration",
    "conflicts",
    "board",
    "ci_runs",
    "ci_log",
    "commits",
    "show_commit",
    "line_history",
    "disk_usage",
    "quotas",
    "talks",
    "talk",
];

pub const TOOLS: &[Tool] = &[
    Tool {
        name: "project_status",
        about: "Branch, uncommitted files, running Git operation and distance to the remote.",
        arguments: &[],
    },
    Tool {
        name: "preview_integration",
        about: "Rehearses merging and rebasing without touching any file, and recommends one of them with the reason.",
        arguments: &[text(
            "source",
            "Branch to bring in, such as origin/main",
            true,
        )],
    },
    Tool {
        name: "conflicts",
        about: "Files in conflict, and what the two sides are.",
        arguments: &[],
    },
    Tool {
        name: "board",
        about: "Open work of the project: ideas, planned, in progress, and what the user has to check. In the order the user chose. `importance` goes from 0 to 3.",
        arguments: &[],
    },
    Tool {
        name: "ci_runs",
        about: "Latest runs of GitHub Actions, with their failed jobs.",
        arguments: &[],
    },
    Tool {
        name: "ci_log",
        about: "End of the log of a job of GitHub Actions.",
        arguments: &[text("job", "Number of the job, from ci_runs", true)],
    },
    COMMITS,
    SHOW_COMMIT,
    LINE_HISTORY,
    DISK_USAGE,
    QUOTAS,
    conversations::TALKS,
    conversations::TALK,
    conversations::ASK,
];

/// Only the user's quotas are independent of any project. Unknown tools
/// never prompt. The bridge needs this same distinction on disconnect.
pub fn reads_project(name: &str) -> bool {
    name == REQUEST.name || (name != QUOTAS.name && TOOLS.iter().any(|tool| tool.name == name))
}

/// Who uses a tool.
#[derive(Clone)]
pub enum Caller {
    /// An agent that works on a task. It only sees its own project.
    Task(TaskCaller),
    /// A program the user has connected. It names the folder it works in.
    Outside(Visitor),
}

#[derive(Clone)]
pub struct TaskCaller {
    live: Arc<super::tasks::Live>,
    connection: String,
    bridge: Option<Visitor>,
}

impl Caller {
    fn task(live: Arc<super::tasks::Live>, connection: String) -> Self {
        Self::Task(TaskCaller {
            live,
            connection,
            bridge: None,
        })
    }

    pub fn is_bridge(&self) -> bool {
        matches!(self, Self::Task(task) if task.bridge.is_some())
    }

    pub fn connection(&self) -> &str {
        match self {
            Self::Outside(visitor) => &visitor.connection,
            Self::Task(task) => &task.connection,
        }
    }

    /// A program started inside a task can open its own stdio bridge.
    /// Keep its temporary grants separate from the task's direct calls.
    pub fn in_bridge(mut self, mut visitor: Visitor) -> Self {
        if let Self::Task(task) = &mut self
            && !visitor.connection.is_empty()
        {
            task.connection.push('/');
            task.connection.push_str(&visitor.connection);
            visitor.connection.clone_from(&task.connection);
            task.bridge = Some(visitor);
        }
        self
    }
}

impl Workspace {
    pub fn bridge_caller(&self, token: &str, visitor: Visitor) -> Option<Caller> {
        if visitor.connection.is_empty() {
            return None;
        }
        let (live, connection) = self.tasks.bridge(token)?;
        Some(Caller::task(live, connection).in_bridge(visitor))
    }

    /// The task a token was made for, while its agent runs.
    pub fn task_caller(&self, token: &str) -> Option<Caller> {
        let (live, connection) = self.tasks.caller(token)?;
        Some(Caller::task(live, connection))
    }

    pub async fn use_tool(
        self: &Arc<Self>,
        caller: &Caller,
        name: &str,
        input: &Value,
    ) -> Result<String> {
        if matches!(name, "talks" | "talk" | "ask_talk") {
            return self.conversations(caller, name, input).await;
        }
        match caller {
            Caller::Task(task) if name == "approve" && task.bridge.is_none() => {
                self.approve(task, input).await
            }
            Caller::Task(TaskCaller { live, .. }) => {
                let task = lock(&live.task).clone();
                let repo = self.repo(&live.project())?;
                let own = repo.path.clone().into();
                let folder = task.tree.map_or(own, |tree| tree.folder);
                self.look(&repo, &Git::new(folder), name, input).await
            }
            Caller::Outside(visitor) if name == QUOTAS.name => {
                check_call(name, input)?;
                self.quotas_outside(visitor).await
            }
            Caller::Outside(visitor) => {
                let time = ToolTime::new();
                let folder = Path::new(input["folder"].as_str().unwrap_or_default());
                let (mut repo, mut place) = self.place_around(folder).unzip();
                let asks = name == REQUEST.name;
                let mut refused = self.refuses_outside(repo.as_ref(), visitor, asks);
                if refused == Some("ai_consent_needed")
                    && reads_project(name)
                    && let Some(project) = &repo
                {
                    refused = self.ask_to_read(&project.id, visitor, &time).await;
                    if refused.is_none() {
                        // A folder may now belong to another project, or to none.
                        let fresh = self
                            .place_around(folder)
                            .filter(|(now, _)| now.id == project.id);
                        (repo, place) = fresh.unzip();
                        refused = self.refuses_outside(repo.as_ref(), visitor, asks);
                    }
                }
                if asks
                    && refused.is_none()
                    && let (Some(repo), Some(place)) = (&repo, &place)
                {
                    let git = Git::new(&place.path);
                    return self
                        .request_git(visitor, repo, (git, folder), input, &time)
                        .await;
                }
                let call = self.note_visit(visitor, repo.as_ref(), folder, name, refused);
                let (repo, place) = match (repo.zip(place), refused) {
                    (Some(both), None) => both,
                    (None, Some("unknown_project")) => {
                        let folder = folder.display().to_string();
                        return Err(EngineError::new("unknown_project", folder));
                    }
                    (_, code) => return Err(EngineError::code(code.unwrap_or("unknown_project"))),
                };
                let answer = self.look(&repo, &Git::new(&place.path), name, input).await;
                call.ended(answer.is_err());
                answer
            }
        }
    }

    /// Answers one of `TOOLS`.
    pub(super) async fn look(
        &self,
        repo: &RepoEntry,
        git: &Git,
        name: &str,
        input: &Value,
    ) -> Result<String> {
        check_call(name, input)?;
        let input = Input(input);
        if let Some(answer) = self.look_into_records(&repo.id, git, name, input).await {
            return answer;
        }
        let answer = match name {
            "project_status" => {
                let (status, operation) = tokio::try_join!(git.status(), git.operation())?;
                json!({ "project": repo.name, "status": status, "operation": operation })
            }
            "preview_integration" => facts(&git.preview(input.need("source")?).await?),
            "conflicts" => {
                let found = git.conflicts().await?;
                if found.operation.is_none() && found.files.is_empty() {
                    // There are no two sides to explain.
                    json!({ "operation": null, "files": [] })
                } else {
                    json!(found)
                }
            }
            "board" => {
                let cards = self.board(&repo.id)?.cards.into_iter();
                let open = cards.filter(|shown| shown.card.stage.is_open());
                let cards = open.map(|shown| {
                    let (card, importance) = (shown.card, shown.weight);
                    json!({ "title": card.title, "note": card.note, "stage": card.stage,
                        "labels": card.labels, "importance": importance,
                        "open_steps": card.open_steps })
                });
                Value::Array(cards.collect())
            }
            "ci_runs" => self.ci_runs(&repo.id).await?,
            "quotas" => self.agent_quotas().await,
            "ci_log" => {
                let job = input.whole("job");
                let job = job.ok_or_else(|| EngineError::new("bad_request", "job"))? as u64;
                let (github, place) = self.on_github(&repo.id).await?;
                let log = github.job_log(&place, job).await?;
                let lines: Vec<_> = log.lines.into_iter().map(|line| line.text).collect();
                return Ok(safe_end(&lines.join("\n")));
            }
            _ => return Err(EngineError::new("bad_request", name)),
        };
        let text = serde_json::to_string_pretty(&answer).unwrap_or_default();
        Ok(limit(&Masked::default().mask(&text), MAX_CONTEXT_CHARS).0)
    }

    async fn ci_runs(&self, id: &str) -> Result<Value> {
        const MOST_RUNS: usize = 5;
        let (github, place) = self.on_github(id).await?;
        let page = github.runs(&place, None, None).await?;
        let mut runs = Vec::new();
        for run in page.runs.into_iter().take(MOST_RUNS) {
            let failed = run.state == crate::github::RunState::Failed;
            let jobs = if failed {
                let jobs = github.run(&place, run.id).await?.jobs.into_iter();
                jobs.filter(|job| job.state == crate::github::RunState::Failed)
                    .map(|job| json!({ "job": job.id.to_string(), "name": job.name }))
                    .collect()
            } else {
                Vec::new()
            };
            runs.push(
                json!({ "workflow": run.workflow, "title": run.title, "branch": run.branch,
                "state": run.state, "commit": run.commit, "failed_jobs": jobs }),
            );
        }
        Ok(Value::Array(runs))
    }

    /// The project a folder belongs to, and which of its folders: the innermost,
    /// if one lies in another.
    fn place_around(&self, folder: &Path) -> Option<(RepoEntry, RepoEntry)> {
        let trees = self.all_trees().into_iter().map(|tree| tree.project);
        let around = self.repos().into_iter().chain(trees);
        let around = around.filter(|repo| folder.starts_with(&repo.path));
        let place = around.max_by_key(|repo| repo.path.len())?;
        Some((self.project(&place.id).ok()?, place))
    }

    pub(super) fn is_listed(&self, folder: &Path) -> bool {
        self.place_around(folder).is_some()
    }

    /// Why an agent outside of this program gets nothing.
    fn refuses_outside(
        &self,
        repo: Option<&RepoEntry>,
        visitor: &Visitor,
        asks: bool,
    ) -> Option<&'static str> {
        if self.visits_paused() {
            return Some("agents_paused");
        }
        match repo {
            None => Some("unknown_project"),
            Some(repo) if asks && !self.may_ask(repo, visitor) => Some("agent_stopped"),
            // Most agents send what they read to a cloud.
            Some(repo) => match repo.ai_policy {
                AiPolicy::Allow => None,
                AiPolicy::Ask => Some("ai_consent_needed"),
                AiPolicy::LocalOnly => Some("ai_local_only"),
            },
        }
    }
}

impl Workspace {
    /// Claude Code asks here. The words of the answer are its own.
    async fn approve(&self, caller: &TaskCaller, input: &Value) -> Result<String> {
        let live = &caller.live;
        let name = input["tool_name"].as_str().unwrap_or("tool");
        let id = input["tool_use_id"].as_str().unwrap_or(name);
        let task = live.task();
        let refuse = |why: &str| json!({ "behavior": "deny", "message": why }).to_string();
        if task.permission == Permission::Plan {
            return Ok(refuse("The user reads the plan first. Stop here."));
        }
        let command = input["input"]["command"].as_str().unwrap_or_default();
        let connection = &caller.connection;
        if name == "Bash" && live.in_round(connection, |_| self.is_asked_later(live, command))? {
            return Ok(json!({ "behavior": "allow" }).to_string());
        }
        if live
            .ask(connection, id, name, subject(&input["input"]))
            .await?
        {
            Ok(json!({ "behavior": "allow" }).to_string())
        } else {
            Ok(refuse("The user said no."))
        }
    }
}

/// For a model or an agent. Contains no secrets.
pub fn explain(error: &EngineError) -> String {
    if error.code == "request_over" {
        return "The permission request expired. Do not ask again. You can point the user to Settings → Permissions.".into();
    }
    if error.code == "ai_consent_needed" {
        return "The user did not consent. Do not ask again. You can point them to Settings → Permissions.".into();
    }
    let message = owo_git_domain::codes::find(error.code).message;
    if error.detail.is_empty() {
        message.to_owned()
    } else {
        format!("{message}: {}", Masked::default().mask(&error.detail))
    }
}

/// The end of a log says what went wrong.
fn safe_end(text: &str) -> String {
    let text = Masked::default().mask(text);
    let letters = text.chars().count();
    text.chars()
        .skip(letters.saturating_sub(MAX_CONTEXT_CHARS))
        .collect()
}
