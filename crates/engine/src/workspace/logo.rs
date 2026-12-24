//! The picture of a project.

use std::path::Path;

use owo_git_domain::logo::{find_logos, is_image, main_ending};
use owo_git_domain::model::LogoChoice;
use serde::Serialize;

use super::Workspace;
use crate::error::{EngineError, Result};

const MAX_BYTES: u64 = 1_000_000;
const MAX_FILES: usize = 50_000;

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct ProjectLogo {
    /// Files that look like a logo, best first.
    pub candidates: Vec<String>,
    /// The file to show. `None`: use the icon of the language.
    pub path: Option<String>,
    /// Several designs were found and the user has not chosen yet.
    pub undecided: bool,
    /// Most frequent file ending, such as `rs`.
    pub language: Option<String>,
}

pub struct Picture {
    pub media_type: &'static str,
    pub bytes: Vec<u8>,
}

impl Workspace {
    pub async fn logo(&self, id: &str) -> Result<ProjectLogo> {
        let repo = self.repo(id)?;
        let files = self.git(id)?.tracked_files(MAX_FILES).await?;
        let candidates = find_logos(files.iter().map(String::as_str));
        let first = candidates.first().cloned();
        let root = Path::new(&repo.path);
        let path = match repo.logo {
            LogoChoice::Language => None,
            // A chosen file can disappear with a new commit.
            LogoChoice::File { path } if root.join(&path).is_file() => Some(path),
            LogoChoice::File { .. } | LogoChoice::Auto => first,
        };
        Ok(ProjectLogo {
            undecided: self.repo(id)?.logo == LogoChoice::Auto && candidates.len() > 1,
            language: main_ending(files.iter().map(String::as_str)),
            candidates,
            path,
        })
    }

    /// Reads a picture inside the project, and nothing else.
    pub async fn logo_picture(&self, id: &str, path: &str) -> Result<Picture> {
        let repo = self.repo(id)?;
        let missing = || EngineError::new("unknown_logo", path);
        if !is_image(path) {
            return Err(missing());
        }
        let root = tokio::fs::canonicalize(&repo.path).await?;
        // Resolves links, which could lead out of the project.
        let file = tokio::fs::canonicalize(root.join(path)).await;
        let file = file.map_err(|_| missing())?;
        let info = tokio::fs::metadata(&file).await?;
        if !file.starts_with(&root) || !info.is_file() || info.len() > MAX_BYTES {
            return Err(missing());
        }
        let ending = path.rsplit('.').next().unwrap_or_default().to_lowercase();
        Ok(Picture {
            media_type: match ending.as_str() {
                "svg" => "image/svg+xml",
                "png" => "image/png",
                "webp" => "image/webp",
                "ico" => "image/x-icon",
                _ => "image/jpeg",
            },
            bytes: tokio::fs::read(&file).await?,
        })
    }
}
