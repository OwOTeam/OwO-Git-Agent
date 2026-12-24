//! Runs of GitHub Actions, their jobs and logs.

use std::time::Duration;

use owo_git_domain::workflow::{LogLine, read_log};
use reqwest::{Method, Response, StatusCode, Url};
use serde::Serialize;
use serde_json::{Value, json};

use super::{
    GitHub, PAGE, Place, connection_error, in_path, list, maybe, number, page_of, refusal, text,
};
use crate::error::{EngineError, Result};

const LOG_TIMEOUT: Duration = Duration::from_secs(60);
/// The end of a log says what went wrong.
const LOG_BYTES: usize = 1_000_000;
const LOG_LINES: usize = 5000;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum RunState {
    Waiting,
    /// Somebody has to allow it on GitHub first.
    Approval,
    Running,
    Passed,
    Failed,
    Cancelled,
    Skipped,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Run {
    pub id: u64,
    pub workflow: String,
    pub title: String,
    pub branch: Option<String>,
    /// What started it, such as `push` or `workflow_dispatch`.
    pub event: String,
    pub state: RunState,
    pub number: u64,
    pub attempt: u64,
    pub commit: String,
    pub actor: String,
    pub started_at: String,
    pub updated_at: String,
    pub url: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct RunPage {
    pub runs: Vec<Run>,
    pub next_cursor: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct RunDetail {
    pub run: Run,
    pub jobs: Vec<Job>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Job {
    pub id: u64,
    pub name: String,
    pub state: RunState,
    pub started_at: Option<String>,
    pub completed_at: Option<String>,
    pub steps: Vec<Step>,
    pub url: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Step {
    pub number: u64,
    pub name: String,
    pub state: RunState,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct JobLog {
    pub lines: Vec<LogLine>,
    /// Only the end is here.
    pub truncated: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Workflow {
    pub id: u64,
    pub name: String,
    pub path: String,
    pub active: bool,
    /// Filled in from the file, because GitHub does not say it.
    pub by_hand: bool,
}

impl GitHub {
    pub async fn runs(
        &self,
        place: &Place,
        branch: Option<&str>,
        cursor: Option<&str>,
    ) -> Result<RunPage> {
        let page = page_of(cursor)?;
        let mut path = format!("/actions/runs?per_page={PAGE}&page={page}");
        if let Some(branch) = branch {
            path.push_str(&format!("&branch={}", in_path(branch)));
        }
        let answer = self.read(self.at(Method::GET, place, &path)).await?;
        let more = number(&answer["total_count"]) > u64::from(page) * u64::from(PAGE);
        Ok(RunPage {
            runs: list(&answer["workflow_runs"], run),
            next_cursor: more.then(|| (page + 1).to_string()),
        })
    }

    pub async fn run(&self, place: &Place, id: u64) -> Result<RunDetail> {
        let path = format!("/actions/runs/{id}");
        let jobs = format!("{path}/jobs?per_page=100");
        let (found, jobs) = tokio::try_join!(
            self.read(self.at(Method::GET, place, &path)),
            self.read(self.at(Method::GET, place, &jobs)),
        )?;
        Ok(RunDetail {
            run: run(&found),
            jobs: list(&jobs["jobs"], job),
        })
    }

    pub async fn job_log(&self, place: &Place, job: u64) -> Result<JobLog> {
        let path = format!("/actions/jobs/{job}/logs");
        let response = self.exchange(self.at(Method::GET, place, &path)).await?;
        if response.status() != StatusCode::FOUND {
            return match response.status().is_success() {
                true => read_end(response).await,
                false => Err(refusal(response).await),
            };
        }
        // The log lies with another provider. The address itself is the
        // permission, so the token must not go there.
        let target = response.headers().get("location");
        let target = target.and_then(|value| value.to_str().ok());
        let url = target.and_then(|value| Url::parse(value).ok());
        let safe = |url: &Url| url.scheme() == "https" || self.base_url.starts_with("http://127.");
        let url = url
            .filter(safe)
            .ok_or_else(|| EngineError::new("github_failed", "the log has no address"))?;
        let request = self.client.get(url).timeout(LOG_TIMEOUT);
        let response = self.exchange(request).await?;
        if !response.status().is_success() {
            return Err(EngineError::new(
                "github_failed",
                response.status().as_str(),
            ));
        }
        read_end(response).await
    }

    pub async fn rerun(&self, place: &Place, id: u64, only_failed: bool) -> Result<()> {
        let what = if only_failed {
            "rerun-failed-jobs"
        } else {
            "rerun"
        };
        let path = format!("/actions/runs/{id}/{what}");
        self.send(self.at(Method::POST, place, &path)).await?;
        Ok(())
    }

    pub async fn cancel_run(&self, place: &Place, id: u64) -> Result<()> {
        let path = format!("/actions/runs/{id}/cancel");
        self.send(self.at(Method::POST, place, &path)).await?;
        Ok(())
    }

    pub async fn workflows(&self, place: &Place) -> Result<Vec<Workflow>> {
        let request = self.at(Method::GET, place, "/actions/workflows?per_page=100");
        let answer = self.read(request).await?;
        Ok(list(&answer["workflows"], |item| Workflow {
            id: number(&item["id"]),
            name: text(&item["name"]),
            path: text(&item["path"]),
            active: item["state"] == "active",
            by_hand: false,
        }))
    }

    /// Returns the id of the new run.
    pub async fn start_workflow(&self, place: &Place, id: u64, branch: &str) -> Result<u64> {
        let path = format!("/actions/workflows/{id}/dispatches");
        let request = self.at(Method::POST, place, &path);
        let answer = self.read(request.json(&json!({ "ref": branch }))).await?;
        Ok(number(&answer["workflow_run_id"]))
    }
}

/// Reads everything but keeps only the end.
async fn read_end(mut response: Response) -> Result<JobLog> {
    let mut data: Vec<u8> = Vec::new();
    let mut truncated = false;
    while let Some(part) = response.chunk().await.map_err(connection_error)? {
        data.extend_from_slice(&part);
        // Twice the size, so that not every part moves the whole text.
        if data.len() > 2 * LOG_BYTES {
            data.drain(..data.len() - LOG_BYTES);
            truncated = true;
        }
    }
    let mut lines = read_log(&String::from_utf8_lossy(&data));
    if lines.len() > LOG_LINES {
        lines.drain(..lines.len() - LOG_LINES);
        truncated = true;
    }
    Ok(JobLog { lines, truncated })
}

fn run(value: &Value) -> Run {
    Run {
        id: number(&value["id"]),
        workflow: text(&value["name"]),
        title: text(&value["display_title"]),
        branch: maybe(&value["head_branch"]),
        event: text(&value["event"]),
        state: state(value),
        number: number(&value["run_number"]),
        attempt: number(&value["run_attempt"]),
        commit: text(&value["head_sha"]),
        actor: text(&value["triggering_actor"]["login"]),
        started_at: text(&value["run_started_at"]),
        updated_at: text(&value["updated_at"]),
        url: text(&value["html_url"]),
    }
}

fn job(value: &Value) -> Job {
    Job {
        id: number(&value["id"]),
        name: text(&value["name"]),
        state: state(value),
        started_at: maybe(&value["started_at"]),
        completed_at: maybe(&value["completed_at"]),
        steps: list(&value["steps"], |step| Step {
            number: number(&step["number"]),
            name: text(&step["name"]),
            state: state(step),
        }),
        url: text(&value["html_url"]),
    }
}

/// GitHub says in one field whether something is over and in another how it
/// ended. REST writes them in small letters, GraphQL in capitals.
pub(super) fn state(value: &Value) -> RunState {
    let read = |name: &str| text(&value[name]).to_lowercase();
    match (read("status").as_str(), read("conclusion").as_str()) {
        (_, "success") => RunState::Passed,
        (_, "failure" | "timed_out" | "startup_failure") => RunState::Failed,
        (_, "cancelled") => RunState::Cancelled,
        (_, "skipped" | "neutral" | "stale") => RunState::Skipped,
        // From a new contributor, or into an environment with rules. What only
        // stands in line is `queued`, `pending` or `requested`.
        (_, "action_required") | ("waiting", _) => RunState::Approval,
        ("in_progress", _) => RunState::Running,
        _ => RunState::Waiting,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_run_that_needs_approval_is_not_one_that_stands_in_line() {
        let of = |status: &str, conclusion: Option<&str>| {
            state(&serde_json::json!({ "status": status, "conclusion": conclusion }))
        };
        assert_eq!(of("waiting", None), RunState::Approval);
        assert_eq!(of("completed", Some("action_required")), RunState::Approval);
        for status in ["queued", "pending", "requested"] {
            assert_eq!(of(status, None), RunState::Waiting);
        }
        assert_eq!(of("IN_PROGRESS", None), RunState::Running);
        assert_eq!(of("COMPLETED", Some("STALE")), RunState::Skipped);
    }
}
