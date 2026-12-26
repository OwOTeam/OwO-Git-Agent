//! Submodules: what Git knows about them, and the commands that fill them.
//! Which of them may be used is decided in `workspace/submodules`.

use std::collections::HashMap;
use std::path::PathBuf;

use owo_git_domain::submodule::{
    Declared, Noted, PROTOCOLS, Standing, is_plain, parse_agreed, parse_declared, parse_noted,
};

use super::Git;
use super::inner::own_storage;
use super::run::{Network, failure, success};
use super::submodule_commits::Moved;
use super::worktree::branch_in;
use crate::error::{EngineError, Result};

/// Only what `.gitmodules` may name. Settings that allow more do not count.
pub(super) const ALLOWED: (&str, &str) = ("GIT_ALLOW_PROTOCOL", PROTOCOLS);
const REMOTES: &str = r"^remote\..*\.url$";

/// What there is of a submodule on this computer.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Home {
    Nowhere,
    /// Its history. The folder is empty or gone.
    Stored(PathBuf),
    /// Its folder has the files and says where the history is.
    Open,
    /// Something else is in its folder.
    Taken,
}

impl Git {
    /// Asked for all the time, so it does without starting Git. A link could
    /// lead to any file, and Git does not follow it either.
    pub fn declares_submodules(&self) -> bool {
        let file = self.path().join(".gitmodules").symlink_metadata();
        file.is_ok_and(|info| info.is_file())
    }

    pub async fn declared_submodules(&self) -> Result<Vec<Declared>> {
        if !self.declares_submodules() {
            return Ok(Vec::new());
        }
        let place = ["--file", ".gitmodules"];
        Ok(parse_declared(
            &self.settings_like(&place, r"^submodule\.").await?,
        ))
    }

    /// Addresses the user has agreed to, by the names of the submodules. Git
    /// keeps them in the settings of the project and uses only these.
    pub async fn agreed_addresses(&self) -> Result<HashMap<String, String>> {
        let found = self.settings_like(&[], r"^submodule\..*\.url$").await?;
        Ok(parse_agreed(&found))
    }

    /// Addresses of the remotes, with the passwords in them: a relative address
    /// of a submodule builds on it.
    pub async fn remote_addresses(&self) -> Result<Vec<(String, String)>> {
        Ok(parse_addresses(&self.settings_like(&[], REMOTES).await?))
    }

    /// The remote that relative addresses build on, as in Git: the one of the
    /// open branch, the only one, or `origin`.
    pub async fn main_remote(&self) -> Result<String> {
        if let Some(branch) = branch_in(self.path())
            && let Some(name) = self.config(&format!("branch.{branch}.remote")).await?
        {
            return Ok(name);
        }
        let origin = || "origin".to_owned();
        Ok(self.default_remote().await.unwrap_or_else(|_| origin()))
    }

    async fn settings_like(&self, place: &[&str], pattern: &str) -> Result<Vec<u8>> {
        let mut args = vec!["config", "-z"];
        args.extend(place);
        args.extend(["--get-regexp", pattern]);
        let output = self.execute(&args, None, &[], Network::None).await?;
        match output.status.code() {
            // One means that there is none.
            Some(0 | 1) => Ok(output.stdout),
            _ => Err(failure(&output)),
        }
    }

    /// Every setting of one submodule. A name can have dots, a field has none.
    pub(super) async fn keys_of(&self, place: &[&str], name: &str) -> Result<Vec<String>> {
        let found = self.settings_like(place, r"^submodule\.").await?;
        let found = String::from_utf8_lossy(&found);
        let keys = found
            .split('\0')
            .filter_map(|entry| entry.split('\n').next());
        let start = format!("submodule.{name}.");
        let own = keys.filter(|key| key.strip_prefix(&start).is_some_and(|it| !it.contains('.')));
        let mut own: Vec<String> = own.map(str::to_owned).collect();
        own.sort_unstable();
        own.dedup();
        Ok(own)
    }

    /// All submodules in the index, at the commits they should have.
    pub async fn noted_submodules(&self) -> Result<Vec<Noted>> {
        Ok(parse_noted(
            &self.run(&["ls-files", "--stage", "-z"]).await?,
        ))
    }

