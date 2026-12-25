//! What agents may use of this program (ADR-0024). Everything only reads,
//! except for `approve`, which asks the user.

use std::path::Path;
use std::sync::Arc;

use owo_git_domain::model::{AiPolicy, RepoEntry};
use owo_git_domain::prompt::{MAX_CONTEXT_CHARS, limit};
use owo_git_domain::redact::Masked;
use owo_git_domain::task::Permission;
use owo_git_domain::visits::Visitor;
use serde_json::{Value, json};

use super::assistant::facts;
use super::tasks::Task;
use super::{Workspace, lock};
use crate::agents::subject;
use crate::error::{EngineError, Result};
use crate::git::Git;

pub struct Tool {
    pub name: &'static str,
    pub about: &'static str,
    pub arguments: &'static [Argument],
}

pub struct Argument {
    pub name: &'static str,
    pub about: &'static str,
    pub kind: Kind,
    pub needed: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    Text,
    Number,
    Flag,
}

impl Tool {
    /// What the arguments look like, as a JSON schema.
    pub fn schema(&self) -> Value {
        let fields = self.arguments.iter().map(|argument| {
            let kind = match argument.kind {
                Kind::Text => "string",
                Kind::Number => "integer",
                Kind::Flag => "boolean",
            };
            let field = json!({ "type": kind, "description": argument.about });
            (argument.name.to_owned(), field)
        });
        let needed = self.arguments.iter().filter(|argument| argument.needed);
        let needed: Vec<&str> = needed.map(|argument| argument.name).collect();
        json!({ "type": "object", "properties": fields.collect::<serde_json::Map<_, _>>(),
            "required": needed, "additionalProperties": false })
    }
}

/// Those an agent may use without asking, because they change nothing.
pub(super) const FREE_TOOLS: [&str; 6] = [
    "project_status",
    "preview_integration",
    "conflicts",
    "board",
    "ci_runs",
    "ci_log",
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
        arguments: &[Argument {
            name: "source",
            about: "Branch to bring in, such as origin/main",
            kind: Kind::Text,
            needed: true,
        }],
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
        arguments: &[Argument {
            name: "job",
            about: "Number of the job, from ci_runs",
            kind: Kind::Text,
            needed: true,
        }],
    },
];

/// Who uses a tool.
#[derive(Clone)]
pub enum Caller {
    /// An agent that works on a task. It only sees its own project.
    Task(TaskCaller),
    /// A program the user has connected. It names the folder it works in.
    Outside(Visitor),
}

#[derive(Clone)]
pub struct TaskCaller(Arc<super::tasks::Live>);

impl Workspace {
    /// The task a token was made for, while its agent runs.
    pub fn task_caller(&self, token: &str) -> Option<Caller> {
        let live = self.tasks.of_token(token)?;
        Some(Caller::Task(TaskCaller(live)))
    }

    pub async fn use_tool(&self, caller: &Caller, name: &str, input: &Value) -> Result<String> {
        match caller {
            Caller::Task(TaskCaller(live)) if name == "approve" => self.approve(live, input).await,
            Caller::Task(TaskCaller(live)) => {
                let task = lock(&live.task).clone();
                let repo = self.repo(&live.project())?;
                let own = repo.path.clone().into();
                let folder = task.tree.map_or(own, |tree| tree.folder);
                self.look(&repo, &Git::new(folder), name, input).await
            }
            Caller::Outside(visitor) => {
                let folder = Path::new(input["folder"].as_str().unwrap_or_default());
                let (repo, place) = self.place_around(folder).unzip();
                let refused = self.refuses_outside(repo.as_ref());
                let call = self.note_visit(visitor, repo.as_ref(), name, refused);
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
        let argument = |name: &str| input[name].as_str().unwrap_or_default();
        let answer = match name {
            "project_status" => {
                let (status, operation) = tokio::try_join!(git.status(), git.operation())?;
                json!({ "project": repo.name, "status": status, "operation": operation })
            }
            "preview_integration" => facts(&git.preview(argument("source")).await?),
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
                let open = cards.filter(|shown| {
                    let hidden = shown.card.merged_into.is_some();
                    !hidden && shown.card.stage.is_open()
                });
                let cards = open.map(|shown| {
                    let (card, importance) = (shown.card, shown.weight);
                    json!({ "title": card.title, "note": card.note, "stage": card.stage,
                        "labels": card.labels, "importance": importance,
                        "open_steps": card.open_steps })
                });
                Value::Array(cards.collect())
            }
            "ci_runs" => self.ci_runs(&repo.id).await?,
            "ci_log" => {
                let job = match input["job"].as_u64() {
                    Some(job) => Ok(job),
                    None => argument("job").parse(),
                };
                let job = job.map_err(|_| EngineError::new("bad_request", "job"))?;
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

    /// Why an agent outside of this program gets nothing.
    fn refuses_outside(&self, repo: Option<&RepoEntry>) -> Option<&'static str> {
        if self.visits_paused() {
            return Some("agents_paused");
        }
        match repo {
            None => Some("unknown_project"),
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
    async fn approve(&self, live: &super::tasks::Live, input: &Value) -> Result<String> {
        let name = input["tool_name"].as_str().unwrap_or("tool");
        let id = input["tool_use_id"].as_str().unwrap_or(name);
        let task: Task = live.task();
        let refuse = |why: &str| json!({ "behavior": "deny", "message": why }).to_string();
        if task.permission == Permission::Plan {
            return Ok(refuse("The user reads the plan first. Stop here."));
        }
        let command = input["input"]["command"].as_str().unwrap_or_default();
        if name == "Bash" && self.is_asked_later(live, command) {
            return Ok(json!({ "behavior": "allow" }).to_string());
        }
        if live.ask(id, name, subject(&input["input"])).await? {
            Ok(json!({ "behavior": "allow" }).to_string())
        } else {
            Ok(refuse("The user said no."))
        }
    }
}

/// Tells an agent what to repair in its call.
fn check_call(name: &str, input: &Value) -> Result<()> {
    let wrong = |why: String| Err(EngineError::new("bad_request", why));
    let Some(tool) = TOOLS.iter().find(|tool| tool.name == name) else {
        let names: Vec<&str> = TOOLS.iter().map(|tool| tool.name).collect();
        return wrong(format!(
            "there is no tool \"{name}\", only {}",
            names.join(", ")
        ));
    };
    for argument in tool.arguments.iter().filter(|argument| argument.needed) {
        let given = &input[argument.name];
        if given.is_null() || given == "" {
            return wrong(format!(
                "\"{}\" is missing: {}",
                argument.name, argument.about
            ));
        }
    }
    Ok(())
}

/// For a model or an agent. Contains no secrets.
pub fn explain(error: &EngineError) -> String {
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
