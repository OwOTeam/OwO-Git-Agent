//! Changes which submodules a project has. All of it is staged and committed by
//! the user. Which ones are allowed is decided in `workspace/submodules`.

use std::path::Path;

use super::run::{Network, success};
use super::submodule::ALLOWED;
use super::{Git, check_revision};
use crate::error::{EngineError, Result};

const FILE: &str = ".gitmodules";
pub(super) const IN_FILE: [&str; 2] = ["--file", FILE];

impl Git {
    /// Git stages `.gitmodules` as a whole. What the user has changed in it must
    /// not go along without a word.
    pub async fn submodule_file_is_free(&self) -> Result<()> {
        let status = self.status().await?;
        let changed = status.unstaged.iter().any(|one| one.path == FILE);
        let conflict = status.conflicts.iter().any(|one| one.path == FILE);
        let link = self.path().join(FILE).is_symlink();
        if changed || conflict || link {
            return Err(EngineError::code("submodule_file_changed"));
        }
        Ok(())
    }

    /// Files, or a link that leads somewhere else.
    pub async fn holds_something(&self, path: &str) -> Result<bool> {
        let folder = self.inside(path)?;
        if self.real_folder(path).await.is_err() {
            return Ok(true);
        }
        Ok(match folder.symlink_metadata() {
            Ok(info) if info.is_dir() => std::fs::read_dir(&folder)?.next().is_some(),
            Ok(_) => true,
            // Also if a file stands where a folder would have to be.
            Err(error) => error.kind() != std::io::ErrorKind::NotFound,
        })
    }

    /// Whether Git knows anything at this place, above it or in it.
    pub async fn knows_place(&self, path: &str) -> Result<bool> {
        if !self.run(&["ls-files", "-z", "--", path]).await?.is_empty() {
            return Ok(true);
        }
        let above = Path::new(path).ancestors().skip(1);
        let above = above.filter(|place| !place.as_os_str().is_empty());
        let above: Vec<String> = above.map(|place| place.display().to_string()).collect();
        // Only a file or another submodule is there by itself.
        for place in above.iter().map(|place| place.replace('\\', "/")) {
            let found = self.run(&["ls-files", "-z", "--", &place]).await?;
            let found = String::from_utf8_lossy(&found);
            if found.split('\0').any(|known| known == place) {
                return Ok(true);
            }
        }
        Ok(false)
    }

    /// `None` if a commit is open without a branch.
    pub async fn open_branch(&self) -> Option<String> {
        let args = ["symbolic-ref", "--quiet", "--short", "HEAD"];
        self.line(&args).await.ok()
    }

    pub async fn check_followed(&self, branch: &str) -> Result<()> {
        self.check_new_name(branch).await
    }

    /// Downloads a repository into an empty folder of this one. Git takes away
    /// what it has made if that fails.
    pub async fn download_new(&self, url: &str, path: &str, branch: Option<&str>) -> Result<()> {
        let branch = branch.map(|name| format!("--branch={name}"));
        let mut args = vec!["clone", "--quiet"];
        args.extend(branch.as_deref());
        args.extend(["--", url, path]);
        let network = Network::Foreground;
        success(self.execute(&args, None, &[ALLOWED], network).await?)?;
        Ok(())
    }

    /// Makes a repository in the folder a submodule and stages it.
    pub async fn take_in(&self, url: &str, path: &str, branch: Option<&str>) -> Result<()> {
        let name = self.free_name(path).await?;
        let branch = branch.map(|name| format!("--branch={name}"));
        let mut args = vec!["submodule", "--quiet", "add", "--name", &name];
        args.extend(branch.as_deref());
        args.extend(["--", url, path]);
        self.run(&args).await?;
        // The history belongs to the project, or it would be gone with the folder.
        let args = ["submodule", "--quiet", "absorbgitdirs", "--", path];
        if let Err(error) = self.run(&args).await {
            tracing::warn!(
                code = error.code,
                "history of a submodule stays in its folder"
            );
        }
        Ok(())
    }

    /// The path, as in Git. One that was removed can still have its history
    /// there, and that may be of another repository.
    async fn free_name(&self, path: &str) -> Result<String> {
        let known = self.declared_submodules().await?;
        let place = self.git_dir().await?.join("modules");
        let taken = |name: &str| {
            place.join(name).symlink_metadata().is_ok() || known.iter().any(|one| one.name == name)
        };
        let mut name = path.to_owned();
        let mut number = 2;
        while taken(&name) {
            name = format!("{path}-{number}");
            number += 1;
        }
        Ok(name)
    }