    /// Those of these paths that are submodules.
    pub async fn submodules_among(&self, paths: &[String]) -> Result<Vec<Noted>> {
        let mut found = Vec::new();
        for part in paths.chunks(200) {
            let mut args = vec!["ls-files", "--stage", "-z", "--"];
            args.extend(part.iter().map(String::as_str));
            let noted = parse_noted(&self.run(&args).await?);
            // The path of a folder also finds what is in it.
            found.extend(noted.into_iter().filter(|one| part.contains(&one.path)));
        }
        Ok(found)
    }

    /// Changes nothing. `name` has to be a plain one, and so does `path`.
    pub async fn submodule_home(&self, name: &str, path: &str) -> Result<Home> {
        let folder = self.inside(path)?;
        if self.real_folder(path).await.is_err() {
            return Ok(Home::Taken);
        }
        if let Ok(info) = folder.symlink_metadata() {
            if !info.is_dir() {
                return Ok(Home::Taken);
            }
            // Without a real one, Git would find the project around it.
            if own_storage(&folder).is_some_and(|own| own.join("HEAD").is_file()) {
                return Ok(Home::Open);
            }
            if std::fs::read_dir(&folder)?.next().is_some() {
                return Ok(Home::Taken);
            }
        }
        if !is_plain(name) {
            return Ok(Home::Nowhere);
        }
        let place = self.git_dir().await?.join("modules").join(name);
        Ok(if place.join("HEAD").is_file() {
            Home::Stored(place)
        } else {
            Home::Nowhere
        })
    }

    /// The address that Git goes to for this one. The settings of the user can
    /// replace it. For a first download, those of the project do not count.
    pub async fn contacted(&self, url: &str, first: bool) -> Result<String> {
        let args = ["ls-remote", "--get-url", "--", url];
        if !first {
            return self.line(&args).await;
        }
        let place = std::env::temp_dir();
        let above = place.parent().unwrap_or(&place).to_string_lossy();
        let env = [("GIT_CEILING_DIRECTORIES", above.as_ref())];
        let output = Git::new(&place)
            .execute(&args, None, &env, Network::None)
            .await?;
        Ok(String::from_utf8_lossy(&success(output)?).trim().to_owned())
    }

    pub async fn has_commit(&self, commit: &str) -> bool {
        let name = format!("{commit}^{{commit}}");
        self.run(&["cat-file", "-e", &name]).await.is_ok()
    }

    /// How two commits of a submodule relate, seen from the first one.
    pub async fn standing(&self, noted: &str, open: &str) -> Result<Standing> {
        if noted == open {
            return Ok(Standing::Same);
        }
        if !self.has_commit(noted).await || !self.has_commit(open).await {
            return Ok(Standing::Unknown);
        }
        let range = format!("{noted}...{open}");
        let args = ["rev-list", "--count", "--left-right", &range];
        let counts = self.line(&args).await?;
        let mut counts = counts.split_whitespace().map(|n| n.parse().unwrap_or(0));
        let standing = Standing::of(counts.next().unwrap_or(0), counts.next().unwrap_or(0));
        // Without the whole history, what connects them can be missing.
        let shallow = ["rev-parse", "--is-shallow-repository"];
        if matches!(standing, Standing::Apart { .. }) && self.line(&shallow).await? == "true" {
            return Ok(Standing::Unknown);
        }
        Ok(standing)
    }

    /// Whether the branch that is being merged notes the same commit.
    pub async fn is_from_merge(&self, moved: &Moved) -> bool {
        let other = format!("MERGE_HEAD:{}", moved.path);
        let other = self
            .line(&["rev-parse", "--verify", "--quiet", &other])
            .await;
        other.is_ok_and(|commit| commit == moved.to)
    }

