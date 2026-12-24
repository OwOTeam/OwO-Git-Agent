//! MCP servers the user has added, for "Ask AI" (ADR-0026).

use std::collections::HashMap;
use std::sync::{Arc, Mutex, Weak};
use std::time::{Duration, Instant};

use owo_git_domain::chat::Used;
use owo_git_domain::model::{AiPolicy, RepoEntry};
use owo_git_domain::task::Outcome;
use owo_git_domain::words;
use serde::{Deserialize, Serialize};
use serde_json::Value;

use super::terminals::random_id;
use super::{Workspace, lock};
use crate::ai::is_local_url;
use crate::error::{EngineError, Result};
use crate::mcp::{Client, RemoteTool, Way, free_name};
use crate::store::{Home, read_json, write_json};

const FILE: &str = "mcp.json";
const MOST_SERVERS: usize = 30;
/// Programs nobody has used for this long are ended.
const IDLE: Duration = Duration::from_secs(600);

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
}

/// A tool of a server, under the name the model uses.
#[derive(Clone)]
pub struct Offer {
    pub name: String,
    pub server: String,
    pub tool: RemoteTool,
    id: String,
    client: Arc<Client>,
}

struct Open {
    client: Arc<Client>,
    used: Instant,
}

type OpenServers = Mutex<HashMap<String, Open>>;

pub(super) struct Servers {
    list: Mutex<Vec<ToolServer>>,
    open: Arc<OpenServers>,
}

