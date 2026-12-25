//! Tags: list, create, sign, delete and push.

use std::collections::HashMap;

use owo_git_domain::remote_tag::{RemoteTag, parse_remote_tags};
use owo_git_domain::signature::{TAG_FORMAT, Tag, parse_tags};
use serde::Deserialize;

use super::run::Network;
use super::signature::check_ids;
use super::{Git, check_revision};
use crate::error::{EngineError, Result};

#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct NewTag {
    pub name: String,
    /// Branch or commit. `None` is the current commit.
    pub target: Option<String>,
    #[serde(default)]
    pub message: String,
    /// Has to be said each time, so that nobody forgets it by accident.
    pub sign: bool,
}

impl Git {
    /// Newest first.
    pub async fn tags(&self) -> Result<Vec<Tag>> {
        let args = [
            "for-each-ref",
            "--sort=-creatordate",
            TAG_FORMAT,
            "refs/tags",
        ];
        Ok(parse_tags(&self.run(&args).await?))
    }

    /// `tag.gpgSign` is overruled either way: the choice in the interface is
    /// what happens.
    pub async fn create_tag(&self, tag: &NewTag) -> Result<()> {
        self.check_tag_name(&tag.name).await?;
        let target = tag.target.as_deref().unwrap_or("HEAD");
        let commit = self.resolve(target).await?;
        let message = tag.message.trim();
        if !tag.sign && message.is_empty() {
            self.run(&["tag", "--no-sign", "--", &tag.name, &commit])
                .await?;
            return Ok(());
        }
        // A signature needs a message to be attached to.
        let message = if message.is_empty() {
            &tag.name
        } else {
            message
        };
        self.write_tag(&tag.name, &commit, message, tag.sign, false)
            .await
    }

    /// Replaces a tag by a signed one with the same commit and message.
    pub async fn sign_tag(&self, name: &str) -> Result<()> {
        self.renew_tag(name, true).await
    }

    /// Without `sign` only for a trial, because signing asks for a password.
    pub async fn renew_tag(&self, name: &str, sign: bool) -> Result<()> {
        let tag = self.tag(name).await?;
        let message = if tag.annotated {
            let reference = format!("refs/tags/{name}");
            let text = self
                .line(&[
                    "for-each-ref",
                    "--format=%(contents:subject)%0a%0a%(contents:body)",
                    &reference,
                ])
                .await?;
            text.trim().to_owned()
        } else {
            String::new()
        };
        let message = if message.is_empty() { name } else { &message };
        self.write_tag(name, &tag.commit, message, sign, true).await
    }

    async fn write_tag(
        &self,
        name: &str,
        commit: &str,
        message: &str,
        sign: bool,
        replace: bool,
    ) -> Result<()> {
        let mut args = vec!["tag", "--annotate"];
        if sign {
            args.push("--sign");
        } else {
            args.push("--no-sign");
        }
        if replace {
            args.push("--force");
        }
        // A line that starts with `#` belongs to the message.
        args.extend(["--cleanup=whitespace", "--file=-", "--", name, commit]);
        self.run_with_input(&args, message.as_bytes()).await?;
        Ok(())
    }

    /// Returns the object, with which the tag can be restored.
    pub async fn delete_tag(&self, name: &str) -> Result<String> {
        let tag = self.tag(name).await?;
        self.run(&["tag", "--delete", "--", name]).await?;
        Ok(tag.id)
    }

    pub async fn restore_tag(&self, name: &str, id: &str) -> Result<()> {
        self.check_tag_name(name).await?;
        check_ids(&[id.to_owned()])?;
        // The empty old value means: only if the tag does not exist.
        self.run(&["update-ref", &format!("refs/tags/{name}"), id, ""])
            .await?;
        Ok(())
    }

    /// Tags the main remote already has. In the background, it never asks for a
    /// password.
    pub async fn remote_tags(&self, background: bool) -> Result<Vec<RemoteTag>> {
        let remote = self.default_remote().await?;
        let network = match background {
            true => Network::Background,
            false => Network::Foreground,
        };
        let args = ["ls-remote", "--tags", "--quiet", "--", &remote];
        Ok(parse_remote_tags(&self.run_network(&args, network).await?))
    }

    /// The first lines of those commits that are here.
    pub async fn subjects(&self, commits: &[&str]) -> Result<HashMap<String, String>> {
        if commits.is_empty() {
            return Ok(HashMap::new());
        }
        let args = [
            "log",
            "--no-walk=unsorted",
            "--ignore-missing",
            "--format=%H%x1f%s",
            "--stdin",
        ];
        let output = self
            .run_with_input(&args, commits.join("\n").as_bytes())
            .await?;
        let text = String::from_utf8_lossy(&output);
        let pairs = text.lines().filter_map(|line| line.split_once('\x1f'));
        Ok(pairs
            .map(|(id, subject)| (id.to_owned(), subject.to_owned()))
            .collect())
    }

    /// Brings tags from the main remote. One that is here stays as it is.
    pub async fn fetch_tags(&self, names: &[String]) -> Result<()> {
        let words = self.words_to_fetch_tags(names).await?;
        let mut args = vec!["fetch", "--quiet"];
        args.extend(words.iter().map(String::as_str));
        self.run_network(&args, Network::Foreground).await?;
        Ok(())
    }

    /// For `git fetch`. The time of `FETCH_HEAD` says when there were news of
    /// all branches, so it is left alone.
    pub async fn words_to_fetch_tags(&self, names: &[String]) -> Result<Vec<String>> {
        if names.is_empty() {
            return Err(EngineError::code("bad_request"));
        }
        let options = ["--no-tags", "--no-write-fetch-head", "--"];
        let mut words = options.map(str::to_owned).to_vec();
        words.push(self.default_remote().await?);
        for name in names {
            self.check_tag_name(name).await?;
            words.push(format!("refs/tags/{name}:refs/tags/{name}"));
        }
        Ok(words)
    }

    /// Sends tags. Without `allow_unsigned`, tags without a signature stop it:
    /// a published tag should not be replaced later.
    pub async fn push_tags(&self, names: &[String], allow_unsigned: bool) -> Result<()> {
        if names.is_empty() {
            return Err(EngineError::code("bad_request"));
        }
        let known = self.tags().await?;
        let mut unsigned = Vec::new();
        for name in names {
            if find(&known, name)?.signature.is_none() {
                unsigned.push(name.as_str());
            }
        }
        if !unsigned.is_empty() && !allow_unsigned {
            return Err(EngineError::new("tag_unsigned", unsigned.join("\n")));
        }
        self.send(&self.words_to_push_tags(names).await?).await
    }

    pub async fn words_to_push_tags(&self, names: &[String]) -> Result<Vec<String>> {
        let mut words = vec!["--".to_owned(), self.default_remote().await?];
        for name in names {
            check_revision(name)?;
            words.push(format!("refs/tags/{name}:refs/tags/{name}"));
        }
        Ok(words)
    }

    async fn tag(&self, name: &str) -> Result<Tag> {
        find(&self.tags().await?, name).cloned()
    }

    async fn check_tag_name(&self, name: &str) -> Result<()> {
        let bad = || EngineError::new("git_bad_name", name);
        check_revision(name).map_err(|_| bad())?;
        self.run(&["check-ref-format", &format!("refs/tags/{name}")])
            .await
            .map_err(|_| bad())?;
        Ok(())
    }
}

fn find<'a>(tags: &'a [Tag], name: &str) -> Result<&'a Tag> {
    tags.iter()
        .find(|tag| tag.name == name)
        .ok_or_else(|| EngineError::new("git_unknown_revision", name))
}