    /// From now on, Git gets the submodule from there. Contacts nobody. `own` is
    /// the submodule itself, if it is on this computer.
    pub async fn use_address(&self, name: &str, url: &str, own: Option<&Git>) -> Result<()> {
        // Without the second one, a setting for all submodules can leave it out.
        for (field, value) in [("url", url), ("active", "true")] {
            let key = format!("submodule.{name}.{field}");
            self.run(&["config", &key, value]).await?;
        }
        if let Some(own) = own {
            let remote = own.main_remote().await?;
            own.run(&["remote", "set-url", "--", &remote, url]).await?;
        }
        Ok(())
    }

    /// Git passes over a submodule that its settings do not name, and says that
    /// all went well. That is how one is after `git submodule deinit`, or when
    /// its removal was undone. An address that is there already stays.
    pub async fn take_up(&self, name: &str, url: Option<&str>) -> Result<()> {
        let key = format!("submodule.{name}.url");
        if let Some(url) = url
            && self.config(&key).await?.is_none()
        {
            self.run(&["config", &key, url]).await?;
        }
        let key = format!("submodule.{name}.active");
        self.run(&["config", &key, "true"]).await?;
        Ok(())
    }

    /// Fills the empty folder of a submodule, at the commit that is noted. Uses
    /// the address of `use_address`. With `--init`, Git would take one that
    /// nobody has seen if the name changed meanwhile.
    pub async fn download_submodule(&self, path: &str) -> Result<()> {
        self.settle(&[], path, Network::Foreground).await
    }

    /// Opens the noted commit, which has to be here already.
    pub async fn open_noted(&self, path: &str) -> Result<()> {
        let own = Git::new(self.path().join(path));
        // Without a folder of its own, there is nothing to replace.
        if own.path().join(".git").exists() {
            let noted = self.line(&["rev-parse", &format!(":{path}")]).await?;
            own.spare_moving_to(&noted).await?;
        }
        self.settle(&["--no-fetch"], path, Network::None).await
    }

    async fn settle(&self, how: &[&str], path: &str, network: Network) -> Result<()> {
        let mut args = if self.transfer.is_some() && network != Network::None {
            vec![
                "-c",
                "fetch.unpackLimit=1",
                "submodule",
                "update",
                "--progress",
            ]
        } else {
            vec!["submodule", "--quiet", "update"]
        };
        // A setting could name a command for this instead.
        args.push("--checkout");
        args.extend(how);
        args.extend(["--", path]);
        success(self.execute(&args, None, &[ALLOWED], network).await?)?;
        Ok(())
    }

    /// Run in the submodule: gets news, and this commit even if no branch leads
    /// to it. Whether it came has to be looked up afterwards.
    pub async fn fetch_noted(&self, commit: &str) -> Result<()> {
        let remote = self.main_remote().await?;
        let mut fetch = if self.transfer.is_some() {
            vec!["-c", "fetch.unpackLimit=1", "fetch", "--progress", &remote]
        } else {
            vec!["fetch", "--quiet", &remote]
        };
        success(
            self.execute(&fetch, None, &[ALLOWED], Network::Foreground)
                .await?,
        )?;
        if !self.has_commit(commit).await {
            fetch.push(commit);
            let output = self
                .execute(&fetch, None, &[ALLOWED], Network::Foreground)
                .await?;
            // The server says no if it does not have it.
            tracing::debug!(found = output.status.success(), "noted commit");
        }
        Ok(())
    }
}

fn parse_addresses(output: &[u8]) -> Vec<(String, String)> {
    let text = String::from_utf8_lossy(output);
    let mut all: Vec<(String, String)> = Vec::new();
    for entry in text.split('\0') {
        let Some((key, url)) = entry.split_once('\n') else {
            continue;
        };
        let name = key.strip_prefix("remote.").unwrap_or(key);
        let name = name.strip_suffix(".url").unwrap_or(name);
        // Git reads from the first address only.
        if all.iter().all(|(known, _)| known != name) {
            all.push((name.to_owned(), url.to_owned()));
        }
    }
    all
}

/// Git 2.45.0 could run a program that comes along with a download, where the
/// disk does not tell large from small letters (CVE-2024-32002).
pub fn check_version(version: &str) -> Result<()> {
    if version == "2.45.0" || version.starts_with("2.45.0.") {
        return Err(EngineError::new("submodule_old_git", version));
    }
    Ok(())
}
