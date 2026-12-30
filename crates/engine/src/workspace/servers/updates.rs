//! Newer versions of servers from the directory. They are only looked for when
//! the user asks, and never put in place without showing what changes.

use std::cmp::Ordering;
use std::time::Duration;

use owo_git_domain::mcp_market::{
    self, Answers, MarketServer, Refusal, Runner, Setting, Shown, Way, server_of,
};
use serde::{Deserialize, Serialize};

use super::market::{MarketDetail, MarketShown, WayKind, agreed, origin, reach_of, seen_of};
use super::origins::{News, Origin};
use super::{ServerView, ToolServer, kept_pairs, told};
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
    /// What is used now. What comes after it depends on the answers, see
    /// `UpdateShown`.
    pub now: Shown,
    /// If the new version cannot be used here.
    pub refusal: Option<Refusal>,
    pub missing: Vec<Runner>,
}

/// What the new version would be with these answers.
#[derive(Debug, Clone, Serialize)]
pub struct UpdateShown {
    #[serde(flatten)]
    pub shown: MarketShown,
    /// Only what has no answer yet.
    pub settings: Vec<Setting>,
    /// Another server than now would get what is kept for the old one. So the
    /// keys are asked for again. This is its name.
    pub elsewhere: Option<String>,
}

/// The user agrees to what `UpdateShown` has shown.
#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Agreement {
    pub hash: String,
    /// From `UpdateShown`.
    pub seen: String,
    /// To the settings of the update.
    pub answers: Answers,
}

/// The answers for a newer version: the old ones where they still count, and
/// the new ones.
struct Merged {
    answers: Answers,
    open: Vec<Setting>,
    elsewhere: Option<String>,
}

impl Workspace {
    /// Asks the directory about every server that came from there. It hears
    /// their names, and nothing else. One that cannot be read does not keep the
    /// others from being asked about, because one of them may be harmful.
    pub async fn check_mcp_market(&self) -> Result<Vec<ServerView>> {
        let directory = self.agreed_directory()?;
        let servers = lock(&self.servers.list).clone();
        let (mut heard, mut problem) = (false, None);
        for server in servers {
            let Some(origin) = self.origin_of(&server) else {
                continue;
            };
            // Without a connection, the others would only take time.
            let gone = |error: &EngineError| error.code == "mcp_market_unreachable";
            let answer = match &problem {
                Some(error) if gone(error) => Ok(Some(News::Unknown)),
                _ => news(directory, &origin).await,
            };
            let news = answer.unwrap_or_else(|error| {
                tracing::warn!(code = error.code, "MCP server not looked up");
                problem = Some(error);
                Some(News::Unknown)
            });
            heard |= news != Some(News::Unknown);
            self.servers.origins.hear(&server.id, news);
            tokio::time::sleep(PAUSE).await;
        }
        match problem {
            Some(error) if !heard => Err(error),
            _ => Ok(self.tool_servers().await),
        }
    }

    pub async fn mcp_market_update(&self, id: &str) -> Result<MarketUpdate> {
        let (server, origin, detail) = self.newer(id).await?;
        let way = WayKind::of(&server.reach).find(&detail.server);
        let other = detail.server.refusal.unwrap_or(Refusal::OtherKind);
        let secret = self.kept_secret(id).await?;
        let kept = kept_pairs(&server.reach, &secret, &origin.headers);
        Ok(MarketUpdate {
            now: Shown::of(&server.reach.as_place(), &kept, &origin.clear),
            refusal: way.is_none().then_some(other),
            hash: detail.hash,
            missing: detail.missing,
            server: detail.server,
        })
    }

    /// The new version with these answers, in the way in which it would be kept.
    pub async fn show_mcp_market_update(
        &self,
        id: &str,
        hash: &str,
        answers: Answers,
    ) -> Result<UpdateShown> {
        let new = self.seen_server(hash)?;
        let _whole = self.servers.whole.lock().await;
        let server = self.tool_server(id)?;
        let origin = self.origin_of(&server);
        let (Some(origin), Some(way)) = (origin, WayKind::of(&server.reach).find(&new)) else {
            return Err(EngineError::new("mcp_not_addable", &server.name));
        };
        let merged = self.answers_for(&server, &origin, way, answers).await?;
        let shown = way.shown(&merged.answers).map_err(|wrong| told(&wrong))?;
        let seen = seen_of(hash, &shown);
        Ok(UpdateShown {
            shown: MarketShown { shown, seen },
            settings: merged.open,
            elsewhere: merged.elsewhere,
        })
    }

