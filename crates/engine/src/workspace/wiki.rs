//! The wiki of a project: a folder inside the project, or the repository that
//! GitHub keeps for it. See ADR-0014.

use std::path::PathBuf;

use owo_git_domain::advice::Strategy;
use owo_git_domain::transfer::Kind;
use owo_git_domain::wiki::{PageKind, WikiPage, page, page_path, wiki_folders};
use serde::{Deserialize, Serialize};
use tokio::sync::OwnedMutexGuard;

use super::{Before, Workspace};
use crate::error::{EngineError, Result};
use crate::git::{ConfigScope, Git, Integration, OperationStep, Place, PushMode};
use crate::transfer::Peer;

/// GitHub itself shows no more than 5000 files.
const MOST_FILES: usize = 5000;
/// Where a project without a wiki gets one.
const NEW_FOLDER: &str = "wiki";

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum WikiPlace {
    /// A folder of the project, committed together with the code.
    Project,
    /// The separate repository behind the wiki on GitHub.
    Github,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct WikiView {
    pub place: WikiPlace,
    /// Inside the repository. Empty for the repository itself.
    pub folder: String,
    /// Folders of the project that could be the wiki, the best guess first.
    pub folders: Vec<String>,
    pub pages: Vec<WikiPage>,
    /// Files that are not committed yet, as paths inside the wiki.
    pub changed: Vec<String>,
    /// The project has a repository on GitHub, so there can be a wiki.
    pub on_github: bool,
    /// Address of the wiki in the browser.
    pub url: Option<String>,
    /// For the wiki of GitHub: whether it is already on this computer.
    pub here: bool,
    pub ahead: u32,
    pub behind: u32,
}

/// The repository and folder that hold the pages.
pub(super) struct Shelf {
    pub(super) git: Git,
    pub(super) folder: String,
    /// For the locks: the wiki of GitHub is a repository of its own.
    key: String,
}

impl Shelf {
    fn full(&self, path: &str) -> String {
        match self.folder.as_str() {
            "" => path.to_owned(),
            folder => format!("{folder}/{path}"),
        }
    }

    fn short<'a>(&self, path: &'a str) -> &'a str {
        let rest = path.strip_prefix(&self.folder).unwrap_or(path);
        rest.trim_start_matches('/')
    }
}

impl Workspace {
    pub async fn wiki(&self, id: &str, place: WikiPlace) -> Result<WikiView> {
        let project = self.git(id)?;
        let github = project.github_repository().await;
        let folders = match place {
            WikiPlace::Project => wiki_folders(&project.files("", MOST_FILES).await?.0),
            WikiPlace::Github => Vec::new(),
        };
        let shelf = self.shelf(id, place).await?;
        let mut view = WikiView {
            place,
            folder: shelf.folder.clone(),
            folders,
            pages: Vec::new(),
            changed: Vec::new(),
            on_github: github.is_some(),
            url: github.map(|(owner, name)| format!("https://github.com/{owner}/{name}/wiki")),
            here: place == WikiPlace::Project || shelf.git.path().join(".git").exists(),
            ahead: 0,
            behind: 0,
        };
        if !view.here {
            return Ok(view);
        }
        let (files, _) = shelf.git.files(&shelf.folder, MOST_FILES).await?;
        view.pages = files
            .iter()
            .filter_map(|path| page(shelf.short(path)))
            .collect();
        view.pages.sort_by_key(|page| page.kind != PageKind::Home);
        let changed = shelf.git.changed_in(&shelf.folder).await?;
        view.changed = changed
            .iter()
            .map(|path| shelf.short(path).to_owned())
            .collect();
        if place == WikiPlace::Github {
            let status = shelf.git.status().await?;
            (view.ahead, view.behind) = (status.ahead, status.behind);
        }
        Ok(view)
    }

    /// The bytes of a page or of a picture in it.
    pub async fn wiki_file(&self, id: &str, place: WikiPlace, path: &str) -> Result<Vec<u8>> {
        let shelf = self.shelf(id, place).await?;
        shelf.git.content(&shelf.full(path), &Place::Folder).await
    }

    /// Returns the path the page got.
    pub async fn create_page(
        &self,
        id: &str,
        place: WikiPlace,
        name: &str,
        text: &str,
    ) -> Result<String> {
        let path = page_path(name).ok_or_else(|| EngineError::new("bad_page_name", name))?;
        let (shelf, _guard) = self.shelf_exclusive(id, place).await?;
        shelf.git.create_file(&shelf.full(&path), text).await?;
        Ok(path)
    }

    /// Replaces the lines `old`, which are the whole page, by `new`.
    pub async fn save_page(
        &self,
        id: &str,
        place: WikiPlace,
        path: &str,
        old: &[String],
        new: &[String],
    ) -> Result<()> {
        let (shelf, _guard) = self.shelf_exclusive(id, place).await?;
        shelf.git.edit_lines(&shelf.full(path), 1, old, new).await
    }

    pub async fn rename_page(
        &self,
        id: &str,
        place: WikiPlace,
        path: &str,
        name: &str,
    ) -> Result<String> {
        let to = page_path(name).ok_or_else(|| EngineError::new("bad_page_name", name))?;
        let (shelf, _guard) = self.shelf_exclusive(id, place).await?;
        let (from, target) = (shelf.full(path), shelf.full(&to));
        shelf.git.rename_file(&from, &target).await?;
        Ok(to)
    }

    pub async fn delete_page(
        &self,
        id: &str,
        place: WikiPlace,
        path: &str,
        seen: &str,
    ) -> Result<()> {
        let (shelf, _guard) = self.shelf_exclusive(id, place).await?;
        shelf.git.delete_file(&shelf.full(path), seen).await
    }

