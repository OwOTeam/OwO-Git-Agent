//! Releases with their notes and files.

use std::time::Duration;

use reqwest::{Body, Method, Url};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

use super::{GitHub, PAGE, Place, in_path, list, maybe, number, page_of, text};
use crate::error::{EngineError, Result};

const UPLOADS: &str = "https://uploads.github.com/";
const UPLOAD_TIMEOUT: Duration = Duration::from_secs(3600);

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Release {
    pub id: u64,
    pub tag: String,
    pub title: String,
    pub notes: String,
    /// Only people who may write see it.
    pub draft: bool,
    pub prerelease: bool,
    pub author: String,
    pub created_at: String,
    pub published_at: Option<String>,
    pub url: String,
    pub assets: Vec<Asset>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Asset {
    pub name: String,
    pub size: u64,
    pub downloads: u64,
    pub url: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct ReleasePage {
    pub releases: Vec<Release>,
    pub next_cursor: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct ReleaseNotes {
    pub title: String,
    pub notes: String,
}

/// What a person writes about a release.
#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ReleaseText {
    pub title: String,
    pub notes: String,
    pub draft: bool,
    pub prerelease: bool,
}

impl GitHub {
    pub async fn releases(&self, place: &Place, cursor: Option<&str>) -> Result<ReleasePage> {
        let page = page_of(cursor)?;
        let path = format!("/releases?per_page={PAGE}&page={page}");
        let answer = self.read(self.at(Method::GET, place, &path)).await?;
        let releases = list(&answer, release);
        let more = releases.len() == PAGE as usize;
        Ok(ReleasePage {
            releases,
            next_cursor: more.then(|| (page + 1).to_string()),
        })
    }

    /// GitHub writes a list of changes since the last release.
    pub async fn suggest_notes(&self, place: &Place, tag: &str) -> Result<ReleaseNotes> {
        self.need_tag(place, tag).await?;
        let request = self.at(Method::POST, place, "/releases/generate-notes");
        let answer = self.read(request.json(&json!({ "tag_name": tag }))).await?;
        Ok(ReleaseNotes {
            title: text(&answer["name"]),
            notes: text(&answer["body"]),
        })
    }

    pub async fn create_release(
        &self,
        place: &Place,
        tag: &str,
        words: &ReleaseText,
    ) -> Result<Release> {
        self.need_tag(place, tag).await?;
        let mut content = fields(words);
        content["tag_name"] = json!(tag);
        let request = self.at(Method::POST, place, "/releases").json(&content);
        Ok(release(&self.read(request).await?))
    }

    pub async fn update_release(
        &self,
        place: &Place,
        id: u64,
        words: &ReleaseText,
    ) -> Result<Release> {
        let request = self.at(Method::PATCH, place, &format!("/releases/{id}"));
        let answer = self.read(request.json(&fields(words))).await?;
        Ok(release(&answer))
    }

    /// Only drafts: others may already rely on a published release.
    pub async fn delete_draft(&self, place: &Place, id: u64) -> Result<()> {
        let path = format!("/releases/{id}");
        let found = self.read(self.at(Method::GET, place, &path)).await?;
        if found["draft"] != true {
            return Err(EngineError::new("github_outdated", "not a draft"));
        }
        self.send(self.at(Method::DELETE, place, &path)).await?;
        Ok(())
    }

    /// Passes a file on without keeping it in memory.
    pub async fn upload(
        &self,
        place: &Place,
        id: u64,
        name: &str,
        size: u64,
        content: Body,
    ) -> Result<Asset> {
        let path = format!("/releases/{id}");
        let found = self.read(self.at(Method::GET, place, &path)).await?;
        let address = text(&found["upload_url"]);
        // `https://uploads.github.com/…/assets{?name,label}`
        let address = address.split('{').next().unwrap_or_default();
        // The token goes along, so the address is not taken on trust.
        let own = format!("{}/", self.base_url);
        if !address.starts_with(UPLOADS) && !address.starts_with(&own) {
            return Err(EngineError::new("github_failed", "unknown upload address"));
        }
        let mut url = Url::parse(address)
            .map_err(|error| EngineError::new("github_failed", error.to_string()))?;
        url.query_pairs_mut().append_pair("name", name);
        let request = self
            .request_to(Method::POST, url.as_str())
            .timeout(UPLOAD_TIMEOUT)
            .header("content-type", "application/octet-stream")
            .header("content-length", size)
            .body(content);
        Ok(asset(&self.read(request).await?))
    }

    /// Without this, GitHub would make a tag of its own that is not signed.
    async fn need_tag(&self, place: &Place, tag: &str) -> Result<()> {
        let path = format!("/git/ref/tags/{}", in_path(tag));
        match self.send(self.at(Method::GET, place, &path)).await {
            Ok(_) => Ok(()),
            Err(error) if error.code == "github_not_found" => {
                Err(EngineError::new("release_tag_missing", tag))
            }
            Err(error) => Err(error),
        }
    }
}

fn fields(words: &ReleaseText) -> Value {
    json!({
        "name": words.title,
        "body": words.notes,
        "draft": words.draft,
        "prerelease": words.prerelease,
    })
}

fn release(value: &Value) -> Release {
    let tag = text(&value["tag_name"]);
    let title = maybe(&value["name"]).filter(|name| !name.is_empty());
    Release {
        id: number(&value["id"]),
        title: title.unwrap_or_else(|| tag.clone()),
        tag,
        notes: text(&value["body"]),
        draft: value["draft"] == true,
        prerelease: value["prerelease"] == true,
        author: text(&value["author"]["login"]),
        created_at: text(&value["created_at"]),
        published_at: maybe(&value["published_at"]),
        url: text(&value["html_url"]),
        assets: list(&value["assets"], asset),
    }
}

fn asset(value: &Value) -> Asset {
    Asset {
        name: text(&value["name"]),
        size: number(&value["size"]),
        downloads: number(&value["download_count"]),
        url: text(&value["browser_download_url"]),
    }
}