    /// The switch stays as it is. Every tool is asked about again: under the
    /// same name, it may now do something else.
    pub async fn update_from_mcp_market(&self, id: &str, wish: Agreement) -> Result<ServerView> {
        let (_, before, detail) = self.newer(id).await?;
        let _whole = self.servers.whole.lock().await;
        // Somebody may have updated it while the directory answered.
        let old = self.tool_server(id)?;
        let same = |origin: &Origin| origin.version == before.version;
        let before = self.origin_of(&old).filter(same);
        let before = before.ok_or_else(|| EngineError::code("mcp_market_changed"))?;
        let kind = WayKind::of(&old.reach);
        let answers = match kind.find(&detail.server) {
            Some(way) => {
                self.answers_for(&old, &before, way, wish.answers)
                    .await?
                    .answers
            }
            None => wish.answers,
        };
        let agreement = (wish.hash.as_str(), wish.seen.as_str());
        let filled = agreed(&detail, agreement, kind, &answers)?;
        let next = Origin {
            ran: before.ran,
            projects: before.projects,
            ..origin(&detail.server, &filled)
        };
        self.store(id, Some(&filled.secret), Some(next), || {
            self.edit_server(id, |server| {
                server.reach = reach_of(&filled.place);
                server.allowed.clear();
            })
        })
        .await?;
        self.servers.close(id);
        lock(&self.servers.origins.news).remove(id);
        Ok(self.server_view(self.tool_server(id)?).await)
    }

    async fn newer(&self, id: &str) -> Result<(ToolServer, Origin, MarketDetail)> {
        let server = self.tool_server(id)?;
        let origin = self.origin_of(&server);
        let origin = origin.ok_or_else(|| EngineError::new("mcp_not_addable", &server.name))?;
        let detail = self.mcp_market_detail(&origin.name).await?;
        match mcp_market::compare(&detail.server.version, &origin.version) {
            Ordering::Greater => Ok((server, origin, detail)),
            _ => Err(EngineError::code("no_update")),
        }
    }

    async fn answers_for(
        &self,
        server: &ToolServer,
        origin: &Origin,
        way: &Way,
        wish: Answers,
    ) -> Result<Merged> {
        let fits = |id: &str, answer: &str| {
            let mut settings = way.settings().iter();
            let setting = settings.find(|setting| setting.id == id);
            setting.is_some_and(|setting| match answer {
                "" => !setting.required,
                _ => setting.takes(answer),
            })
        };
        let mut known = origin.given.clone();
        known.retain(|id, answer| fits(id, answer));
        let with = |known: &Answers| {
            let mut answers = known.clone();
            answers.extend(wish.clone());
            answers
        };
        // A key was given to one server, and no other one gets it unasked.
        let shown = way.shown(&with(&known)).map_err(|wrong| told(&wrong))?;
        let (old, new) = (server_of(server.reach.place()), server_of(&shown.place));
        let elsewhere = match way.is_program() || old == new {
            true => None,
            false => Some(new.map_or_else(|| shown.place.clone(), |(name, _)| name)),
        };
        if elsewhere.is_some() {
            known.retain(|id, _| !id.starts_with("header."));
        } else {
            let secret = self.kept_secret(&server.id).await?;
            known.extend(way.recover(&kept_pairs(&server.reach, &secret, &origin.headers)));
        }
        let settings = way.settings().iter();
        let open = settings.filter(|setting| !known.contains_key(&setting.id));
        Ok(Merged {
            answers: with(&known),
            open: open.cloned().collect(),
            elsewhere,
        })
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
    Ok(
        match mcp_market::compare(&server.version, &origin.version) {
            Ordering::Greater => Some(News::Newer(server.version)),
            Ordering::Equal => None,
            // The latest one is older than ours, so ours is no longer there.
            Ordering::Less => Some(News::Withdrawn),
        },
    )
}
