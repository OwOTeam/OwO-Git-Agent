//! What the servers can do for one question.

use std::sync::{Arc, Weak};
use std::time::{Duration, Instant};

use owo_git_domain::chat::Used;
use owo_git_domain::mcp_market::unpack;
use owo_git_domain::model::{AiPolicy, RepoEntry};
use owo_git_domain::task::Outcome;
use owo_git_domain::words;
use serde_json::Value;

use super::origins::Origin;
use super::starting::Running;
use super::{FILE, OpenServers, Reach, ToolServer};
use crate::ai::is_local_url;
use crate::error::{EngineError, Result};
use crate::mcp::{Client, FIRST_START, RemoteTool, START, Way, free_name};
use crate::store::write_json;
use crate::workspace::{Workspace, lock};

/// Programs nobody has used for this long are ended.
const IDLE: Duration = Duration::from_secs(600);

/// A tool of a server, under the name the model uses.
#[derive(Clone)]
pub struct Offer {
    pub name: String,
    pub server: String,
    pub tool: RemoteTool,
    id: String,
    /// What the user agrees to. A newer version of the server is another thing.
    reach: Reach,
    client: Arc<Client>,
}

/// What is needed to connect once.
struct Start {
    way: Way,
    /// How long it may take.
    most: Duration,
    /// Once it has worked, this version is on this computer.
    is_fetched: bool,
    running: Running,
}

pub(super) struct Open {
    client: Arc<Client>,
    used: Instant,
}

