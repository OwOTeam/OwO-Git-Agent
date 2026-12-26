//! The directory as the page sees it, and how a server gets from there into the
//! list. Nothing is started here (ADR-0066).

use std::path::Path;

use owo_git_domain::mcp_market::{
    self, Answers, Filled, MarketServer, Place, Runner, Shown, Way, in_english, plain,
};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};

use super::origins::Origin;
use super::{LONGEST_NAME, Reach, ServerView, ToolServer, told};
use crate::agents::{is_installed, locate_in};
use crate::error::{EngineError, Result};
use crate::mcp::market::{ADDRESS, Directory};
use crate::store::Home;
use crate::workspace::terminals::random_id;
use crate::workspace::{Workspace, lock};

/// Fewer letters would find almost everything.
const FEWEST_LETTERS: usize = 3;
const LONGEST_SEARCH: usize = 100;
/// Entries that are remembered while somebody fills in what they need.
const MOST_SEEN: usize = 20;

#[derive(Debug, Clone, Serialize)]
pub struct MarketPage {
    /// Who is asked. `None` if this version has no market.
    pub host: Option<String>,
    /// The user has agreed that it is asked.
    pub agreed: bool,
    /// The words that were really looked for. Empty if nobody was asked.
    pub asked: String,
    /// They are not the ones that were typed.
    pub translated: bool,
    pub servers: Vec<MarketServer>,
    /// Entries that could not be read.
    pub skipped: usize,
    /// Programs that are not on this computer.
    pub missing: Vec<Runner>,
}

/// One entry as it is right now.
#[derive(Debug, Clone, Serialize)]
pub struct MarketDetail {
    pub server: MarketServer,
    /// Of what the entry says. It comes back with every question about it.
    pub hash: String,
    pub missing: Vec<Runner>,
}

/// What adding it with these answers would put on the list.
#[derive(Debug, Clone, Serialize)]
pub struct MarketShown {
    #[serde(flatten)]
    pub shown: Shown,
    /// Comes back when the user agrees, so that nobody gets anything else than
    /// what was shown.
    pub seen: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum WayKind {
    Program,
    Address,
}

impl WayKind {
    pub(super) fn of(reach: &Reach) -> Self {
        match reach {
            Reach::Program { .. } => WayKind::Program,
            Reach::Address { .. } => WayKind::Address,
        }
    }

    pub(super) fn find(self, server: &MarketServer) -> Option<&Way> {
        let wanted = |way: &&Way| way.is_program() == (self == WayKind::Program);
        server.ways.iter().find(wanted)
    }
}

/// What the user agreed to, and filled in.
#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Addition {
    /// In the directory.
    pub name: String,
    pub hash: String,
    /// From `MarketShown`.
    pub seen: String,
    pub way: WayKind,
    /// What it is called in the list.
    pub title: String,
    /// By the ids of the settings. Without an answer the default counts, and an
    /// empty one leaves something out.
    pub answers: Answers,
}

/// Another place only for tests, which must not ask the real one.
pub(super) fn directory(home: &Home) -> Result<Option<Directory>> {
    let other = home
        .isolated
        .then(|| std::env::var("OWO_GIT_AGENT_MCP_MARKET").ok());
    match other.flatten().as_deref().or(ADDRESS) {
        Some(address) => Directory::new(address).map(Some),
        None => Ok(None),
    }
}

pub(super) fn hash_of(server: &MarketServer) -> String {
    // Everything that decides what would run or be contacted. Not the stars.
    digest(&(&server.name, &server.version, &server.ways))
}

pub(super) fn seen_of(hash: &str, shown: &Shown) -> String {
    digest(&(hash, shown))
}

fn digest(content: &impl std::fmt::Debug) -> String {
    let digest = Sha256::digest(format!("{content:?}"));
    digest.iter().map(|byte| format!("{byte:02x}")).collect()
}

impl Workspace {
    /// For tests: another directory, or none.
    pub fn with_mcp_market(mut self, address: Option<&str>) -> Result<Self> {
        self.servers.directory = address.map(Directory::new).transpose()?;
        Ok(self)
    }

    /// For tests: a folder with other programs in place of `npx`, `uvx` and
    /// `docker`. What is not in it is missing.
    pub fn with_runners(mut self, folder: &Path) -> Self {
        self.servers.runners = Some(folder.to_owned());
        self
    }

    /// How a program of the directory is called. `None` if it is not there.
    pub(super) fn runner(&self, name: &str) -> Option<String> {
        match &self.servers.runners {
            Some(folder) => {
                locate_in(folder, name).map(|program| program.to_string_lossy().into_owned())
            }
            None => is_installed(name).then(|| name.to_owned()),
        }
    }

    fn missing(&self) -> Vec<Runner> {
        let missing = |runner: &Runner| self.runner(runner.name()).is_none();
        Runner::ALL.into_iter().filter(missing).collect()
    }

    /// Without words, nobody is asked: the page first has to know whether there
    /// is a market, and whether the user has agreed.
    pub async fn mcp_market(&self, typed: Option<&str>) -> Result<MarketPage> {
        let mut page = MarketPage {
            host: self
                .servers
                .directory
                .as_ref()
                .map(|it| it.host().to_owned()),
            agreed: self.servers.origins.read(|more| more.market),
            asked: String::new(),
            translated: false,
            servers: Vec::new(),
            skipped: 0,
            missing: self.missing(),
        };
        let Some(typed) = typed else {
            return Ok(page);
        };
        let directory = self.agreed_directory()?;
        let (typed, _) = plain(typed, LONGEST_SEARCH);
        let english = in_english(&typed);
        let words = english.unwrap_or(&typed);
        if words.chars().count() < FEWEST_LETTERS {
            return Ok(page);
        }
        let found = directory.search(words).await?;
        page.servers = found.list.iter().filter_map(mcp_market::read).collect();
        page.skipped = found.skipped + found.list.len() - page.servers.len();
        page.asked = words.to_owned();
        page.translated = english.is_some();
        Ok(page)
    }

