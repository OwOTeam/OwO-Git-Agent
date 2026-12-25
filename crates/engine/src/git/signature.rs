//! Checks signatures of commits and tags.

use std::collections::HashMap;

use owo_git_domain::address::github_repository;
use owo_git_domain::signature::{
    CHECK_FORMAT, Signature, SignatureKind, SignedObject, parse_checks, parse_objects,
    parse_tag_check,
};

use super::Git;
use super::run::Network;
use crate::error::{EngineError, Result};

/// Git starts one GnuPG process per signature, one after the other. Several
/// calls side by side make a page of commits appear quickly.
const PARALLEL: usize = 4;

/// Only complete ids: they cannot be mistaken for an option or a branch.
pub fn check_ids(ids: &[String]) -> Result<()> {
    let complete = |id: &String| {
        matches!(id.len(), 40 | 64) && id.bytes().all(|byte| byte.is_ascii_hexdigit())
    };
    match ids.iter().find(|id| !complete(id)) {
        Some(id) => Err(EngineError::new("git_unknown_revision", id)),
        None => Ok(()),
    }
}

impl Git {
    /// Commits and tag objects with the kind of their signature. Fast: nothing
    /// is checked.
    pub async fn signed_objects(&self, ids: &[String]) -> Result<Vec<SignedObject>> {
        check_ids(ids)?;
        if ids.is_empty() {
            return Ok(Vec::new());
        }
        let input = ids.join("\n") + "\n";
        let output = self
            .run_with_input(&["cat-file", "--batch"], input.as_bytes())
            .await?;
        Ok(parse_objects(&output))
    }

    /// Checks each signature with the keys on this computer. The answer has
    /// the order of the question and leaves out unknown ids.
    pub async fn signatures(&self, ids: &[String]) -> Result<Vec<Signature>> {
        let objects = self.signed_objects(ids).await?;
        let mut commits = Vec::new();
        let mut tags = Vec::new();
        for object in &objects {
            match object.kind {
                Some(kind) if object.tag => tags.push((object.id.clone(), kind)),
                Some(_) => commits.push(object.id.clone()),
                None => {}
            }
        }
        let mut checked: HashMap<String, Signature> = HashMap::new();
        let mut tasks = tokio::task::JoinSet::new();
        for part in commits.chunks(commits.len().div_ceil(PARALLEL).max(1)) {
            let (git, part) = (self.clone(), part.to_vec());
            tasks.spawn(async move { git.check_commits(&part).await });
        }
        for part in tags.chunks(tags.len().div_ceil(PARALLEL).max(1)) {
            let (git, part) = (self.clone(), part.to_vec());
            tasks.spawn(async move { git.check_tags(&part).await });
        }
        while let Some(result) = tasks.join_next().await {
            let part =
                result.map_err(|error| EngineError::new("io_failed", error.to_string()))??;
            checked.extend(part.into_iter().map(|item| (item.id.clone(), item)));
        }
        let answer = objects.into_iter().map(|object| {
            let Some(kind) = object.kind else {
                return Signature::unsigned(&object.id);
            };
            let mut signature = checked
                .remove(&object.id)
                .unwrap_or_else(|| Signature::unchecked(&object.id, kind));
            signature.kind = Some(kind);
            signature
        });
        Ok(answer.collect())
    }

    async fn check_commits(&self, ids: &[String]) -> Result<Vec<Signature>> {
        let mut args = vec!["log", "--no-walk=unsorted", CHECK_FORMAT];
        args.extend(ids.iter().map(String::as_str));
        args.push("--");
        Ok(parse_checks(&self.run(&args).await?))
    }

    async fn check_tags(&self, tags: &[(String, SignatureKind)]) -> Result<Vec<Signature>> {
        let mut checks = Vec::new();
        for (id, kind) in tags {
            // A bad or unknown signature is an answer, not a failure.
            let output = self
                .execute(&["verify-tag", "--raw", id], None, &[], Network::None)
                .await?;
            let status = String::from_utf8_lossy(&output.stderr);
            checks.push(parse_tag_check(id, *kind, &status));
        }
        Ok(checks)
    }

    /// Owner and name on github.com, if the main remote is there.
    pub async fn github_repository(&self) -> Option<(String, String)> {
        github_repository(&self.remote_url().await.ok()?)
    }

    pub async fn remote_url(&self) -> Result<String> {
        let remote = self.default_remote().await?;
        self.address_of(&remote).await
    }

    /// As Git uses it. It can contain a password, so it is never shown.
    pub async fn address_of(&self, remote: &str) -> Result<String> {
        self.line(&["remote", "get-url", "--", remote]).await
    }

    /// The same for pushing. It can be another one.
    pub async fn push_address(&self, remote: &str) -> Result<String> {
        self.line(&["remote", "get-url", "--push", "--", remote])
            .await
    }
}
