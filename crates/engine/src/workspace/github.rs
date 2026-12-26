//! The GitHub account: signing in, sending keys, asking about signatures.

use std::collections::HashMap;
use std::time::{Duration, Instant};

use owo_git_domain::model::RepoEntry;
use serde::Serialize;
use tokio::task::AbortHandle;

use super::{PARALLEL_CHECKS, Workspace, lock};
use crate::error::{EngineError, Result};
use crate::git::Git;
use crate::github::{API, Account, AccountKey, Gh, GitHub, LoginCode, Place, Standing, Verdict};
use crate::gpg::Gpg;
use crate::store::Home;
use crate::update::REPOSITORY;

/// Name of the token in the keyring.
const TOKEN: &str = "github";
/// Tags are asked about one by one.
const MOST_TAGS: usize = 30;
/// Verified commits stay verified, so their answer is remembered.
const MOST_REMEMBERED: usize = 20_000;
/// After this, a new sign-in outside of this program is noticed.
const CLIENT_LIFETIME: Duration = Duration::from_secs(60);

/// Connection to GitHub.
pub(super) struct Access {
    base_url: String,
    /// Only in tests: a folder with wikis instead of github.com.
    wikis: Option<String>,
    /// `None` in tests, which must not use the real account.
    gh: Option<Gh>,
    login: std::sync::Mutex<Login>,
    /// Asking `gh` for the token takes a moment, and lists are refreshed often.
    client: std::sync::Mutex<Option<(Instant, GitHub)>>,
    verified: std::sync::Mutex<HashMap<String, Verdict>>,
}

