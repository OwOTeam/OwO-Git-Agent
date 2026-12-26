//! Asks a directory of MCP servers. It has the interface of the official
//! registry, version 0.1, and could be exchanged for any other that has it
//! (ADR-0066). Nothing it says is trusted: `domain/mcp_market` decides what is
//! made of an entry.

use std::collections::HashMap;
use std::sync::{Mutex, PoisonError};
use std::time::{Duration, Instant};

use owo_git_domain::mcp_market::Entry;
use reqwest::{Client, Url};
use serde_json::Value;

use super::entry;
use crate::ai::directly_if_local;
use crate::error::{EngineError, Result};

/// The directory of GitHub, the only place where its address stands. With
/// `None`, the market is gone for everybody: that is how a version switches it
/// off, for example because GitHub does not want programs like this one to ask.
/// Servers that were added go on working, because nobody asks the directory
/// when they start.
pub const ADDRESS: Option<&str> = Some("https://api.mcp.github.com");

const TIMEOUT: Duration = Duration::from_secs(20);
/// Every entry brings a whole README, 20 of them half a megabyte.
const MOST_BYTES: usize = 5_000_000;
const MOST_RESULTS: &str = "20";
/// The directory itself says that an answer is good for this long.
const FRESH: Duration = Duration::from_secs(300);
const MOST_KEPT: usize = 40;

/// The entries that could be read, and how many could not.
#[derive(Debug, Clone, Default)]
pub struct Entries {
    pub list: Vec<Entry>,
    pub skipped: usize,
}

pub struct Directory {
    client: Client,
    address: Url,
    /// Only in memory, by the words that were looked for.
    kept: Mutex<HashMap<String, (Instant, Entries)>>,
}

impl Directory {
    pub fn new(address: &str) -> Result<Self> {
        let address = Url::parse(address).map_err(|_| EngineError::code("mcp_market_failed"))?;
        let client = directly_if_local(Client::builder(), address.as_str())
            .timeout(TIMEOUT)
            .user_agent("owo-git-agent")
            // The user has agreed to this place and not to another one.
            .redirect(reqwest::redirect::Policy::none())
            .build()
            .map_err(unreachable)?;
        Ok(Directory {
            client,
            address,
            kept: Mutex::default(),
        })
    }

    /// For the page, which says who is asked.
    pub fn host(&self) -> &str {
        self.address.host_str().unwrap_or_default()
    }

    /// Servers whose name or description contains the words.
    pub async fn search(&self, words: &str) -> Result<Entries> {
        if let Some((since, entries)) = self.kept().get(words)
            && since.elapsed() < FRESH
        {
            return Ok(entries.clone());
        }
        let query = [
            ("search", words),
            ("version", "latest"),
            ("limit", MOST_RESULTS),
        ];
        let answer = self.get(&["v0.1", "servers"], &query).await?;
        let list = answer["servers"]
            .as_array()
            .ok_or_else(|| EngineError::code("mcp_market_bad_answer"))?;
        let read: Vec<Entry> = list.iter().filter_map(entry::read).collect();
        let entries = Entries {
            skipped: list.len() - read.len(),
            list: read,
        };
        let mut kept = self.kept();
        kept.retain(|_, (since, _)| since.elapsed() < FRESH);
        if kept.len() < MOST_KEPT {
            kept.insert(words.to_owned(), (Instant::now(), entries.clone()));
        }
        Ok(entries)
    }

    /// The latest version of one server, as it is right now.
    pub async fn newest(&self, name: &str) -> Result<Entry> {
        let path = ["v0.1", "servers", name, "versions", "latest"];
        let answer = self.get(&path, &[]).await?;
        entry::read(&answer)
            .filter(|entry| entry.name == name)
            .ok_or_else(|| EngineError::code("mcp_market_bad_answer"))
    }

    pub fn forget(&self) {
        self.kept().clear();
    }

    fn kept(&self) -> std::sync::MutexGuard<'_, HashMap<String, (Instant, Entries)>> {
        self.kept.lock().unwrap_or_else(PoisonError::into_inner)
    }

    async fn get(&self, path: &[&str], query: &[(&str, &str)]) -> Result<Value> {
        let mut url = self.address.clone();
        // Encodes each part, so a name cannot lead to another address.
        url.path_segments_mut()
            .map_err(|()| EngineError::code("mcp_market_failed"))?
            .pop_if_empty()
            .extend(path);
        if !query.is_empty() {
            url.query_pairs_mut().extend_pairs(query);
        }
        let started = Instant::now();
        let mut response = self.client.get(url).send().await.map_err(unreachable)?;
        let status = response.status().as_u16();
        let milliseconds = started.elapsed().as_millis() as u64;
        // Never the words: they say what somebody is interested in.
        tracing::info!(status, milliseconds, "MCP directory");
        match status {
            200 => {}
            404 => return Err(EngineError::code("unknown_market_server")),
            429 => return Err(EngineError::code("mcp_market_rate_limited")),
            _ => return Err(EngineError::new("mcp_market_failed", status.to_string())),
        }
        let mut bytes = Vec::new();
        while let Some(chunk) = response.chunk().await.map_err(unreachable)? {
            bytes.extend_from_slice(&chunk);
            if bytes.len() > MOST_BYTES {
                return Err(EngineError::new("mcp_market_bad_answer", "too long"));
            }
        }
        serde_json::from_slice(&bytes)
            .map_err(|_| EngineError::new("mcp_market_bad_answer", "no JSON"))
    }
}

/// The address is removed: it contains the words.
fn unreachable(error: reqwest::Error) -> EngineError {
    EngineError::new("mcp_market_unreachable", error.without_url().to_string())
}
