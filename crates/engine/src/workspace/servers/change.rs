//! What the user does with the list: adding, changing, trying and removing.

use std::collections::BTreeMap;

use owo_git_domain::mcp_market::{Answers, change_headers, change_variables};
use owo_git_domain::words;
use serde::Deserialize;

use super::origins::Origin;
use super::{FILE, LONGEST_NAME, Reach, ServerView, ToolServer, secret_of, told};
use crate::error::{EngineError, Result};
use crate::mcp::RemoteTool;
use crate::store::write_json;
use crate::workspace::terminals::random_id;
use crate::workspace::{Workspace, lock};

/// A server that is added by hand.
#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct NewServer {
    pub name: String,
    pub reach: Reach,
    pub on: bool,
    pub allowed: Vec<String>,
    /// A token for an address, or lines such as `NAME=value` for a program.
    #[serde(default)]
    pub secret: Option<String>,
}

/// Only what is different. A window can be older than what is stored, and must
/// not bring back what somebody has changed or forbidden in the meantime.
#[derive(Debug, Clone, Default, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct ServerChange {
    pub name: Option<String>,
    /// Not for a server from the directory.
    pub reach: Option<Reach>,
    pub on: Option<bool>,
    /// Tools that are asked about again.
    pub forbid: Vec<String>,
    /// As in `NewServer`. An empty text removes it.
    pub secret: Option<String>,
    /// For a server from the directory: single variables or headers by their
    /// names. An empty text removes one.
    pub fields: Answers,
    /// The same: whether a project without cloud models may use the program.
    pub projects: BTreeMap<String, bool>,
}

impl Workspace {
    pub async fn add_tool_server(&self, new: NewServer) -> Result<ServerView> {
        let secret = new.secret.as_deref().map(str::trim).unwrap_or_default();
        check(&new.reach, secret)?;
        let server = ToolServer {
            id: random_id()?,
            name: checked_name(&new.name)?,
            reach: new.reach.clone(),
            on: new.on,
            allowed: new.allowed.clone(),
        };
        let _whole = self.servers.whole.lock().await;
        // Not on the list if its key could not be kept: it would start without.
        let secret = (!secret.is_empty()).then_some(secret);
        let push = || self.push_server(&server);
        self.store(&server.id, secret, None, push).await?;
        Ok(self.server_view(server).await)
    }

    pub async fn change_tool_server(&self, id: &str, change: ServerChange) -> Result<ServerView> {
        let whole = self.servers.whole.lock().await;
        let old = self.tool_server(id)?;
        let origin = self.origin_of(&old);
        let mut secret = change.secret.as_deref().map(|text| text.trim().to_owned());
        let name = change.name.as_deref().map(checked_name).transpose()?;
        let reach = change.reach.unwrap_or_else(|| old.reach.clone());
        if reach != old.reach || secret.is_some() {
            check(&reach, secret.as_deref().unwrap_or_default())?;
        }
        let turns_on = change.on == Some(true) && !old.on;
        let next = match origin {
            // With another command it would be like one that was added by hand,
            // and get everything that a stranger does not get.
            Some(_) if reach != old.reach => return Err(EngineError::code("mcp_from_market")),
            Some(origin) if turns_on && !origin.ran => {
                return Err(EngineError::code("mcp_never_ran"));
            }
            Some(mut origin) => {
                if !change.fields.is_empty() {
                    let kept = self.kept_secret(id).await?;
                    let fresh = refilled(&reach, &kept, &origin, &change.fields)?;
                    secret = Some(fresh.0);
                    origin.headers = fresh.1;
                }
                for (project, may) in change.projects {
                    origin.projects.retain(|known| *known != project);
                    if may {
                        origin.projects.push(project);
                    }
                }
                Some(origin)
            }
            None if change.fields.is_empty() && change.projects.is_empty() => None,
            None => return Err(EngineError::new("bad_request", "not from the directory")),
        };
        let starts_anew = reach != old.reach || secret.is_some() || change.on == Some(false);
        self.store(id, secret.as_deref(), next, || {
            self.edit_server(id, |server| {
                if let Some(name) = name {
                    server.name = name;
                }
                server.reach = reach;
                server.on = change.on.unwrap_or(server.on);
                server.allowed.retain(|tool| !change.forbid.contains(tool));
            })
        })
        .await?;
        // The next use connects with the new settings.
        if starts_anew {
            self.servers.close(id);
        } else {
            lock(&self.servers.open).remove(id);
        }
        drop(whole);
        Ok(self.server_view(self.tool_server(id)?).await)
    }

    pub async fn remove_tool_server(&self, id: &str) -> Result<()> {
        // Before waiting for anybody: this may be why the user removes it.
        self.stop_tool_server(id)?;
        let _whole = self.servers.whole.lock().await;
        self.tool_server(id)?;
        self.servers.close(id);
        // The key first. Whatever goes wrong afterwards, it is not left behind
        // where nobody can remove it any more.
        self.secrets.remove(&secret_of(id)).await?;
        {
            let mut list = lock(&self.servers.list);
            let mut next = list.clone();
            next.retain(|server| server.id != id);
            write_json(&self.home.config.join(FILE), &next)?;
            *list = next;
        }
        // Without its server it says nothing, and the next start drops it.
        if let Err(error) = self.servers.origins.forget(id) {
            tracing::warn!(code = error.code, "origin of an MCP server not forgotten");
        }
        Ok(())
    }

    /// Connects anew and lists what the server offers. One from the directory
    /// that has never run is switched on, now that the user sees its tools.
    pub async fn test_tool_server(&self, id: &str) -> Result<Vec<RemoteTool>> {
        let server = self.tool_server(id)?;
        self.servers.close(id);
        let tools = self.reach_server(&server).await?.tools.clone();
        let _whole = self.servers.whole.lock().await;
        // It may have been changed or removed while it was starting.
        let now = self.tool_server(id)?;
        if let Some(mut origin) = self.origin_of(&now)
            && !origin.ran
            && now.reach == server.reach
        {
            origin.ran = true;
            let turn_on = || self.edit_server(id, |server| server.on = true);
            self.store(id, None, Some(origin), turn_on).await?;
        }
        Ok(tools)
    }

    /// Ends the program or the connection, also while it is still starting.
    pub fn stop_tool_server(&self, id: &str) -> Result<()> {
        self.tool_server(id)?;
        self.servers.close(id);
        Ok(())
    }
}

fn checked_name(name: &str) -> Result<String> {
    let name = name.trim();
    if name.is_empty() || name.chars().count() > LONGEST_NAME {
        return Err(EngineError::new("bad_request", "name"));
    }
    Ok(name.to_owned())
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