#[derive(Default)]
struct Login {
    code: Option<LoginCode>,
    task: Option<AbortHandle>,
    /// Of the last attempt.
    error: Option<&'static str>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum AccountSource {
    /// Signed in through the GitHub command line tool.
    Gh,
    /// A token entered here.
    Token,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct GitHubState {
    /// Of this computer. The page can be open on another one.
    pub system: &'static str,
    /// It was found. That it was not does not prove that it is missing.
    pub gh_installed: bool,
    pub account: Option<Account>,
    pub source: Option<AccountSource>,
    /// Why a known sign-in could not be used.
    pub error: Option<&'static str>,
    /// Waits for the user to enter this code on the page of GitHub.
    pub login: Option<LoginCode>,
    pub login_error: Option<&'static str>,
    pub keys: Vec<AccountKey>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct ProjectStanding {
    /// Of the project.
    pub id: String,
    #[serde(flatten)]
    pub standing: Standing,
}

/// Where this program lives on GitHub.
fn own_place() -> Place {
    let (owner, name) = REPOSITORY.split_once('/').unwrap_or_default();
    (owner.to_owned(), name.to_owned())
}

impl Access {
    pub(super) fn new(home: &Home) -> Self {
        // Tests name replacements. Everybody else gets the real service.
        let variable = |name| home.isolated.then(|| std::env::var(name).ok()).flatten();
        Access {
            base_url: variable("OWO_GIT_AGENT_GITHUB_API").unwrap_or_else(|| API.to_owned()),
            wikis: variable("OWO_GIT_AGENT_WIKIS"),
            gh: if home.isolated {
                variable("OWO_GIT_AGENT_GH").map(Gh::new)
            } else {
                Some(Gh::of_this_computer())
            },
            login: Default::default(),
            client: Default::default(),
            verified: Default::default(),
        }
    }

    pub(super) fn wikis(&self) -> Option<&str> {
        self.wikis.as_deref()
    }
}

impl Workspace {
    /// For tests: another address and another `gh`.
    pub fn with_github(mut self, base_url: &str, gh: Option<&str>) -> Self {
        self.github.base_url = base_url.to_owned();
        self.github.gh = gh.map(Gh::new);
        self
    }

    /// For tests: a folder with wikis instead of github.com.
    pub fn with_wikis(mut self, folder: &str) -> Self {
        self.github.wikis = Some(folder.to_owned());
        self
    }

    async fn github_token(&self) -> Option<(String, AccountSource)> {
        if let Some((token, _)) = self.secrets.get(TOKEN, None).await {
            return Some((token, AccountSource::Token));
        }
        let token = self.github.gh.as_ref()?.token().await?;
        Some((token, AccountSource::Gh))
    }

    pub async fn github_client(&self) -> Result<GitHub> {
        if let Some((since, client)) = &*lock(&self.github.client)
            && since.elapsed() < CLIENT_LIFETIME
        {
            return Ok(client.clone());
        }
        let (token, _) = self
            .github_token()
            .await
            .ok_or_else(|| EngineError::code("github_signed_out"))?;
        let client = GitHub::new(&self.github.base_url, token)?;
        *lock(&self.github.client) = Some((Instant::now(), client.clone()));
        Ok(client)
    }

    pub async fn github_state(&self) -> Result<GitHubState> {
        let gh_installed = match &self.github.gh {
            Some(gh) => gh.installed().await,
            None => false,
        };
        let (login, login_error) = {
            let login = lock(&self.github.login);
            (login.code.clone(), login.error)
        };
        let mut state = GitHubState {
            system: std::env::consts::OS,
            gh_installed,
            account: None,
            source: None,
            error: None,
            login,
            login_error,
            keys: Vec::new(),
        };
        let Some((token, source)) = self.github_token().await else {
            return Ok(state);
        };
        state.source = Some(source);
        let client = GitHub::new(&self.github.base_url, token)?;
        match client.account().await {
            Ok(account) => state.account = Some(account),
            Err(error) => {
                state.error = Some(error.code);
                return Ok(state);
            }
        }
        match client.keys().await {
            Ok(keys) => {
                state.keys = keys;
                // Reading worked, so an unknown permission is at least partly
                // there. Writing is tried when it is needed.
            }
            Err(error) if error.code == "github_permission_missing" => {
                if let Some(account) = &mut state.account {
                    account.manages_keys = Some(false);
                }
            }
            Err(error) => state.error = Some(error.code),
        }
        Ok(state)
    }

    /// Returns the code the user has to enter. The rest happens by itself.
    pub async fn github_login(self: &std::sync::Arc<Self>) -> Result<LoginCode> {
        let gh = self.github.gh.clone();
        let gh = gh.ok_or_else(|| EngineError::code("gh_not_found"))?;
        self.cancel_github_login();
        let (code, mut child) = gh.start_login().await?;
        let workspace = std::sync::Arc::clone(self);
        let mut login = lock(&self.github.login);
        login.code = Some(code.clone());
        login.error = None;
        let task = tokio::spawn(async move {
            let done = child.wait().await.is_ok_and(|status| status.success());
            let mut login = lock(&workspace.github.login);
            login.code = None;
            login.task = None;
            login.error = (!done).then_some("github_login_failed");
            *lock(&workspace.github.client) = None;
        });
        login.task = Some(task.abort_handle());
        Ok(code)
    }

    /// Dropping the task also ends the waiting process.
    pub fn cancel_github_login(&self) {
        let mut login = lock(&self.github.login);
        if let Some(task) = login.task.take() {
            task.abort();
        }
        *login = Login::default();
    }

    /// Checks a token and keeps it only if GitHub accepts it.
    pub async fn save_github_token(&self, token: &str) -> Result<()> {
        let token = token.trim();
        if token.is_empty() || token.contains(char::is_whitespace) {
            return Err(EngineError::code("bad_request"));
        }
        GitHub::new(&self.github.base_url, token.to_owned())?
            .account()
            .await?;
        self.secrets.set(TOKEN, token).await?;
        *lock(&self.github.client) = None;
        Ok(())
    }

    /// The sign-in of `gh` belongs to that program, so the user is told first who
    /// else loses it. Doing it twice is no mistake.
    pub async fn github_logout(&self) -> Result<()> {
        *lock(&self.github.client) = None;
        let Some(gh) = &self.github.gh else {
            return Ok(());
        };
        let Some(token) = gh.token().await else {
            return Ok(());
        };
        // Whoever has several accounts there has to say which. Without a
        // connection the name is not known, and with one account not needed.
        let account = GitHub::new(&self.github.base_url, token)?.account().await;
        let name = account.ok().map(|account| account.login);
        gh.logout(name.as_deref()).await
    }

    /// Only the token that was entered here. The sign-in of `gh` stays.
    pub async fn forget_github_token(&self) -> Result<()> {
        *lock(&self.github.client) = None;
        self.secrets.remove(TOKEN).await
    }

    /// Adds the public part of a key to the account.
    pub async fn send_key_to_github(&self, fingerprint: &str) -> Result<Vec<AccountKey>> {
        let client = self.github_client().await?;
        std::fs::create_dir_all(&self.home.data)?;
        let gpg = Gpg::of(&Git::new(&self.home.data)).await?;
        let key = gpg.key(fingerprint).await?;
        let known = client.keys().await?;
        if known.iter().any(|item| item.is(&key)) {
            return Ok(known);
        }
        let public_key = gpg.public_key(fingerprint).await?;
        client.add_key("OwO! Git Agent", &public_key).await?;
        client.keys().await
    }

    /// Whether the user has given this program a star. `None` without a
    /// sign-in, and then nobody is asked.
    pub async fn star(&self) -> Result<Option<bool>> {
        match self.github_client().await {
            Ok(client) => client.has_star(&own_place()).await.map(Some),
            Err(error) if error.code == "github_signed_out" => Ok(None),
            Err(error) => Err(error),
        }
    }

    /// Everybody can see on GitHub who has given a star, so only a click of the
    /// user leads here.
    pub async fn set_star(&self, on: bool) -> Result<()> {
        let client = self.github_client().await?;
        client.set_star(&own_place(), on).await
    }

    /// Public or private, and whose, for every project that is on GitHub.
    /// Empty without a sign-in: GitHub does not tell a stranger whether a
    /// repository is private or does not exist.
    pub async fn standings(&self) -> Result<Vec<ProjectStanding>> {
        let client = match self.github_client().await {
            Ok(client) => client,
            Err(error) if error.code == "github_signed_out" => return Ok(Vec::new()),
            Err(error) => return Err(error),
        };
        // Asking Git where each project comes from is quick, but there are many.
        let mut ids = Vec::new();
        let mut places = Vec::new();
        for part in self.repos().chunks(PARALLEL_CHECKS) {
            let tasks: Vec<_> = part
                .iter()
                .cloned()
                .map(|repo| tokio::spawn(origin(repo)))
                .collect();
            for task in tasks {
                if let Ok(Some((id, place))) = task.await {
                    ids.push(id);
                    places.push(place);
                }
            }
        }
        if places.is_empty() {
            return Ok(Vec::new());
        }
        let standings = client.standings(&places).await?;
        let known = ids.into_iter().zip(standings);
        Ok(known
            .filter_map(|(id, standing)| standing.map(|standing| ProjectStanding { id, standing }))
            .collect())
    }

    /// What GitHub shows next to these commits and tags. Objects GitHub does
    /// not have are left out.
    pub async fn github_verdicts(&self, id: &str, objects: &[String]) -> Result<Vec<Verdict>> {
        let git = self.git(id)?;
        let place = git
            .github_repository()
            .await
            .ok_or_else(|| EngineError::code("not_on_github"))?;
        let key = |object: &str| format!("{}/{}:{object}", place.0, place.1);
        let mut verdicts = Vec::new();
        let (mut commits, mut tags) = (Vec::new(), Vec::new());
        for object in git.signed_objects(objects).await? {
            // GitHub cannot verify what carries no signature.
            if object.kind.is_none() {
                continue;
            }
            match lock(&self.github.verified).get(&key(&object.id)) {
                Some(known) => verdicts.push(known.clone()),
                None if object.tag => tags.push(object.id),
                None => commits.push(object.id),
            }
        }
        if commits.is_empty() && tags.is_empty() {
            return Ok(verdicts);
        }
        let client = self.github_client().await?;
        let mut new = client.commit_verdicts(&place, &commits).await?;
        for tag in tags.iter().take(MOST_TAGS) {
            new.extend(client.tag_verdict(&place, tag).await?);
        }
        let mut verified = lock(&self.github.verified);
        if verified.len() > MOST_REMEMBERED {
            verified.clear();
        }
        for verdict in new.iter().filter(|verdict| verdict.verified) {
            verified.insert(key(&verdict.id), verdict.clone());
        }
        drop(verified);
        verdicts.extend(new);
        Ok(verdicts)
    }
}

/// Where a project is on GitHub, if it is there.
async fn origin(repo: RepoEntry) -> Option<(String, (String, String))> {
    let there = std::path::Path::new(&repo.path).is_dir();
    let place = there
        .then(|| Git::new(&repo.path))?
        .github_repository()
        .await?;
    Some((repo.id, place))
}
