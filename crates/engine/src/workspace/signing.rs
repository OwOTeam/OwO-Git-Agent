//! How commits and tags are signed, and whether GitHub will accept it.

use owo_git_domain::signature::Signature;
use owo_git_domain::signing_key::SigningKey;
use serde::{Deserialize, Serialize};

use super::{Before, Workspace};
use crate::error::{EngineError, Result};
use crate::git::{ConfigScope, Git, NewTag};
use crate::gpg::Gpg;

const KEY: &str = "user.signingkey";
const FORMAT: &str = "gpg.format";
const COMMITS: &str = "commit.gpgSign";
const TAGS: &str = "tag.gpgSign";

/// The signing settings in effect, for one project or in general.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct SigningState {
    /// Version of GnuPG, or `None` if it is missing.
    pub gpg: Option<String>,
    /// `openpgp`, `ssh` or `x509`.
    pub format: String,
    pub name: String,
    pub email: String,
    pub keys: Vec<SigningKey>,
    /// Fingerprint of the key Git will use.
    pub key: Option<String>,
    pub sign_commits: bool,
    pub sign_tags: bool,
    /// The project has settings of its own that win over the general ones.
    pub own_settings: bool,
    /// Signing works as far as this computer can tell.
    pub ready: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SigningChange {
    pub scope: ConfigScope,
    pub key: String,
    pub sign_commits: bool,
    pub sign_tags: bool,
}

impl Workspace {
    /// Without a project: what applies to all repositories of the user.
    pub async fn signing(&self, project: Option<&str>) -> Result<SigningState> {
        let git = self.signing_place(project)?;
        let gpg = Gpg::of(&git).await?;
        let (version, keys) = match gpg.version().await {
            Ok(version) => (Some(version), gpg.keys().await?),
            Err(error) if error.code == "gpg_not_found" => (None, Vec::new()),
            Err(error) => return Err(error),
        };
        let format = git.config(FORMAT).await?;
        let format = format.unwrap_or_else(|| "openpgp".to_owned());
        let email = git.config("user.email").await?.unwrap_or_default();
        let named = git.config(KEY).await?;
        // Without a setting, Git looks for a key with the committer's address.
        let found = keys.iter().find(|key| match &named {
            Some(setting) => key.is_named(setting),
            None => key.usable && key.has_email(&email),
        });
        let mut own_settings = false;
        for name in [KEY, FORMAT, COMMITS, TAGS] {
            own_settings |= project.is_some() && git.has_own_config(name).await?;
        }
        Ok(SigningState {
            gpg: version,
            name: git.config("user.name").await?.unwrap_or_default(),
            key: found.map(|key| key.fingerprint.clone()),
            sign_commits: git.config_flag(COMMITS).await?,
            sign_tags: git.config_flag(TAGS).await?,
            own_settings,
            // The keys of other formats are not managed here.
            ready: match format.as_str() {
                "openpgp" => found.is_some_and(|key| key.usable),
                _ => named.is_some(),
            },
            format,
            email,
            keys,
        })
    }

    pub async fn save_signing(
        &self,
        project: Option<&str>,
        change: SigningChange,
    ) -> Result<SigningState> {
        if project.is_none() && change.scope == ConfigScope::Project {
            return Err(EngineError::code("bad_request"));
        }
        // Several settings belong together, and Git refuses to write two at once.
        let _guard = match project {
            Some(id) => Some(self.locks.wait(id).await),
            None => None,
        };
        let git = self.signing_place(project)?;
        let key = Gpg::of(&git).await?.key(&change.key).await?;
        if !key.usable {
            return Err(EngineError::new("key_unusable", key.fingerprint));
        }
        let flag = |on: bool| if on { "true" } else { "false" };
        for (name, value) in [
            (KEY, key.fingerprint.as_str()),
            (FORMAT, "openpgp"),
            (COMMITS, flag(change.sign_commits)),
            (TAGS, flag(change.sign_tags)),
        ] {
            git.set_config(change.scope, name, value).await?;
        }
        self.signing(project).await
    }

    pub async fn create_signing_key(
        &self,
        name: &str,
        email: &str,
        passphrase: bool,
    ) -> Result<String> {
        let gpg = Gpg::of(&self.signing_place(None)?).await?;
        gpg.create(name, email, passphrase).await
    }

    pub async fn public_key(&self, fingerprint: &str) -> Result<String> {
        let gpg = Gpg::of(&self.signing_place(None)?).await?;
        gpg.public_key(fingerprint).await
    }

    pub async fn signatures(&self, id: &str, objects: &[String]) -> Result<Vec<Signature>> {
        self.git(id)?.signatures(objects).await
    }

    pub async fn create_tag(&self, id: &str, tag: &NewTag) -> Result<()> {
        let (git, _guard) = self.git_exclusive(id).await?;
        git.create_tag(tag).await
    }

    pub async fn push_tags(
        &self,
        id: &str,
        names: &[String],
        allow_unsigned: bool,
        accepted: &[String],
    ) -> Result<()> {
        let _remote = self.remote_locks.wait(id).await;
        let before = Before::PushTags {
            names: names.to_vec(),
        };
        self.stop_secrets(id, &before, accepted).await?;
        self.git(id)?.push_tags(names, allow_unsigned).await
    }

    /// Settings for all projects are read outside of any repository.
    fn signing_place(&self, project: Option<&str>) -> Result<Git> {
        match project {
            Some(id) => self.git(id),
            None => {
                std::fs::create_dir_all(&self.home.data)?;
                Ok(Git::new(&self.home.data))
            }
        }
    }
}