    pub async fn commit_wiki(
        &self,
        id: &str,
        place: WikiPlace,
        message: &str,
        accepted: &[String],
        seen: Option<&str>,
    ) -> Result<String> {
        let (shelf, _guard) = self.shelf_exclusive(id, place).await?;
        shelf.git.is_still(seen).await?;
        let before = Before::CommitWiki { place };
        self.stop_secrets(id, &before, accepted).await?;
        shelf.git.commit_folder(&shelf.folder, message).await
    }

    /// Gets the wiki of GitHub, or brings both sides together: new commits
    /// from there first, then the ones from here.
    pub async fn sync_wiki(&self, id: &str, accepted: &[String], seen: Option<&str>) -> Result<()> {
        let shelf = self.shelf(id, WikiPlace::Github).await?;
        let _remote = self.lock_remote(&shelf.key).await;
        let _guard = self.lock_changes(&shelf.key).await;
        let git = &shelf.git;
        if !git.path().join(".git").exists() {
            let underway = self.transfers.begin(id, Kind::Wiki, false);
            let transfer = underway.handle();
            transfer.meets(Peer {
                name: "origin".to_owned(),
                github: true,
                number: 1,
                count: 1,
            });
            let result = async {
                let url = self.wiki_url(id).await?;
                let git = git.clone().reporting_to(transfer);
                git.clone_from(&url)
                    .await
                    .map_err(|error| match error.code {
                        "git_remote_missing" => EngineError::new("wiki_missing", error.detail),
                        _ => error,
                    })?;
                same_author(&self.git(id)?, &git).await
            }
            .await;
            return underway.finish(result);
        }
        git.is_still(seen).await?;
        if seen.is_none() {
            git.fetch(false).await?;
        }
        let status = git.status().await?;
        if status.behind > 0 && status.has_tracked_changes() {
            return Err(EngineError::code("git_dirty"));
        }
        match (status.ahead, status.behind, &status.upstream) {
            (0, 0, _) => return Ok(()),
            (0, _, _) => return git.forward().await,
            (_, 0, _) => {}
            (_, _, Some(upstream)) => {
                let result = git.integrate(upstream, Strategy::Rebase, false).await?;
                if result == Integration::Conflicts {
                    git.step_operation(OperationStep::Abort).await?;
                    let folder = git.path().display().to_string();
                    return Err(EngineError::new("wiki_conflict", folder));
                }
            }
            _ => return Err(EngineError::code("git_no_upstream")),
        }
        self.stop_secrets(id, &Before::PushWiki, accepted).await?;
        git.push(PushMode::Normal).await
    }

    /// The repository behind a wiki, the folder in it, and its name for locks.
    pub(super) async fn wiki_repository(
        &self,
        id: &str,
        place: WikiPlace,
    ) -> Result<(Git, String, String)> {
        let shelf = self.shelf(id, place).await?;
        Ok((shelf.git, shelf.folder, shelf.key))
    }

    pub(super) async fn shelf(&self, id: &str, place: WikiPlace) -> Result<Shelf> {
        let git = self.git(id)?;
        if place == WikiPlace::Project {
            let folder = match self.repo(id)?.wiki {
                Some(folder) => folder,
                None => {
                    let (files, _) = git.files("", MOST_FILES).await?;
                    let found = wiki_folders(&files).into_iter().next();
                    found.unwrap_or_else(|| NEW_FOLDER.to_owned())
                }
            };
            return Ok(Shelf {
                git,
                folder,
                key: id.to_owned(),
            });
        }
        let (owner, name) = git
            .github_repository()
            .await
            .ok_or_else(|| EngineError::code("not_on_github"))?;
        // GitHub does not tell upper from lower case.
        let place = format!("{owner}/{name}").to_lowercase();
        let path: PathBuf = self.home.data.join("wikis").join(&place);
        Ok(Shelf {
            git: Git::new(path),
            folder: String::new(),
            key: format!("wiki:{place}"),
        })
    }

    async fn shelf_exclusive(
        &self,
        id: &str,
        place: WikiPlace,
    ) -> Result<(Shelf, OwnedMutexGuard<()>)> {
        let shelf = self.shelf(id, place).await?;
        let guard = self.lock_changes(&shelf.key).await;
        Ok((shelf, guard))
    }

    /// Next to the repository, and reached in the same way (HTTPS or SSH).
    async fn wiki_url(&self, id: &str) -> Result<String> {
        let git = self.git(id)?;
        if let Some(base) = self.github.wikis() {
            let place = git.github_repository().await;
            let (owner, name) = place.ok_or_else(|| EngineError::code("not_on_github"))?;
            return Ok(format!("{base}/{owner}/{name}.wiki.git"));
        }
        let url = git.remote_url().await?;
        let url = url.trim_end_matches('/');
        let url = url.strip_suffix(".git").unwrap_or(url);
        Ok(format!("{url}.wiki.git"))
    }
}

/// Settings that say who commits, and how it is signed.
const AUTHOR: &[&str] = &[
    "user.name",
    "user.email",
    "user.signingkey",
    "commit.gpgsign",
    "gpg.format",
    "gpg.program",
];

/// Somebody who uses another address for this project uses it for its wiki.
async fn same_author(project: &Git, wiki: &Git) -> Result<()> {
    for name in AUTHOR {
        if !project.has_own_config(name).await? {
            continue;
        }
        if let Some(value) = project.config(name).await? {
            wiki.set_config(ConfigScope::Project, name, &value).await?;
        }
    }
    Ok(())
}