    /// The user agrees that the directory is asked, or takes it back.
    pub async fn agree_to_mcp_market(&self, agreed: bool) -> Result<MarketPage> {
        self.servers.origins.change(|more| more.market = agreed)?;
        if let Some(directory) = self.servers.directory.as_ref().filter(|_| !agreed) {
            directory.forget();
            lock(&self.servers.seen).clear();
            lock(&self.servers.origins.news).clear();
        }
        self.mcp_market(None).await
    }

    pub(super) fn agreed_directory(&self) -> Result<&Directory> {
        let agreed = self.servers.origins.read(|more| more.market);
        let directory = self.servers.directory.as_ref().filter(|_| agreed);
        directory.ok_or_else(|| EngineError::code("mcp_market_off"))
    }

    pub async fn mcp_market_detail(&self, name: &str) -> Result<MarketDetail> {
        let entry = self.agreed_directory()?.newest(name).await?;
        let server = mcp_market::read(&entry);
        let server = server.ok_or_else(|| EngineError::code("mcp_market_bad_answer"))?;
        let hash = hash_of(&server);
        let mut seen = lock(&self.servers.seen);
        seen.retain(|(known, _)| *known != hash);
        seen.truncate(MOST_SEEN - 1);
        seen.push_front((hash.clone(), server.clone()));
        drop(seen);
        Ok(MarketDetail {
            hash,
            server,
            missing: self.missing(),
        })
    }

    /// What the page has looked at before. The directory is not asked again for
    /// every letter that somebody types.
    pub(super) fn seen_server(&self, hash: &str) -> Result<MarketServer> {
        self.agreed_directory()?;
        let seen = lock(&self.servers.seen);
        let found = seen.iter().find(|(known, _)| known == hash);
        found
            .map(|(_, server)| server.clone())
            .ok_or_else(|| EngineError::code("mcp_market_changed"))
    }

    /// The command or address with these answers. It is made in the same way as
    /// what is kept, and nothing is kept here.
    pub fn show_from_mcp_market(
        &self,
        hash: &str,
        way: WayKind,
        answers: &Answers,
    ) -> Result<MarketShown> {
        let server = self.seen_server(hash)?;
        let way = way.find(&server);
        let way = way.ok_or_else(|| EngineError::new("mcp_not_addable", &server.name))?;
        let shown = way.shown(answers).map_err(|wrong| told(&wrong))?;
        let seen = seen_of(hash, &shown);
        Ok(MarketShown { shown, seen })
    }

    /// Puts a server on the list, switched off. It has not run yet.
    pub async fn add_from_mcp_market(&self, addition: Addition) -> Result<ServerView> {
        let detail = self.mcp_market_detail(&addition.name).await?;
        let agreement = (addition.hash.as_str(), addition.seen.as_str());
        let filled = agreed(&detail, agreement, addition.way, &addition.answers)?;
        let title = addition.title.trim();
        if title.is_empty() || title.chars().count() > LONGEST_NAME {
            return Err(EngineError::new("bad_request", "title"));
        }
        let server = ToolServer {
            id: random_id()?,
            name: title.to_owned(),
            reach: reach_of(&filled.place),
            on: false,
            allowed: Vec::new(),
        };
        let origin = origin(&detail.server, &filled);
        let _whole = self.servers.whole.lock().await;
        let push = || self.push_server(&server);
        self.store(&server.id, Some(&filled.secret), Some(origin), push)
            .await?;
        Ok(self.server_view(server).await)
    }
}

/// Fills in the answers if the entry, and what is made of it, are still what the
/// user has seen: the hash of `MarketDetail`, and `seen` of `MarketShown`.
pub(super) fn agreed(
    detail: &MarketDetail,
    (hash, seen): (&str, &str),
    way: WayKind,
    answers: &Answers,
) -> Result<Filled> {
    let changed = || EngineError::code("mcp_market_changed");
    if detail.hash != hash {
        return Err(changed());
    }
    let way = way.find(&detail.server);
    let way = way.ok_or_else(|| EngineError::new("mcp_not_addable", &detail.server.name))?;
    let filled = way.fill(answers).map_err(|wrong| told(&wrong))?;
    match seen_of(hash, &filled.shown) == seen {
        true => Ok(filled),
        false => Err(changed()),
    }
}

pub(super) fn reach_of(place: &Place) -> Reach {
    match place {
        Place::Line(line) => Reach::Program { line: line.clone() },
        Place::Url(url) => Reach::Address { url: url.clone() },
    }
}

pub(super) fn origin(server: &MarketServer, filled: &Filled) -> Origin {
    let mut given = filled.answers.clone();
    // Variables and headers are found again in the keyring, and only there.
    let is_open = |id: &str| id.starts_with("argument.") || id.starts_with("address.");
    given.retain(|id, answer| answer.is_empty() || is_open(id));
    Origin {
        name: server.name.clone(),
        version: server.version.clone(),
        place: filled.place.text().to_owned(),
        ran: false,
        fetched: false,
        headers: filled.headers.clone(),
        fields: filled.fields.clone(),
        clear: filled.clear.clone(),
        given,
        projects: Vec::new(),
    }
}
