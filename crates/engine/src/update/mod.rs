//! New versions of this program (ADR-0022): asks for the latest release,
//! downloads its archive, checks who signed it and unpacks it.
//!
//! GitHub learns nothing about the user: there is no sign-in and no id. What
//! arrives counts only if the signature fits the key in this program.

mod unpack;

use std::path::{Path, PathBuf};
use std::time::Duration;

use minisign_verify::{PublicKey, Signature};
use owo_git_domain::release::{is_about, package};
use reqwest::{Client, Response, StatusCode};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use tokio::io::AsyncWriteExt;

use crate::error::{EngineError, Result};
use crate::github::API;
use crate::store::Home;

/// Of this program.
pub const REPOSITORY: &str = "OwOTeam/OwO-Git-Agent";
/// The other half is with the owner of the project, and not at GitHub.
const KEY: &str = include_str!("release.pub");

const CONNECT: Duration = Duration::from_secs(20);
/// Between two pieces of the answer, not for all of it.
const SILENCE: Duration = Duration::from_secs(60);
/// Several times the usual size.
const LARGEST: u64 = 1024 * 1024 * 1024;
/// The newer kind that `minisign` makes has about 11 KB.
const LARGEST_SIGNATURE: u64 = 64 * 1024;
const LONGEST_NOTES: usize = 20_000;

/// A release that people can get. Whether it is newer is decided elsewhere.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Release {
    /// Without the `v` of the tag.
    pub version: String,
    /// Markdown.
    pub notes: String,
    pub page: String,
    pub published_at: Option<String>,
    /// For this system, if there is one that is signed.
    pub archive: Option<Archive>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Archive {
    /// Without the ending: also the name of the folder inside.
    pub package: String,
    pub name: String,
    pub url: String,
    pub signature_url: String,
    pub size: u64,
}

/// Where new versions come from.
pub struct Source {
    api: String,
    /// `None` until there is a key. Then nothing can be installed.
    key: Option<PublicKey>,
}

impl Source {
    /// `None` in tests that do not name a replacement: they must never ask
    /// the real service.
    pub fn new(home: &Home) -> Option<Self> {
        if !home.isolated {
            return Some(Source {
                api: API.to_owned(),
                key: PublicKey::decode(KEY).ok(),
            });
        }
        let key = std::env::var("OWO_GIT_AGENT_UPDATE_KEY").ok();
        let api = std::env::var("OWO_GIT_AGENT_GITHUB_API").ok()?;
        Some(Source::at(&api, key.as_deref()))
    }

    pub fn at(api: &str, key: Option<&str>) -> Self {
        Source {
            api: api.trim_end_matches('/').to_owned(),
            key: key.and_then(|key| PublicKey::from_base64(key).ok()),
        }
    }

    pub fn has_key(&self) -> bool {
        self.key.is_some()
    }

    /// `None` if nothing was released yet.
    pub async fn latest(&self) -> Result<Option<Release>> {
        let url = format!("{}/repos/{REPOSITORY}/releases/latest", self.api);
        let request = client()?
            .get(url)
            .header("Accept", "application/vnd.github+json");
        let response = request.send().await.map_err(unreachable)?;
        if response.status() == StatusCode::NOT_FOUND {
            return Ok(None);
        }
        let answer: Value = accepted(response)?.json().await.map_err(unreachable)?;
        Ok(read(&answer))
    }

    /// Puts the unpacked archive into `folder`, which is emptied first, and
    /// returns where the program lies. `progress` gets the bytes so far.
    pub async fn fetch(
        &self,
        archive: &Archive,
        folder: &Path,
        progress: impl Fn(u64),
    ) -> Result<PathBuf> {
        let key = self.key.as_ref();
        let key = key.ok_or_else(|| EngineError::code("update_not_possible"))?;
        let signature = self.signature(archive).await?;
        // Checked together with the file below, so a changed name is noticed.
        if !is_about(signature.trusted_comment(), &archive.name) {
            return Err(unsigned("the signature is for another file"));
        }
        let mut check = key.verify_stream(&signature).map_err(unsigned)?;

        clear(folder)?;
        std::fs::create_dir_all(folder)?;
        let place = folder.join("archive");
        let mut file = tokio::fs::File::create(&place).await?;
        let mut response = get(&archive.url).await?;
        let mut received = 0;
        while let Some(part) = response.chunk().await.map_err(unreachable)? {
            received += part.len() as u64;
            if received > LARGEST {
                return Err(EngineError::new("update_failed", "the file is too large"));
            }
            check.update(&part);
            file.write_all(&part).await?;
            progress(received);
        }
        file.flush().await?;
        drop(file);
        // Nothing has looked into the file before this line.
        check.finalize().map_err(unsigned)?;

        let (from, to) = (place.clone(), folder.to_path_buf());
        let zipped = archive.name.ends_with(".zip");
        tokio::task::spawn_blocking(move || unpack::unpack(&from, &to, zipped))
            .await
            .map_err(|error| EngineError::new("update_incomplete", error.to_string()))??;
        std::fs::remove_file(&place)?;
        Ok(folder.join(&archive.package))
    }

