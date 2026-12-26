//! The directory as the page sees it, and how a server gets from there into the
//! list. Nothing is started here (ADR-0066).

use std::path::Path;

use owo_git_domain::mcp_market::{
    self, Answers, Filled, MarketServer, Place, Runner, Way, in_english, plain,
};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};

use super::origins::Origin;
use super::{LONGEST_NAME, Reach, ServerView, ToolServer, told};
use crate::agents::is_installed;
use crate::error::{EngineError, Result};
use crate::mcp::market::{ADDRESS, Directory};
use crate::store::Home;
use crate::workspace::terminals::random_id;
use crate::workspace::{Workspace, lock};

/// Fewer letters would find almost everything.
const FEWEST_LETTERS: usize = 3;
const LONGEST_SEARCH: usize = 100;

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
    /// Comes back when the user agrees, so that nobody gets anything else than
    /// what was shown.
    pub hash: String,
    pub missing: Vec<Runner>,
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
    pub way: WayKind,
    /// What it is called in the list.
    pub title: String,
    /// By the ids of the settings.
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
    let seen = format!("{}\n{}\n{:?}", server.name, server.version, server.ways);
    let digest = Sha256::digest(seen);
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
            Some(folder) => Some(folder.join(name))
                .filter(|program| program.is_file())
                .map(|program| program.to_string_lossy().into_owned()),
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
        Ok(MarketDetail {
            hash: hash_of(&server),
            server,
            missing: self.missing(),
        })
    }

    /// Puts a server on the list, switched off. It has not run yet.
    pub async fn add_from_mcp_market(&self, addition: Addition) -> Result<ServerView> {
        let detail = self.mcp_market_detail(&addition.name).await?;
        let (filled, given) = agreed(&detail, &addition.hash, addition.way, &addition.answers)?;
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
        let origin = origin(&detail.server, &server.reach, &filled, given);
        let kept = self
            .keep_from_market(&server, origin, &filled.secret, true)
            .await;
        if let Err(error) = kept {
            // Nothing is left behind of what could not be finished.
            let _ = self.servers.origins.forget(&server.id);
            let _ = self.keep_secret(&server.id, "").await;
            return Err(error);
        }
        Ok(self.server_view(server).await)
    }

    /// The list comes last: what it names has to be complete.
    pub(super) async fn keep_from_market(
        &self,
        server: &ToolServer,
        origin: Origin,
        secret: &str,
        new: bool,
    ) -> Result<()> {
        self.keep_secret(&server.id, secret).await?;
        self.servers.origins.change(|more| {
            more.servers.insert(server.id.clone(), origin);
        })?;
        self.keep_server(server, new)
    }
}

/// Fills in the answers if the entry is still what the user has seen. The
/// second part are the answers that are no secret.
pub(super) fn agreed(
    detail: &MarketDetail,
    hash: &str,
    way: WayKind,
    answers: &Answers,
) -> Result<(Filled, Answers)> {
    if detail.hash != hash {
        return Err(EngineError::code("mcp_market_changed"));
    }
    let way = way.find(&detail.server);
    let way = way.ok_or_else(|| EngineError::new("mcp_not_addable", &detail.server.name))?;
    let filled = way.fill(answers).map_err(|wrong| told(&wrong))?;
    let mut given = answers.clone();
    // Variables and headers are found again in the keyring, and only there.
    given.retain(|id, _| id.starts_with("argument.") || id.starts_with("address."));
    Ok((filled, given))
}

pub(super) fn reach_of(place: &Place) -> Reach {
    match place {
        Place::Line(line) => Reach::Program { line: line.clone() },
        Place::Url(url) => Reach::Address { url: url.clone() },
    }
}

pub(super) fn origin(
    server: &MarketServer,
    reach: &Reach,
    filled: &Filled,
    given: Answers,
) -> Origin {
    Origin {
        name: server.name.clone(),
        version: server.version.clone(),
        place: reach.place().to_owned(),
        ran: false,
        headers: filled.headers.clone(),
        fields: filled.fields.clone(),
        given,
        projects: Vec::new(),
    }
}