impl Workspace {
    /// Everything the servers offer for a project, and the ones that cannot be
    /// reached.
    pub(in crate::workspace) async fn offers(
        self: &Arc<Self>,
        repo: &RepoEntry,
    ) -> (Vec<Offer>, Vec<Used>) {
        let project = self.project_id(&repo.id);
        let servers: Vec<ToolServer> = {
            // A server and its origin of the same moment.
            let _whole = self.servers.whole.lock().await;
            let mut servers = lock(&self.servers.list).clone();
            servers.retain(|server| {
                let origin = self.origin_of(server);
                server.on && may_use(repo.ai_policy, &project, server, origin.as_ref())
            });
            servers
        };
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
                            reach: server.reach.clone(),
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

    /// `server` is what the caller has seen. If it is another one by now, it is
    /// not started: neither the old command, nor one the caller knows nothing of.
    pub(super) async fn reach_server(&self, server: &ToolServer) -> Result<Arc<Client>> {
        let id = &server.id;
        self.is_still(server)?;
        if let Some(open) = lock(&self.servers.open).get_mut(id) {
            open.used = Instant::now();
            return Ok(Arc::clone(&open.client));
        }
        let start = self.start_of(server).await?;
        let client = tokio::select! {
            client = Client::connect(&start.way, start.most) => Arc::new(client?),
            () = start.running.stopped() => return Err(EngineError::code("mcp_stopped")),
        };
        {
            let mut open = lock(&self.servers.open);
            // Removed or changed in the meantime: nobody would ever end it.
            if start.running.is_stopped() {
                return Err(EngineError::code("mcp_stopped"));
            }
            self.is_still(server)?;
            let client = Arc::clone(&client);
            let used = Instant::now();
            open.insert(id.clone(), Open { client, used });
        }
        tokio::spawn(end_when_idle(
            Arc::downgrade(&self.servers.open),
            Arc::downgrade(&client),
            id.clone(),
        ));
        if start.is_fetched {
            self.has_been_fetched(server).await;
        }
        Ok(client)
    }

    fn is_still(&self, server: &ToolServer) -> Result<()> {
        let now = self.tool_server(&server.id)?;
        match now.reach == server.reach {
            true => Ok(()),
            false => Err(EngineError::code("mcp_stopped")),
        }
    }

    /// Everything about a server at the same moment. An update in between would
    /// otherwise start the old command without its origin, and that means with
    /// the whole environment of the user.
    async fn start_of(&self, server: &ToolServer) -> Result<Start> {
        let _whole = self.servers.whole.lock().await;
        self.is_still(server)?;
        let origin = self.origin_of(server);
        let secret = self.kept_secret(&server.id).await?;
        let way = match &server.reach {
            Reach::Program { line } => {
                let mut words = words::split(line).unwrap_or_default();
                if let (Some(_), Some(name)) = (&origin, words.first_mut()) {
                    let missing = || EngineError::new("mcp_program_missing", name.clone());
                    *name = self.runner(name).ok_or_else(missing)?;
                }
                Way::Program {
                    words,
                    variables: words::variables(&secret).unwrap_or_default(),
                    stranger: origin.is_some(),
                }
            }
            Reach::Address { url } => Way::Address {
                url: url.clone(),
                headers: unpack(
                    &secret,
                    origin.as_ref().map_or(&[], |origin| &origin.headers),
                ),
            },
        };
        // After an update as well: the new version is not here yet, either.
        let is_new = origin.is_some_and(|origin| !origin.fetched);
        Ok(Start {
            way,
            most: if is_new { FIRST_START } else { START },
            is_fetched: is_new,
            running: self.servers.starting.begin(&server.id),
        })
    }

    async fn has_been_fetched(&self, server: &ToolServer) {
        let _whole = self.servers.whole.lock().await;
        if self.is_still(server).is_err() || self.origin_of(server).is_none() {
            return;
        }
        let noted = self.servers.origins.change(|more| {
            if let Some(origin) = more.servers.get_mut(&server.id) {
                origin.fetched = true;
            }
        });
        // It works all the same. Only the next start may take longer again.
        if let Err(error) = noted {
            tracing::warn!(code = error.code, "first start of an MCP server not noted");
        }
    }

    pub(in crate::workspace) fn is_allowed(&self, offer: &Offer) -> bool {
        let servers = lock(&self.servers.list);
        let same = |server: &&ToolServer| server.id == offer.id && server.reach == offer.reach;
        let server = servers.iter().find(same);
        server.is_some_and(|server| server.allowed.contains(&offer.tool.name))
    }

    pub(in crate::workspace) fn allow_always(&self, offer: &Offer) -> Result<()> {
        let mut list = lock(&self.servers.list);
        let mut next = list.clone();
        if let Some(server) = next.iter_mut().find(|server| server.id == offer.id)
            && server.reach == offer.reach
            && !server.allowed.contains(&offer.tool.name)
        {
            server.allowed.push(offer.tool.name.clone());
        }
        write_json(&self.home.config.join(FILE), &next)?;
        *list = next;
        Ok(())
    }

    pub(in crate::workspace) async fn use_offer(
        &self,
        offer: &Offer,
        input: &Value,
    ) -> Result<(String, bool)> {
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

/// A project whose code stays here is not described to a server elsewhere. A
/// program from the market could pass it on, and nobody would see it, so it is
/// only used there if the user has let it in.
fn may_use(policy: AiPolicy, project: &str, server: &ToolServer, origin: Option<&Origin>) -> bool {
    let near = match &server.reach {
        Reach::Program { .. } => {
            origin.is_none_or(|origin| origin.projects.iter().any(|it| it == project))
        }
        Reach::Address { url } => is_local_url(url),
    };
    near || policy == AiPolicy::Allow
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_program_from_the_market_is_let_into_private_projects_one_by_one() {
        let server = |reach: Reach| ToolServer {
            id: "1".to_owned(),
            name: "Demo".to_owned(),
            reach,
            on: true,
            allowed: Vec::new(),
        };
        let line = "npx -y demo@1.0.0".to_owned();
        let program = server(Reach::Program { line });
        let origin = Origin {
            projects: vec!["mine".to_owned()],
            ..Origin::default()
        };
        for policy in [AiPolicy::Ask, AiPolicy::LocalOnly] {
            assert!(may_use(policy, "mine", &program, Some(&origin)));
            assert!(!may_use(policy, "other", &program, Some(&origin)));
            // Added by hand: as it always was.
            assert!(may_use(policy, "other", &program, None));
        }
        assert!(may_use(AiPolicy::Allow, "other", &program, Some(&origin)));
        let url = "https://mcp.example.com/mcp".to_owned();
        let address = server(Reach::Address { url });
        assert!(!may_use(
            AiPolicy::LocalOnly,
            "mine",
            &address,
            Some(&origin)
        ));
        assert!(may_use(AiPolicy::Allow, "other", &address, Some(&origin)));
    }
}