    /// Deletes the folder and stages that. The history stays in `.git/modules`.
    pub async fn drop_submodule(&self, name: &str, path: &str) -> Result<()> {
        self.run(&["rm", "--quiet", "--force", "--", path]).await?;
        // Git passes over names with some signs in them.
        for place in [&IN_FILE[..], &[]] {
            if !name.is_empty() {
                self.forget_entry(place, name).await?;
            }
        }
        self.stage_declared().await?;
        // Folders that are empty now. Any other one stays.
        let above = Path::new(path).ancestors().skip(1);
        for place in above.filter(|place| !place.as_os_str().is_empty()) {
            if std::fs::remove_dir(self.path().join(place)).is_err() {
                break;
            }
        }
        Ok(())
    }

    /// Stages `.gitmodules`, or its removal if nothing is left in it.
    pub(super) async fn stage_declared(&self) -> Result<()> {
        let file = self.path().join(FILE);
        if std::fs::read_to_string(&file).is_ok_and(|text| text.trim().is_empty()) {
            self.run(&["rm", "--quiet", "--force", "--", FILE]).await?;
        } else if file.exists() {
            self.run(&["add", "--", FILE]).await?;
        }
        Ok(())
    }

    pub(super) async fn forget_entry(&self, place: &[&str], name: &str) -> Result<()> {
        let section = format!("submodule.{name}");
        let command = |rest: &[&str]| {
            let mut args = vec!["config".to_owned()];
            args.extend(place.iter().chain(rest).map(|&word| word.to_owned()));
            args
        };
        let whole = command(&["--remove-section", &section]);
        let whole: Vec<&str> = whole.iter().map(String::as_str).collect();
        // There is none if Git has removed it already.
        let _ = self.run(&whole).await;
        for key in self.keys_of(place, name).await? {
            let one = command(&["--unset-all", &key]);
            let one: Vec<&str> = one.iter().map(String::as_str).collect();
            self.run(&one).await?;
        }
        Ok(())
    }

    /// Everybody gets it from there after the next commit. Contacts nobody.
    pub async fn declare_address(&self, name: &str, url: &str) -> Result<()> {
        let key = format!("submodule.{name}.url");
        self.run(&["config", "--file", FILE, &key, url]).await?;
        self.run(&["add", "--", FILE]).await?;
        Ok(())
    }

    /// Run in the submodule: gets news and tells the newest commit of a branch.
    /// Without one, it is the branch that the server shows first.
    pub async fn newest(&self, branch: Option<&str>) -> Result<(String, String)> {
        let remote = self.main_remote().await?;
        let ask = async |args: &[&str]| {
            let output = self.execute(args, None, &[ALLOWED], Network::Foreground);
            success(output.await?)
        };
        ask(&["fetch", "--quiet", &remote]).await?;
        let branch = match branch {
            Some(branch) => branch.to_owned(),
            None => {
                let answer = ask(&["ls-remote", "--symref", "--", &remote, "HEAD"]).await?;
                let answer = String::from_utf8_lossy(&answer).into_owned();
                let first = answer.lines().find_map(|line| {
                    let line = line.strip_prefix("ref: refs/heads/")?;
                    line.split('\t').next().map(str::to_owned)
                });
                first.ok_or_else(|| EngineError::new("submodule_branch_missing", "HEAD"))?
            }
        };
        check_revision(&branch)?;
        let name = format!("refs/remotes/{remote}/{branch}");
        match self.resolve(&name).await {
            Ok(commit) => Ok((branch, commit)),
            Err(_) => Err(EngineError::new("submodule_branch_missing", branch)),
        }
    }

    /// Run in the submodule. Keeps files with changes, or does nothing.
    pub async fn open_commit(&self, commit: &str) -> Result<()> {
        check_revision(commit)?;
        self.spare_moving_to(commit).await?;
        self.run(&["switch", "--quiet", "--detach", commit]).await?;
        Ok(())
    }

    /// Stages that the submodule belongs at this commit.
    pub async fn note_commit(&self, path: &str, commit: &str) -> Result<()> {
        check_revision(commit)?;
        // `git add` can pass over it, if the project says so.
        let entry = format!("160000,{commit},{path}");
        self.run(&["update-index", "--cacheinfo", &entry]).await?;
        Ok(())
    }
}
