//! MCP servers the user has added, for "Ask AI" (ADR-0026). Some of them come
//! from a directory (ADR-0066).

mod market;
mod offers;
mod origins;
mod updates;

use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::{Arc, Mutex};

use owo_git_domain::mcp_market::{Answers, Wrong, change_headers, change_variables};
use owo_git_domain::words;
use serde::{Deserialize, Serialize};

use super::terminals::random_id;
use super::{Workspace, lock};
use crate::error::{EngineError, Result};
use crate::mcp::RemoteTool;
use crate::mcp::market::Directory;
use crate::store::{Home, read_json, write_json};
pub use market::{Addition, MarketDetail, MarketPage, WayKind};
pub use offers::Offer;
use offers::Open;
pub use origins::{FieldView, News, OriginView};
use origins::{Origin, Origins};
pub use updates::{Agreement, MarketUpdate};

const FILE: &str = "mcp.json";
const MOST_SERVERS: usize = 30;
const LONGEST_NAME: usize = 60;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case", deny_unknown_fields)]
pub enum Reach {
    /// A command line. The program is started when it is needed.
    Program {
        line: String,
    },
    Address {
        url: String,
    },
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ToolServer {
    pub id: String,
    pub name: String,
    pub reach: Reach,
    pub on: bool,
    /// Tools that are used without asking.
    pub allowed: Vec<String>,
}

#[derive(Debug, Clone, Serialize)]
pub struct ServerView {
    #[serde(flatten)]
    pub server: ToolServer,
    /// There is a token, or there are variables. They are never shown.
    pub has_secret: bool,
    /// Only for a server from the directory.
    pub origin: Option<OriginView>,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ServerChange {
    pub name: String,
    pub reach: Reach,
    pub on: bool,
    pub allowed: Vec<String>,
    /// A token for an address, or lines such as `NAME=value` for a program.
    /// `None` keeps what is stored, and an empty text removes it.
    pub secret: Option<String>,
    /// For a server from the directory: single variables or headers by their
    /// names. An empty text removes one.
    #[serde(default)]
    pub fields: Answers,
    /// The same: projects without cloud models that may use the program.
    /// `None` keeps them.
    #[serde(default)]
    pub projects: Option<Vec<String>>,
}

type OpenServers = Mutex<HashMap<String, Open>>;

pub(super) struct Servers {
    list: Mutex<Vec<ToolServer>>,
    origins: Origins,
    /// `None` if this version has no market.
    directory: Option<Directory>,
    /// Where `npx` and the others are, if not where the system looks.
    runners: Option<PathBuf>,
    open: Arc<OpenServers>,
}

impl Servers {
    pub fn open(home: &Home) -> Result<Self> {
        let list: Vec<ToolServer> = read_json(&home.config.join(FILE))?.unwrap_or_default();
        Ok(Servers {
            origins: Origins::open(home, &list)?,
            directory: market::directory(home)?,
            runners: None,
            list: Mutex::new(list),
            open: Arc::default(),
        })
    }
}

impl Workspace {
    pub async fn tool_servers(&self) -> Vec<ServerView> {
        let servers = lock(&self.servers.list).clone();
        let mut views = Vec::new();
        for server in servers {
            views.push(self.server_view(server).await);
        }
        views
    }

    async fn server_view(&self, server: ToolServer) -> ServerView {
        let secret = self.kept_secret(&server.id).await;
        let origin = self.origin_of(&server);
        ServerView {
            has_secret: !secret.is_empty(),
            origin: origin.map(|origin| {
                let filled = kept_pairs(&server.reach, &secret, &origin.headers);
                let is_filled = |name: &str| filled.iter().any(|(known, _)| known == name);
                let fields = origin.fields.into_iter().map(|field| FieldView {
                    filled: is_filled(&field.name),
                    name: field.name,
                });
                OriginView {
                    fields: fields.collect(),
                    news: lock(&self.servers.origins.news).get(&server.id).cloned(),
                    name: origin.name,
                    version: origin.version,
                    ran: origin.ran,
                    projects: origin.projects,
                }
            }),
            server,
        }
    }

