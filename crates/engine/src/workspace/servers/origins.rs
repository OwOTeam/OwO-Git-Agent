//! Where a server came from. Version 1.0.0 reads `mcp.json` and refuses what it
//! does not know, so all of this is in a second file (ADR-0059). What the user
//! filled in is not: it is in the keyring, as for every other server.

use std::collections::{BTreeMap, HashMap};
use std::path::PathBuf;
use std::sync::Mutex;

use owo_git_domain::mcp_market::{Answers, Clear, Field, Place};
use serde::{Deserialize, Serialize};

use super::{FILE, Reach, ToolServer};
use crate::error::Result;
use crate::store::{Home, read_json, second, write_second};
use crate::workspace::{Workspace, lock};

/// The content of `mcp.more.json`.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub(super) struct MoreOfServers {
    /// The user has agreed that the directory is asked.
    pub market: bool,
    /// By the id of the server. The ones added by hand are not here.
    pub servers: BTreeMap<String, Origin>,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Origin {
    /// In the directory.
    pub name: String,
    pub version: String,
    /// The command or address that was made of the entry. Once `mcp.json` says
    /// something else, somebody changed it by hand, and this no longer counts.
    pub place: String,
    /// It has worked once, and the user has seen its tools.
    pub ran: bool,
    /// This very version has been here once. Until then it has to be downloaded.
    pub fetched: bool,
    /// Names of the headers in the keyring. Empty for a token alone.
    pub headers: Vec<String>,
    /// What can be filled in anew, without the values.
    pub fields: Vec<Field>,
    /// Variables or headers that may be shown, because the entry names them.
    pub clear: Clear,
    /// Answers that stand in the command or address, and what was left out on
    /// purpose, for the next version.
    pub given: Answers,
    /// Projects that do not allow cloud models, but this program.
    pub projects: Vec<String>,
}

/// What the directory said when it was last asked. Only in memory.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(tag = "kind", content = "version", rename_all = "snake_case")]
pub enum News {
    Newer(String),
    /// Taken back, for example because it does harm.
    Withdrawn,
    /// No longer there at all.
    Gone,
    /// The directory gave no answer that could be used.
    Unknown,
}

#[derive(Debug, Clone, Serialize)]
pub struct OriginView {
    pub name: String,
    pub version: String,
    pub ran: bool,
    /// The variables or headers that go with the command or address, with
    /// everything covered that was typed.
    pub with: Vec<String>,
    pub news: Option<News>,
    pub projects: Vec<String>,
    pub fields: Vec<FieldView>,
}

#[derive(Debug, Clone, Serialize)]
pub struct FieldView {
    pub name: String,
    /// There is a value. It is never shown.
    pub filled: bool,
}

impl Reach {
    pub(super) fn place(&self) -> &str {
        match self {
            Reach::Program { line } => line,
            Reach::Address { url } => url,
        }
    }

    pub(super) fn as_place(&self) -> Place {
        match self {
            Reach::Program { line } => Place::Line(line.clone()),
            Reach::Address { url } => Place::Url(url.clone()),
        }
    }
}

pub(super) struct Origins {
    file: PathBuf,
    more: Mutex<MoreOfServers>,
    pub news: Mutex<HashMap<String, News>>,
}

impl Origins {
    /// An older version may have removed servers in the meantime.
    pub fn open(home: &Home, servers: &[ToolServer]) -> Result<Self> {
        let file = second(&home.config.join(FILE));
        let mut more: MoreOfServers = read_json(&file)?.unwrap_or_default();
        let is_there = |id: &String| servers.iter().any(|server| server.id == *id);
        more.servers.retain(|id, _| is_there(id));
        Ok(Origins {
            file,
            more: Mutex::new(more),
            news: Mutex::default(),
        })
    }

    pub fn read<T>(&self, look: impl FnOnce(&MoreOfServers) -> T) -> T {
        look(&lock(&self.more))
    }

    pub fn change(&self, change: impl FnOnce(&mut MoreOfServers)) -> Result<()> {
        let mut more = lock(&self.more);
        let mut next = more.clone();
        change(&mut next);
        write_second(&self.file, &next)?;
        *more = next;
        Ok(())
    }

    pub fn hear(&self, id: &str, news: Option<News>) {
        let mut all = lock(&self.news);
        match news {
            // What was heard before still counts, above all a warning.
            Some(News::Unknown) if all.contains_key(id) => None,
            Some(news) => all.insert(id.to_owned(), news),
            None => all.remove(id),
        };
    }

    /// Forgets a server that is gone. One that was added by hand is not here,
    /// and then the file is not even opened.
    pub fn forget(&self, id: &str) -> Result<()> {
        lock(&self.news).remove(id);
        if !self.read(|more| more.servers.contains_key(id)) {
            return Ok(());
        }
        self.change(|more| {
            more.servers.remove(id);
        })
    }
}

impl Workspace {
    /// `None` for a server that was added, or later changed, by hand.
    pub(super) fn origin_of(&self, server: &ToolServer) -> Option<Origin> {
        let origin = self
            .servers
            .origins
            .read(|more| more.servers.get(&server.id).cloned());
        origin.filter(|origin| origin.place == server.reach.place())
    }
}
