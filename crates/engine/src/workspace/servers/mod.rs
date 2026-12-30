//! MCP servers the user has added, for "Ask AI" (ADR-0026). Some of them come
//! from a directory (ADR-0066).

mod change;
mod market;
mod offers;
mod origins;
mod starting;
mod updates;

use std::collections::{HashMap, VecDeque};
use std::path::PathBuf;
use std::sync::{Arc, Mutex};

use owo_git_domain::mcp_market::{MarketServer, Shown, Wrong};
use owo_git_domain::words;
use serde::{Deserialize, Serialize};

use super::{Workspace, lock};
use crate::error::{EngineError, Result};
use crate::mcp::market::Directory;
use crate::store::{Home, read_json, write_json};
pub use change::{NewServer, ServerChange};
pub use market::{Addition, MarketDetail, MarketPage, MarketShown, WayKind};
pub use offers::Offer;
use offers::Open;
pub use origins::{FieldView, News, OriginView};
use origins::{Origin, Origins};
use starting::Starting;
pub use updates::{Agreement, MarketUpdate, UpdateShown};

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
    /// The keyring does not say right now whether there are any.
    pub secret_unread: bool,
    /// It is being connected right now, which can take minutes.
    pub starting: bool,
    /// Only for a server from the directory.
    pub origin: Option<OriginView>,
}

type OpenServers = Mutex<HashMap<String, Open>>;

pub(super) struct Servers {
    list: Mutex<Vec<ToolServer>>,
    origins: Origins,
    /// `None` if this version has no market.
    directory: Option<Directory>,
    /// What the directory said about servers that somebody looks at, by its hash.
    seen: Mutex<VecDeque<(String, MarketServer)>>,
    /// Where `npx` and the others are, if not where the system looks.
    runners: Option<PathBuf>,
    /// Held while the place, the origin and the key of a server are read or
    /// written. They are in three places and only make sense together: without
    /// its origin, a stranger would be started like a program of the user.
    whole: tokio::sync::Mutex<()>,
    open: Arc<OpenServers>,
    starting: Arc<Starting>,
}

impl Servers {
    pub fn open(home: &Home) -> Result<Self> {
        let list: Vec<ToolServer> = read_json(&home.config.join(FILE))?.unwrap_or_default();
        Ok(Servers {
            origins: Origins::open(home, &list)?,
            directory: market::directory(home)?,
            runners: None,
            list: Mutex::new(list),
            seen: Mutex::default(),
            whole: tokio::sync::Mutex::default(),
            open: Arc::default(),
            starting: Arc::default(),
        })
    }

    /// Ends what runs, and stops what is still starting.
    fn close(&self, id: &str) {
        // In this order: what is ready in between is then found in `open`.
        self.starting.stop(id);
        lock(&self.open).remove(id);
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
        let secret_unread = secret.is_err();
        let secret = secret.unwrap_or_default();
        let origin = self.origin_of(&server);
        ServerView {
            secret_unread,
            has_secret: !secret.is_empty(),
            starting: self.servers.starting.has(&server.id),
            origin: origin.map(|origin| {
                let filled = kept_pairs(&server.reach, &secret, &origin.headers);
                let with = Shown::of(&server.reach.as_place(), &filled, &origin.clear).with;
                let is_filled = |name: &str| filled.iter().any(|(known, _)| known == name);
                let fields = origin.fields.into_iter().map(|field| FieldView {
                    filled: is_filled(&field.name),
                    name: field.name,
                });
                OriginView {
                    with,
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
    async fn kept_secret(&self, id: &str) -> Result<String> {
        let secret = self.secrets.get(&secret_of(id)).await?;
        Ok(secret.map(|(secret, _)| secret).unwrap_or_default())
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

    /// For a server that was not there before.
    fn push_server(&self, server: &ToolServer) -> Result<()> {
        let mut list = lock(&self.servers.list);
        if list.len() >= MOST_SERVERS {
            return Err(EngineError::new("unknown_mcp_server", &server.id));
        }
        let mut next = list.clone();
        next.push(server.clone());
        write_json(&self.home.config.join(FILE), &next)?;
        *list = next;
        Ok(())
    }

    /// Changes what is on the list right now, and not an older copy.
    fn edit_server(&self, id: &str, edit: impl FnOnce(&mut ToolServer)) -> Result<()> {
        let mut list = lock(&self.servers.list);
        let mut next = list.clone();
        let server = next.iter_mut().find(|server| server.id == id);
        edit(server.ok_or_else(|| EngineError::new("unknown_mcp_server", id))?);
        write_json(&self.home.config.join(FILE), &next)?;
        *list = next;
        Ok(())
    }

    /// The key, the origin and last the list, so that everything the list names
    /// is complete. If one of them cannot be written, all are as before. Only
    /// while `Servers::whole` is held.
    async fn store(
        &self,
        id: &str,
        secret: Option<&str>,
        origin: Option<Origin>,
        write_list: impl FnOnce() -> Result<()>,
    ) -> Result<()> {
        let secret_before = match secret {
            Some(_) => Some(self.kept_secret(id).await?),
            None => None,
        };
        let origins = &self.servers.origins;
        let changes_origin = origin.is_some();
        let origin_before = origins.read(|more| more.servers.get(id).cloned());
        let put = |origin: Option<Origin>| {
            origins.change(|more| match origin {
                Some(origin) => drop(more.servers.insert(id.to_owned(), origin)),
                None => drop(more.servers.remove(id)),
            })
        };
        let mut stored = match secret {
            Some(secret) => self.keep_secret(id, secret).await,
            None => Ok(()),
        };
        if stored.is_ok() && changes_origin {
            stored = put(origin);
        }
        if stored.is_ok() {
            stored = write_list();
        }
        if stored.is_err() {
            if let Some(before) = secret_before {
                let _ = self.keep_secret(id, &before).await;
            }
            if changes_origin {
                let _ = put(origin_before);
            }
        }
        stored
    }
}

/// Variables or headers, by their names.
fn kept_pairs(reach: &Reach, secret: &str, headers: &[String]) -> Vec<(String, String)> {
    match reach {
        Reach::Program { .. } => words::variables(secret).unwrap_or_default(),
        Reach::Address { .. } => owo_git_domain::mcp_market::unpack(secret, headers),
    }
}

/// Names the field, and never what was entered.
fn told(wrong: &Wrong) -> EngineError {
    match wrong {
        Wrong::Missing(names) => EngineError::new("mcp_setting_missing", names.join(", ")),
        Wrong::Invalid(name) => EngineError::new("mcp_setting_invalid", name),
    }
}

fn secret_of(id: &str) -> String {
    format!("mcp:{id}")
}
