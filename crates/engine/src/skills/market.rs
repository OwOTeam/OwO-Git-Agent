//! The public registry skills.sh. It lists skills from public repositories.
//!
//! Its search is the one its own command line tool uses. It is not part of
//! the documented interface, so every answer is read with care.

use std::path::{Component, Path, PathBuf};
use std::time::Duration;

use owo_git_domain::skill::{SkillInfo, body, is_folder_name, read_skill};
use owo_git_domain::time::rfc3339;
use reqwest::{Client, Url};
use serde::Serialize;
use serde_json::{Value, json};

use crate::error::{EngineError, Result};
use crate::store::write_private;

pub const MARKET: &str = "https://skills.sh";
/// Written next to installed skills to remember where they came from.
pub(super) const RECORD: &str = ".owo-git-agent.json";
const TIMEOUT: Duration = Duration::from_secs(20);
const MOST_RESULTS: &str = "50";
const MOST_FILES: usize = 300;
const MOST_BYTES: usize = 5_000_000;

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct MarketSkill {
    /// `owner/repository/name`
    pub id: String,
    pub name: String,
    /// Owner of the repository: the closest thing to a developer.
    pub author: String,
    pub source: String,
    pub installs: u64,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct MarketSkillDetail {
    pub id: String,
    pub source: String,
    #[serde(flatten)]
    pub info: SkillInfo,
    pub text: String,
    pub files: Vec<String>,
    /// One per scanner. They can disagree, so none is left out.
    pub audits: Vec<Audit>,
    /// Changes when the content does.
    pub hash: String,
    #[serde(skip)]
    contents: Vec<(String, String)>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Audit {
    pub scanner: String,
    pub passed: bool,
    pub risk: Option<String>,
    pub summary: String,
}

pub struct Market {
    client: Client,
    base_url: String,
}

impl Market {
    pub fn new(base_url: &str) -> Result<Self> {
        let client = Client::builder()
            .timeout(TIMEOUT)
            .user_agent("owo-git-agent")
            .redirect(reqwest::redirect::Policy::none())
            .build()
            .map_err(connection_error)?;
        Ok(Market {
            client,
            base_url: base_url.trim_end_matches('/').to_owned(),
        })
    }

    pub async fn search(&self, words: &str) -> Result<Vec<MarketSkill>> {
        let words = words.trim();
        if words.chars().count() < 2 {
            return Ok(Vec::new());
        }
        let answer = self
            .get(&["api", "search"], &[("q", words), ("limit", MOST_RESULTS)])
            .await?;
        let list = answer["skills"]
            .as_array()
            .ok_or_else(|| EngineError::code("market_bad_answer"))?;
        let skills = list.iter().filter_map(|item| {
            let id = item["id"].as_str()?;
            let [owner, repository, _] = parts(id).ok()?;
            Some(MarketSkill {
                id: id.to_owned(),
                name: item["name"].as_str().unwrap_or(id).to_owned(),
                author: owner.to_owned(),
                source: format!("{owner}/{repository}"),
                installs: item["installs"].as_u64().unwrap_or_default(),
            })
        });
        Ok(skills.collect())
    }

    /// Loads the whole skill, so that it can be read before it is installed.
    pub async fn detail(&self, id: &str) -> Result<MarketSkillDetail> {
        let [owner, repository, name] = parts(id)?;
        let path = ["api", "download", owner, repository, name];
        let (files, audits) = tokio::join!(self.get(&path, &[]), self.audits(id));
        let answer = files?;
        let mut contents = Vec::new();
        let mut size = 0;
        for file in answer["files"].as_array().into_iter().flatten() {
            let (Some(path), Some(text)) = (file["path"].as_str(), file["contents"].as_str())
            else {
                return Err(EngineError::code("market_bad_answer"));
            };
            size += text.len();
            if !is_plain_path(path) || contents.len() >= MOST_FILES || size > MOST_BYTES {
                return Err(EngineError::new("market_bad_answer", path));
            }
            contents.push((path.to_owned(), text.to_owned()));
        }
        let main = contents.iter().find(|(path, _)| path == "SKILL.md");
        let (_, text) = main.ok_or_else(|| EngineError::new("skill_unreadable", id))?;
        let mut info = read_skill(text, name);
        info.author = info.author.or_else(|| Some(owner.to_owned()));
        Ok(MarketSkillDetail {
            id: id.to_owned(),
            source: format!("{owner}/{repository}"),
            info,
            text: body(text).to_owned(),
            files: contents.iter().map(|(path, _)| path.clone()).collect(),
            audits,
            hash: answer["hash"].as_str().unwrap_or_default().to_owned(),
            contents,
        })
    }

    /// Without an answer there are simply no reports; the interface says so.
    async fn audits(&self, id: &str) -> Vec<Audit> {
        let mut path = vec!["api", "v1", "skills", "audit"];
        path.extend(id.split('/'));
        let answer = self.get(&path, &[]).await.unwrap_or_default();
        let audits = answer["audits"].as_array().into_iter().flatten();
        audits
            .filter_map(|audit| {
                let text = |key: &str| audit[key].as_str().map(str::to_owned);
                Some(Audit {
                    scanner: text("provider")?,
                    passed: audit["status"] == "pass",
                    risk: text("riskLevel").map(|risk| risk.to_lowercase()),
                    summary: text("summary").unwrap_or_default(),
                })
            })
            .collect()
    }

    async fn get(&self, path: &[&str], query: &[(&str, &str)]) -> Result<Value> {
        let mut url = Url::parse(&self.base_url).map_err(|_| EngineError::code("market_failed"))?;
        // Encodes each part, so a name cannot lead to another address.
        url.path_segments_mut()
            .map_err(|()| EngineError::code("market_failed"))?
            .pop_if_empty()
            .extend(path);
        if !query.is_empty() {
            url.query_pairs_mut().extend_pairs(query);
        }
        let started = std::time::Instant::now();
        let response = self.client.get(url).send().await;
        let response = response.map_err(connection_error)?;
        let status = response.status().as_u16();
        let milliseconds = started.elapsed().as_millis() as u64;
        tracing::info!(status, milliseconds, "skills.sh");
        match status {
            200 => response.json().await.map_err(|error| {
                EngineError::new("market_bad_answer", error.without_url().to_string())
            }),
            404 => Err(EngineError::code("unknown_skill")),
            429 => Err(EngineError::code("market_rate_limited")),
            _ => Err(EngineError::new("market_failed", status.to_string())),
        }
    }
}

fn parts(id: &str) -> Result<[&str; 3]> {
    let parts: Vec<&str> = id.split('/').collect();
    match parts[..] {
        [owner, repository, name] if parts.iter().all(|part| is_folder_name(part)) => {
            Ok([owner, repository, name])
        }
        _ => Err(EngineError::new("unknown_skill", id)),
    }
}

/// Stays inside the folder of the skill, on Windows too.
fn is_plain_path(path: &str) -> bool {
    let plain = Path::new(path)
        .components()
        .all(|part| matches!(part, Component::Normal(_)));
    plain && !path.is_empty() && !path.contains(['\\', ':', '\0'])
}

/// Either all folders get the skill or none.
pub(super) fn install(skill: &MarketSkillDetail, folders: &[PathBuf]) -> Result<()> {
    let [_, _, name] = parts(&skill.id)?;
    if let Some(folder) = folders
        .iter()
        .find(|folder| std::fs::symlink_metadata(folder.join(name)).is_ok())
    {
        let path = folder.join(name).display().to_string();
        return Err(EngineError::new("skill_exists", path));
    }
    let mut ready = Vec::new();
    for folder in folders {
        std::fs::create_dir_all(folder)?;
        // Prepared next to its place, so an incomplete skill is never seen.
        let prepared = tempfile::Builder::new()
            .prefix(".owo-new-")
            .tempdir_in(folder)?;
        for (path, text) in &skill.contents {
            let file = prepared.path().join(path);
            if let Some(parent) = file.parent() {
                std::fs::create_dir_all(parent)?;
            }
            // Plain files without permission to be run.
            std::fs::write(file, text)?;
        }
        ready.push((folder, prepared));
    }
    for (folder, prepared) in ready {
        std::fs::rename(prepared.keep(), folder.join(name))?;
        remember(folder, name, skill)?;
    }
    Ok(())
}

fn remember(folder: &Path, name: &str, skill: &MarketSkillDetail) -> Result<()> {
    let file = folder.join(RECORD);
    let known = std::fs::read(&file).unwrap_or_default();
    let mut record: Value = serde_json::from_slice(&known)
        .ok()
        .filter(Value::is_object)
        .unwrap_or_else(|| json!({ "schema_version": 1, "skills": {} }));
    let now = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |time| time.as_secs() as i64);
    record["skills"][name] = json!({
        "source": skill.source,
        "hash": skill.hash,
        "installed_at": rfc3339(now),
    });
    let text = serde_json::to_vec_pretty(&record)
        .map_err(|error| EngineError::new("io_failed", error.to_string()))?;
    write_private(&file, &text)
}

fn connection_error(error: reqwest::Error) -> EngineError {
    EngineError::new("market_unreachable", error.without_url().to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn paths_stay_in_the_folder() {
        assert!(is_plain_path("scripts/run.py"));
        for path in ["", "../x", "/etc/x", "a/../../x", "C:\\x", "a\\..\\x"] {
            assert!(!is_plain_path(path), "{path}");
        }
        assert!(parts("a/b/c").is_ok());
        for id in ["a/b", "a/../c", "a/b/c/d", "a//c"] {
            assert!(parts(id).is_err(), "{id}");
        }
    }
}