    /// Empty if there is none.
    async fn kept_secret(&self, id: &str) -> String {
        let secret = self.secrets.get(&secret_of(id), None).await;
        secret.map(|(secret, _)| secret).unwrap_or_default()
    }

    async fn keep_secret(&self, id: &str, secret: &str) -> Result<()> {
        match secret {
            "" => self.secrets.remove(&secret_of(id)).await,
            _ => self.secrets.set(&secret_of(id), secret).await.map(drop),
        }
    }

    fn tool_server(&self, id: &str) -> Result<ToolServer> {
        let servers = lock(&self.servers.list);
        let server = servers.iter().find(|server| server.id == id);
        server
            .cloned()
            .ok_or_else(|| EngineError::new("unknown_mcp_server", id))
    }

    /// Writes the list with this server in it.
    fn keep_server(&self, server: &ToolServer, new: bool) -> Result<()> {
        let mut list = lock(&self.servers.list);
        let mut next = list.clone();
        match next.iter().position(|other| other.id == server.id) {
            Some(place) => next[place] = server.clone(),
            None if new && next.len() < MOST_SERVERS => next.push(server.clone()),
            None => return Err(EngineError::new("unknown_mcp_server", &server.id)),
        }
        write_json(&self.home.config.join(FILE), &next)?;
        *list = next;
        Ok(())
    }

    pub async fn add_tool_server(&self, change: ServerChange) -> Result<ServerView> {
        let secret = change.secret.as_deref().map(str::trim).unwrap_or_default();
        let server = checked(random_id()?, &change, secret)?;
        self.keep_server(&server, true)?;
        self.keep_secret(&server.id, secret).await?;
        Ok(self.server_view(server).await)
    }

    pub async fn change_tool_server(&self, id: &str, change: ServerChange) -> Result<ServerView> {
        let old = self.tool_server(id)?;
        let given = change.secret.as_deref().map(str::trim);
        let server = checked(id.to_owned(), &change, given.unwrap_or_default())?;
        let origin = self.origin_of(&old);
        let mut secret = given.map(str::to_owned);
        match origin {
            // Changed by hand, so from now on it is like any other.
            Some(_) if server.reach != old.reach => {
                self.keep_server(&server, false)?;
                self.servers.origins.forget(id)?;
            }
            Some(origin) => {
                if server.on && !old.on && !origin.ran {
                    return Err(EngineError::code("mcp_never_ran"));
                }
                let mut headers = origin.headers.clone();
                if !change.fields.is_empty() {
                    let kept = self.kept_secret(id).await;
                    let fresh = refilled(&server.reach, &kept, &origin, &change.fields)?;
                    secret = Some(fresh.0);
                    headers = fresh.1;
                }
                self.servers.origins.change(|more| {
                    if let Some(origin) = more.servers.get_mut(id) {
                        origin.headers = headers;
                        if let Some(projects) = change.projects {
                            origin.projects = projects;
                        }
                    }
                })?;
                self.keep_server(&server, false)?;
            }
            None => self.keep_server(&server, false)?,
        }
        if let Some(secret) = secret {
            self.keep_secret(id, &secret).await?;
        }
        // The next use connects with the new settings.
        lock(&self.servers.open).remove(id);
        Ok(self.server_view(server).await)
    }

    pub async fn remove_tool_server(&self, id: &str) -> Result<()> {
        {
            let mut list = lock(&self.servers.list);
            let next: Vec<_> = list
                .iter()
                .filter(|server| server.id != id)
                .cloned()
                .collect();
            if next.len() == list.len() {
                return Err(EngineError::new("unknown_mcp_server", id));
            }
            write_json(&self.home.config.join(FILE), &next)?;
            *list = next;
        }
        lock(&self.servers.open).remove(id);
        self.servers.origins.forget(id)?;
        self.secrets.remove(&secret_of(id)).await
    }

