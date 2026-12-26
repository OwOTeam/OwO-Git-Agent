//! Newer versions of servers from the directory. They are only looked for when
//! the user asks, and never put in place without showing what changes.

use std::time::Duration;

use owo_git_domain::mcp_market::{self, Answers, MarketServer, Refusal, Runner, Setting};
use serde::{Deserialize, Serialize};

use super::market::{MarketDetail, WayKind, agreed, origin, reach_of};
use super::origins::{News, Origin};
use super::{ServerView, ToolServer, kept_pairs};
use crate::error::{EngineError, Result};
use crate::mcp::market::Directory;
use crate::workspace::{Workspace, lock};

/// Between two questions, so that the directory is not flooded.
const PAUSE: Duration = Duration::from_millis(200);
const LONG_PAUSE: Duration = Duration::from_secs(2);

#[derive(Debug, Clone, Serialize)]
pub struct MarketUpdate {
    pub server: MarketServer,
    pub hash: String,
    /// The command or address, before and after.
    pub now: String,
    /// `None` if the new version cannot be used here.
    pub then: Option<String>,
    pub refusal: Option<Refusal>,
    /// Only what has no answer yet.
    pub settings: Vec<Setting>,
    pub missing: Vec<Runner>,
}

/// The user agrees to what `MarketUpdate` has shown.
#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Agreement {
    pub hash: String,
    /// To the settings of the update.
    pub answers: Answers,
}

impl Workspace {
    /// Asks the directory about every server that came from there. It hears
    /// their names, and nothing else.
    pub async fn check_mcp_market(&self) -> Result<Vec<ServerView>> {
        let directory = self.agreed_directory()?;
        let servers = lock(&self.servers.list).clone();
        for server in servers {
            let Some(origin) = self.origin_of(&server) else {
                continue;
            };
            let news = news(directory, &origin).await?;
            self.servers.origins.hear(&server.id, news);
            tokio::time::sleep(PAUSE).await;
        }
        Ok(self.tool_servers().await)
    }

    pub async fn mcp_market_update(&self, id: &str) -> Result<MarketUpdate> {
        let (server, origin, detail) = self.newer(id).await?;
        let way = WayKind::of(&server.reach).find(&detail.server);
        let known = match way {
            Some(way) => self.known_answers(&server, &origin, way).await,
            None => Answers::new(),
        };
        let settings = way.map_or(&[][..], |way| way.settings()).iter();
        let open = settings.filter(|setting| !known.contains_key(&setting.id));
        let other = detail.server.refusal.unwrap_or(Refusal::OtherKind);
        Ok(MarketUpdate {
            now: server.reach.place().to_owned(),
            then: way.and_then(|way| way.preview(&known)),
            refusal: way.is_none().then_some(other),
            settings: open.cloned().collect(),
            hash: detail.hash,
            missing: detail.missing,
            server: detail.server,
        })
    }

    /// The switch stays as it is. Every tool is asked about again: under the
    /// same name, it may now do something else.
    pub async fn update_from_mcp_market(&self, id: &str, wish: Agreement) -> Result<ServerView> {
        let (old, before, detail) = self.newer(id).await?;
        let kind = WayKind::of(&old.reach);
        let mut answers = match kind.find(&detail.server) {
            Some(way) => self.known_answers(&old, &before, way).await,
            None => Answers::new(),
        };
        answers.extend(wish.answers);
        let (filled, given) = agreed(&detail, &wish.hash, kind, &answers)?;
        let server = ToolServer {
            reach: reach_of(&filled.place),
            allowed: Vec::new(),
            ..old.clone()
        };
        let next = Origin {
            ran: before.ran,
            projects: before.projects.clone(),
            ..origin(&detail.server, &server.reach, &filled, given)
        };
        let secret = self.kept_secret(id).await;
        let kept = self
            .keep_from_market(&server, next, &filled.secret, false)
            .await;
        if let Err(error) = kept {
            // Back to the version that worked.
            let _ = self.keep_from_market(&old, before, &secret, false).await;
            return Err(error);
        }
        lock(&self.servers.open).remove(id);
        lock(&self.servers.origins.news).remove(id);
        Ok(self.server_view(server).await)
    }

    async fn newer(&self, id: &str) -> Result<(ToolServer, Origin, MarketDetail)> {
        let server = self.tool_server(id)?;
        let origin = self.origin_of(&server);
        let origin = origin.ok_or_else(|| EngineError::new("mcp_not_addable", &server.name))?;
        let detail = self.mcp_market_detail(&origin.name).await?;
        if !mcp_market::is_newer(&detail.server.version, &origin.version) {
            return Err(EngineError::code("no_update"));
        }
        Ok((server, origin, detail))
    }

    async fn known_answers(
        &self,
        server: &ToolServer,
        origin: &Origin,
        way: &mcp_market::Way,
    ) -> Answers {
        let secret = self.kept_secret(&server.id).await;
        let mut known = way.recover(&kept_pairs(&server.reach, &secret, &origin.headers));
        let fits = |id: &str, answer: &str| {
            let mut settings = way.settings().iter();
            settings.any(|setting| setting.id == id && setting.takes(answer))
        };
        let given = origin.given.iter().filter(|(id, answer)| fits(id, answer));
        known.extend(given.map(|(id, answer)| (id.clone(), answer.clone())));
        known
    }
}

async fn news(directory: &Directory, origin: &Origin) -> Result<Option<News>> {
    let mut answer = directory.newest(&origin.name).await;
    if matches!(&answer, Err(error) if error.code == "mcp_market_rate_limited") {
        tokio::time::sleep(LONG_PAUSE).await;
        answer = directory.newest(&origin.name).await;
    }
    let entry = match answer {
        Ok(entry) => entry,
        Err(error) if error.code == "unknown_market_server" => return Ok(Some(News::Gone)),
        Err(error) => return Err(error),
    };
    let Some(server) = mcp_market::read(&entry) else {
        return Err(EngineError::code("mcp_market_bad_answer"));
    };
    if server.refusal == Some(Refusal::Withdrawn) {
        return Ok(Some(News::Withdrawn));
    }
    let newer = mcp_market::is_newer(&server.version, &origin.version);
    Ok(newer.then_some(News::Newer(server.version)))
}
