//! What GitHub shows on the first page of a repository, and the pictures in it.

use base64::Engine;
use base64::prelude::BASE64_STANDARD;
use owo_git_domain::readme::language;
use reqwest::Method;
use reqwest::header::{ACCEPT, HeaderMap, HeaderValue};
use serde::Serialize;

use super::{GitHub, Place, in_path, text};
use crate::error::{EngineError, Result};

/// A picture in a text, not a film.
const MAX_BYTES: u64 = 20_000_000;

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Readme {
    /// GitHub also finds it in `docs` and `.github`.
    pub path: String,
    pub text: String,
    pub language: Option<String>,
    /// The translations of GitHub's default README.
    pub others: Vec<ReadmeLanguage>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct ReadmeLanguage {
    pub path: String,
    pub language: String,
}

impl GitHub {
    /// Reads the default README, or a translation listed in the same directory.
    /// Only a default read can return `None`.
    pub async fn readme(&self, place: &Place, path: Option<&str>) -> Result<Option<Readme>> {
        let request = self.at(Method::GET, place, "/readme");
        let found = match self.read(request).await {
            Err(error) if error.code == "github_not_found" => {
                return path.map_or(Ok(None), |path| Err(EngineError::new("bad_path", path)));
            }
            found => found?,
        };
        let default_path = found["path"]
            .as_str()
            .filter(|path| !path.is_empty())
            .ok_or_else(|| EngineError::code("github_failed"))?;
        if let Some(path) = path {
            let others = self.readme_languages(place, default_path).await?;
            let listed = others
                .iter()
                .find(|other| other.path == path)
                .ok_or_else(|| EngineError::new("bad_path", path))?;
            let bytes = self.file(place, &listed.path).await?;
            return Ok(Some(Readme {
                path: listed.path.clone(),
                language: Some(listed.language.clone()),
                text: String::from_utf8_lossy(&bytes).into_owned(),
                others,
            }));
        }

        // Broken into lines, as in a mail.
        let mut content = text(&found["content"]);
        content.retain(|letter| !letter.is_ascii_whitespace());
        let bytes = BASE64_STANDARD
            .decode(content)
            .map_err(|error| EngineError::new("github_failed", error.to_string()))?;
        let (_, filename) = split_readme(default_path);
        let others = self
            .readme_languages(place, default_path)
            .await
            .unwrap_or_default();
        Ok(Some(Readme {
            language: language(filename),
            path: default_path.to_owned(),
            text: String::from_utf8_lossy(&bytes).into_owned(),
            others,
        }))
    }

    async fn readme_languages(&self, place: &Place, readme: &str) -> Result<Vec<ReadmeLanguage>> {
        let (folder, _) = split_readme(readme);
        let location = match folder {
            None => "/contents".to_owned(),
            Some(folder) => contents_path(folder)?,
        };
        // GitHub lists at most 1,000 directory entries in a single response.
        let answer = self.read(self.at(Method::GET, place, &location)).await?;
        let entries = answer
            .as_array()
            .ok_or_else(|| EngineError::code("github_failed"))?;
        let mut others: Vec<_> = entries
            .iter()
            .filter_map(|entry| {
                let path = entry["path"].as_str()?;
                let (parent, name) = split_readme(path);
                if parent != folder
                    || path == readme
                    || entry["type"].as_str() != Some("file")
                    || !entry["submodule_git_url"].is_null()
                {
                    return None;
                }
                Some(ReadmeLanguage {
                    path: path.to_owned(),
                    language: language(name)?,
                })
            })
            .collect();
        others.sort_by(|left, right| left.path.cmp(&right.path));
        Ok(others)
    }

    /// The bytes of a file on the default branch.
    pub async fn file(&self, place: &Place, path: &str) -> Result<Vec<u8>> {
        let location = contents_path(path)?;
        let raw = HeaderValue::from_static("application/vnd.github.raw+json");
        let request = self
            .at(Method::GET, place, &location)
            .headers(HeaderMap::from_iter([(ACCEPT, raw)]));
        let mut response = self.send(request).await?;
        let mut bytes = Vec::new();
        while let Some(piece) = response.chunk().await.map_err(super::connection_error)? {
            bytes.extend_from_slice(&piece);
            if bytes.len() as u64 > MAX_BYTES {
                return Err(EngineError::new("too_large", path));
            }
        }
        Ok(bytes)
    }
}

fn split_readme(path: &str) -> (Option<&str>, &str) {
    path.rsplit_once('/')
        .map_or((None, path), |(folder, name)| (Some(folder), name))
}

fn contents_path(path: &str) -> Result<String> {
    // Repository paths must not lead to another part of the GitHub API.
    if path.split('/').any(|part| matches!(part, "" | "." | "..")) {
        return Err(EngineError::new("bad_path", path));
    }
    Ok(format!("/contents/{}", in_path(path)))
}