    /// Connects anew and lists what the server offers. One from the directory
    /// that has never run is switched on, now that the user sees its tools.
    pub async fn test_tool_server(&self, id: &str) -> Result<Vec<RemoteTool>> {
        let server = self.tool_server(id)?;
        lock(&self.servers.open).remove(id);
        let tools = self.reach_server(&server).await?.tools.clone();
        // It may have been changed or removed while it was starting.
        let now = self.tool_server(id)?;
        if now.reach == server.reach && self.origin_of(&now).is_some_and(|origin| !origin.ran) {
            self.servers.origins.change(|more| {
                if let Some(origin) = more.servers.get_mut(id) {
                    origin.ran = true;
                }
            })?;
            self.keep_server(&ToolServer { on: true, ..now }, false)?;
        }
        Ok(tools)
    }
}

fn checked(id: String, change: &ServerChange, secret: &str) -> Result<ToolServer> {
    let name = change.name.trim().to_owned();
    if name.is_empty() || name.chars().count() > LONGEST_NAME {
        return Err(EngineError::new("bad_request", "name"));
    }
    check(&change.reach, secret)?;
    Ok(ToolServer {
        id,
        name,
        reach: change.reach.clone(),
        on: change.on,
        allowed: change.allowed.clone(),
    })
}

/// Variables or headers, by their names.
fn kept_pairs(reach: &Reach, secret: &str, headers: &[String]) -> Vec<(String, String)> {
    match reach {
        Reach::Program { .. } => words::variables(secret).unwrap_or_default(),
        Reach::Address { .. } => owo_git_domain::mcp_market::unpack(secret, headers),
    }
}

/// What is kept, with some new values in it, and the names of the headers.
fn refilled(
    reach: &Reach,
    kept: &str,
    origin: &Origin,
    answers: &Answers,
) -> Result<(String, Vec<String>)> {
    let fresh = match reach {
        Reach::Program { .. } => {
            change_variables(kept, &origin.fields, answers).map(|secret| (secret, Vec::new()))
        }
        Reach::Address { .. } => change_headers(kept, &origin.headers, &origin.fields, answers),
    };
    fresh.map_err(|wrong| told(&wrong))
}

/// Names the field, and never what was entered.
fn told(wrong: &Wrong) -> EngineError {
    match wrong {
        Wrong::Missing(names) => EngineError::new("mcp_setting_missing", names.join(", ")),
        Wrong::Invalid(name) => EngineError::new("mcp_setting_invalid", name),
    }
}

fn check(reach: &Reach, secret: &str) -> Result<()> {
    match reach {
        Reach::Program { line } => {
            if words::split(line).is_none_or(|words| words.is_empty()) {
                return Err(EngineError::code("mcp_bad_address"));
            }
            if words::variables(secret).is_none() {
                return Err(EngineError::code("mcp_bad_variables"));
            }
            Ok(())
        }
        Reach::Address { url } => crate::ai::check_url(url)
            .map_err(|error| EngineError::new("mcp_bad_address", error.detail)),
    }
}

fn secret_of(id: &str) -> String {
    format!("mcp:{id}")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn checks_what_the_user_entered() {
        let program = |line: &str| Reach::Program {
            line: line.to_owned(),
        };
        let address = |url: &str| Reach::Address {
            url: url.to_owned(),
        };
        assert!(check(&program("npx -y server"), "TOKEN=x").is_ok());
        assert!(check(&program("npx 'open"), "").is_err());
        assert!(check(&program("npx"), "no variable").is_err());
        assert!(check(&address("https://example.com/mcp"), "any token").is_ok());
        assert!(check(&address("http://127.0.0.1:9/mcp"), "").is_ok());
        assert!(check(&address("http://example.com/mcp"), "").is_err());
    }
}