impl Servers {
    pub fn open(home: &Home) -> Result<Self> {
        Ok(Servers {
            list: Mutex::new(read_json(&home.config.join(FILE))?.unwrap_or_default()),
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
        let has_secret = self
            .secrets
            .get(&secret_of(&server.id), None)
            .await
            .is_some();
        ServerView { server, has_secret }
    }

    pub async fn add_tool_server(&self, change: ServerChange) -> Result<ServerView> {
        self.save_tool_server(random_id()?, change, true).await
    }

    pub async fn change_tool_server(&self, id: &str, change: ServerChange) -> Result<ServerView> {
        self.save_tool_server(id.to_owned(), change, false).await
    }

    async fn save_tool_server(
        &self,
        id: String,
        change: ServerChange,
        new: bool,
    ) -> Result<ServerView> {
        let name = change.name.trim().to_owned();
        if name.is_empty() || name.chars().count() > 60 {
            return Err(EngineError::new("bad_request", "name"));
        }
        let secret = change.secret.as_deref().map(str::trim);
        check(&change.reach, secret.unwrap_or_default())?;
        let server = ToolServer {
            id: id.clone(),
            name,
            reach: change.reach,
            on: change.on,
            allowed: change.allowed,
        };
        {
            let mut list = lock(&self.servers.list);
            let mut next = list.clone();
            match next.iter().position(|other| other.id == id) {
                Some(place) => next[place] = server.clone(),
                None if new && next.len() < MOST_SERVERS => next.push(server.clone()),
                None => return Err(EngineError::new("unknown_mcp_server", id)),
            }
            write_json(&self.home.config.join(FILE), &next)?;
            *list = next;
        }
        match secret {
            Some("") => self.secrets.remove(&secret_of(&id)).await?,
            Some(secret) => {
                self.secrets.set(&secret_of(&id), secret).await?;
            }
            None => {}
        }
        // The next use connects with the new settings.
        lock(&self.servers.open).remove(&id);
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
        self.secrets.remove(&secret_of(id)).await
    }

    /// Connects anew and lists what the server offers.
    pub async fn test_tool_server(&self, id: &str) -> Result<Vec<RemoteTool>> {
        let servers = lock(&self.servers.list).clone();
        let server = servers.into_iter().find(|server| server.id == id);
        let server = server.ok_or_else(|| EngineError::new("unknown_mcp_server", id))?;
        lock(&self.servers.open).remove(id);
        Ok(self.reach_server(&server).await?.tools.clone())
    }

    /// Everything the servers offer for a project, and the ones that cannot be
    /// reached.
    pub(super) async fn offers(self: &Arc<Self>, repo: &RepoEntry) -> (Vec<Offer>, Vec<Used>) {
        let mut servers = lock(&self.servers.list).clone();
        servers.retain(|server| server.on && may_use(repo, server));
        // All at once, because each program can take a while to start.
        let begin = |server: &ToolServer| {
            let (workspace, server) = (Arc::clone(self), server.clone());
            tokio::spawn(async move { workspace.reach_server(&server).await })
        };
        let connecting: Vec<_> = servers.iter().map(begin).collect();
        let (mut offers, mut missing) = (Vec::<Offer>::new(), Vec::new());
        for (server, client) in servers.iter().zip(connecting) {
            let broken = |error| EngineError::new("mcp_unreachable", format!("{error}"));
            match client.await.map_err(broken).and_then(|client| client) {
                Ok(client) => {
                    for tool in &client.tools {
                        let taken = |name: &str| offers.iter().any(|offer| offer.name == name);
                        let name = free_name(&server.name, &tool.name, taken);
                        offers.push(Offer {
                            name,
                            server: server.name.clone(),
                            tool: tool.clone(),
                            id: server.id.clone(),
                            client: Arc::clone(&client),
                        });
                    }
                }
                Err(error) => {
                    tracing::warn!(code = error.code, "MCP server not reached");
                    missing.push(Used {
                        tool: "connect".to_owned(),
                        about: error.code.to_owned(),
                        server: Some(server.name.clone()),
                        outcome: Outcome::Failed,
                    });
                }
            }
        }
        (offers, missing)
    }

    async fn reach_server(&self, server: &ToolServer) -> Result<Arc<Client>> {
        if let Some(open) = lock(&self.servers.open).get_mut(&server.id) {
            open.used = Instant::now();
            return Ok(Arc::clone(&open.client));
        }
        let secret = self.secrets.get(&secret_of(&server.id), None).await;
        let secret = secret.map(|(secret, _)| secret);
        let way = match &server.reach {
            Reach::Program { line } => Way::Program {
                words: words::split(line).unwrap_or_default(),
                variables: words::variables(&secret.unwrap_or_default()).unwrap_or_default(),
            },
            Reach::Address { url } => Way::Address {
                url: url.clone(),
                token: secret,
            },
        };
        let client = Arc::new(Client::connect(&way).await?);
        let open = Open {
            client: Arc::clone(&client),
            used: Instant::now(),
        };
        lock(&self.servers.open).insert(server.id.clone(), open);
        tokio::spawn(end_when_idle(
            Arc::downgrade(&self.servers.open),
            Arc::downgrade(&client),
            server.id.clone(),
        ));
        Ok(client)
    }

    pub(super) fn is_allowed(&self, offer: &Offer) -> bool {
        let servers = lock(&self.servers.list);
        let server = servers.iter().find(|server| server.id == offer.id);
        server.is_some_and(|server| server.allowed.contains(&offer.tool.name))
    }

    pub(super) fn allow_always(&self, offer: &Offer) -> Result<()> {
        let mut list = lock(&self.servers.list);
        let mut next = list.clone();
        if let Some(server) = next.iter_mut().find(|server| server.id == offer.id)
            && !server.allowed.contains(&offer.tool.name)
        {
            server.allowed.push(offer.tool.name.clone());
        }
        write_json(&self.home.config.join(FILE), &next)?;
        *list = next;
        Ok(())
    }

    pub(super) async fn use_offer(&self, offer: &Offer, input: &Value) -> Result<(String, bool)> {
        let result = offer.client.call(&offer.tool.name, input).await;
        let mut open = lock(&self.servers.open);
        if result
            .as_ref()
            .is_err_and(|error| error.code == "mcp_unreachable")
        {
            // It has ended. The next question starts it again.
            open.remove(&offer.id);
        } else if let Some(open) = open.get_mut(&offer.id) {
            open.used = Instant::now();
        }
        result
    }
}

async fn end_when_idle(open: Weak<OpenServers>, client: Weak<Client>, id: String) {
    loop {
        tokio::time::sleep(IDLE / 10).await;
        let (Some(open), Some(client)) = (open.upgrade(), client.upgrade()) else {
            return;
        };
        let mut open = lock(&open);
        let same = |found: &&Open| Arc::ptr_eq(&found.client, &client);
        let Some(found) = open.get(&id).filter(same) else {
            return;
        };
        if found.used.elapsed() > IDLE {
            open.remove(&id);
            return;
        }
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

/// A project whose code stays here is not described to a server elsewhere.
fn may_use(repo: &RepoEntry, server: &ToolServer) -> bool {
    let near = match &server.reach {
        Reach::Program { .. } => true,
        Reach::Address { url } => is_local_url(url),
    };
    near || repo.ai_policy == AiPolicy::Allow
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