    async fn signature(&self, archive: &Archive) -> Result<Signature> {
        let mut response = get(&archive.signature_url).await?;
        let mut bytes = Vec::new();
        while let Some(part) = response.chunk().await.map_err(unreachable)? {
            bytes.extend_from_slice(&part);
            if bytes.len() as u64 > LARGEST_SIGNATURE {
                return Err(unsigned("the signature is too long"));
            }
        }
        Signature::decode(&String::from_utf8_lossy(&bytes)).map_err(unsigned)
    }
}

/// `None` for a release this program does not understand, such as a preview.
fn read(answer: &Value) -> Option<Release> {
    let tag = answer["tag_name"].as_str()?;
    let version = tag.strip_prefix('v')?;
    owo_git_domain::release::Version::parse(version)?;
    let notes = answer["body"].as_str().unwrap_or_default();
    Some(Release {
        version: version.to_owned(),
        notes: notes.chars().take(LONGEST_NOTES).collect(),
        // Not from the answer, because the interface makes a link of it.
        page: format!("https://github.com/{REPOSITORY}/releases/tag/{tag}"),
        published_at: answer["published_at"].as_str().map(str::to_owned),
        archive: archive_of(tag, &answer["assets"]),
    })
}

fn archive_of(tag: &str, assets: &Value) -> Option<Archive> {
    let package = package(tag, std::env::consts::OS, std::env::consts::ARCH)?;
    let ending = if cfg!(windows) { "zip" } else { "tar.gz" };
    let name = format!("{package}.{ending}");
    let find = |name: &str| {
        let mut all = assets.as_array()?.iter();
        all.find(|asset| asset["name"] == name)
    };
    let url = |asset: &Value| asset["browser_download_url"].as_str().map(str::to_owned);
    let (file, signature) = (find(&name)?, find(&format!("{name}.minisig"))?);
    Some(Archive {
        url: url(file)?,
        signature_url: url(signature)?,
        size: file["size"].as_u64().unwrap_or(0),
        package,
        name,
    })
}

/// Files of a release come from another host, so redirects are followed. No
/// secret is sent, and the signature is what counts.
fn client() -> Result<Client> {
    Client::builder()
        .connect_timeout(CONNECT)
        .read_timeout(SILENCE)
        .user_agent("owo-git-agent")
        .build()
        .map_err(unreachable)
}

async fn get(url: &str) -> Result<Response> {
    accepted(client()?.get(url).send().await.map_err(unreachable)?)
}

fn accepted(response: Response) -> Result<Response> {
    let status = response.status();
    if status.is_success() {
        return Ok(response);
    }
    Err(EngineError::new("update_failed", status.to_string()))
}

fn unreachable(error: reqwest::Error) -> EngineError {
    EngineError::new("update_unreachable", error.to_string())
}

fn unsigned(reason: impl std::fmt::Display) -> EngineError {
    EngineError::new("update_not_signed", reason.to_string())
}

/// Removes a folder with everything in it. It is fine if there is none.
pub fn clear(folder: &Path) -> Result<()> {
    match std::fs::remove_dir_all(folder) {
        Err(error) if error.kind() != std::io::ErrorKind::NotFound => Err(error.into()),
        _ => Ok(()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_key_is_there_or_clearly_missing() {
        // A damaged key would silently turn the installation off.
        assert!(PublicKey::decode(KEY).is_ok() || KEY.starts_with("untrusted comment: no key yet"));
    }
}
