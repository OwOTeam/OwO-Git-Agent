//! Servers of other people that a directory lists, and what this program makes
//! of an entry (ADR-0066). Nothing an entry says is trusted: it names a
//! package, and the command around it is always built here.

mod address;
mod english;
mod filling;
mod form;
mod names;
mod packed;
mod program;
mod text;

use std::cmp::Ordering;

use serde::Serialize;

use crate::packages::version::Version;

pub use address::server_of;
pub use english::in_english;
pub use filling::{Answers, Clear, Filled, Place, Shown, Wrong};
pub use form::{Part, Piece, Setting, Text};
pub use packed::{Field, change_headers, change_variables, pack, unpack};
pub use text::plain;

/// More is not shown, and cannot be filled in either.
const MOST_SETTINGS: usize = 60;
const LONGEST_TITLE: usize = 80;
const LONGEST_ABOUT: usize = 300;
const LONGEST_FACT: usize = 60;

/// An entry as the directory gives it. Every field may be missing or wrong.
#[derive(Debug, Clone, Default)]
pub struct Entry {
    /// Such as `io.github.ann/demo`. The directory finds it under this name.
    pub name: String,
    pub title: String,
    pub about: String,
    pub version: String,
    /// `active`, or why nobody should add it any more.
    pub status: String,
    /// RFC 3339.
    pub published: String,
    pub updated: String,
    /// Addresses.
    pub source: String,
    pub website: String,
    pub licence: String,
    pub stars: Option<u64>,
    pub packages: Vec<Package>,
    pub remotes: Vec<Remote>,
}

/// Something to run on this computer.
#[derive(Debug, Clone, Default)]
pub struct Package {
    /// `npm`, `pypi`, `oci` and others.
    pub kind: String,
    /// The address of the registry, if it is said.
    pub registry: String,
    pub name: String,
    pub version: String,
    /// How it talks: `stdio`, or as a server of its own.
    pub transport: String,
    /// For the program that runs the package, and for the package itself.
    pub before: Vec<Argument>,
    pub after: Vec<Argument>,
    pub variables: Vec<Input>,
}

/// A service on the internet.
#[derive(Debug, Clone, Default)]
pub struct Remote {
    pub transport: String,
    pub url: String,
    pub headers: Vec<Input>,
    /// For names such as `{region}` in the address.
    pub variables: Vec<Input>,
}

#[derive(Debug, Clone, Default)]
pub struct Argument {
    /// `--name value` instead of only the value.
    pub named: bool,
    /// What the value is called, where the argument has no name.
    pub hint: String,
    pub input: Input,
}

#[derive(Debug, Clone, Default)]
pub struct Input {
    pub name: String,
    pub about: String,
    pub required: bool,
    pub secret: bool,
    /// Yes or no.
    pub switch: bool,
    /// Fixed by the entry. It may contain names such as `{token}`.
    pub value: Option<String>,
    pub default: String,
    pub choices: Vec<String>,
    /// What the names in the value mean.
    pub variables: Vec<Input>,
}

/// Who published it, as far as the name of the entry proves it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(tag = "kind", content = "name", rename_all = "snake_case")]
pub enum Publisher {
    /// An account of GitHub.
    Github(String),
    /// The owner of a domain.
    Site(String),
    /// The older kind of name, which proves nothing.
    Unverified(String),
}

/// What runs the package. Nothing else is ever started.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Runner {
    Npx,
    Uvx,
    Docker,
}

impl Runner {
    pub const ALL: [Runner; 3] = [Runner::Npx, Runner::Uvx, Runner::Docker];

    pub fn name(self) -> &'static str {
        match self {
            Runner::Npx => "npx",
            Runner::Uvx => "uvx",
            Runner::Docker => "docker",
        }
    }
}

/// Why an entry cannot be added here.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Refusal {
    /// The directory has taken it back.
    Withdrawn,
    /// It names no exact version.
    NoVersion,
    /// It does not come from a public registry.
    ElsewhereFrom,
    /// It wants to change how it is started, such as more rights.
    Arguments,
    /// A password would stand in the command line or in the address.
    SecretInSight,
    /// The name of the package is not one.
    BadName,
    /// Not `https`, or a place in the network of the user.
    BadAddress,
    /// Only the older way to connect.
    OldWay,
    /// A kind of package this program does not know.
    OtherKind,
    /// Neither a package nor an address.
    Nothing,
}

/// One way to use an entry. What it would run or contact depends on the
/// answers, so it is asked for with them: see `Way::shown`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum Way {
    Program {
        runner: Runner,
        /// Where the package is downloaded from.
        host: String,
        /// The name stays, but the publisher can change what is behind it.
        moving: bool,
        settings: Vec<Setting>,
        #[serde(skip)]
        parts: Vec<Part>,
        #[serde(skip)]
        variables: Vec<(String, Text)>,
    },
    Address {
        settings: Vec<Setting>,
        #[serde(skip)]
        address: Text,
        #[serde(skip)]
        headers: Vec<(String, Text)>,
    },
}

impl Way {
    pub fn settings(&self) -> &[Setting] {
        match self {
            Way::Program { settings, .. } | Way::Address { settings, .. } => settings,
        }
    }

    pub fn is_program(&self) -> bool {
        matches!(self, Way::Program { .. })
    }
}

/// An entry in the form in which it is shown and added.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct MarketServer {
    pub name: String,
    pub title: String,
    pub about: String,
    /// The text goes on in the directory.
    pub cut: bool,
    pub publisher: Publisher,
    pub version: String,
    pub published: Option<String>,
    pub updated: Option<String>,
    /// Addresses that can be opened.
    pub source: Option<String>,
    pub website: Option<String>,
    pub licence: Option<String>,
    pub stars: Option<u64>,
    /// At most one on this computer and one online.
    pub ways: Vec<Way>,
    /// Only if there is no way.
    pub refusal: Option<Refusal>,
}

/// `None` for an entry without a proper name: nobody could ask for it again.
pub fn read(entry: &Entry) -> Option<MarketServer> {
    let (owner, own) = names::entry_name(&entry.name)?;
    let (title, _) = plain(&entry.title, LONGEST_TITLE);
    let (about, cut) = plain(&entry.about, LONGEST_ABOUT);
    let fact = |text: &str| Some(plain(text, LONGEST_FACT).0).filter(|text| !text.is_empty());
    let time = |text: &str| crate::time::seconds(text).map(crate::time::rfc3339);
    let link = |url: &str| address::is_page(url).then(|| url.to_owned());
    let (ways, refusal) = ways(entry);
    Some(MarketServer {
        name: entry.name.clone(),
        title: if title.is_empty() {
            own.to_owned()
        } else {
            title
        },
        about,
        cut,
        publisher: publisher(owner),
        version: plain(&entry.version, LONGEST_FACT).0,
        published: time(&entry.published),
        updated: time(&entry.updated),
        source: link(&entry.source),
        website: link(&entry.website),
        licence: fact(&entry.licence),
        stars: entry.stars,
        ways,
        refusal,
    })
}

/// Whether the version of the directory is later than `own`, or earlier: then it
/// has taken `own` back. Versions that nobody can compare are later as soon as
/// they are different.
pub fn compare(found: &str, own: &str) -> Ordering {
    if let (Some(found), Some(own)) = (Version::parse(found), Version::parse(own)) {
        return found.cmp(&own);
    }
    // Such as `2025.10`, or a date. `1.2.0` is the same as `1.2`.
    let numbers = |version: &str| -> Option<Vec<u64>> {
        let between = if version.contains('.') { '.' } else { '-' };
        let parts = version.split(between).map(|part| part.parse().ok());
        let mut parts: Vec<u64> = parts.collect::<Option<_>>()?;
        while parts.last() == Some(&0) {
            parts.pop();
        }
        Some(parts)
    };
    match (numbers(found), numbers(own)) {
        (Some(found), Some(own)) => found.cmp(&own),
        _ if found == own => Ordering::Equal,
        _ => Ordering::Greater,
    }
}

fn publisher(owner: &str) -> Publisher {
    if let Some(account) = owner.strip_prefix("io.github.") {
        return Publisher::Github(account.to_owned());
    }
    if !owner.contains('.') {
        return Publisher::Unverified(owner.to_owned());
    }
    // `com.example.shop` stands for `shop.example.com`.
    let parts: Vec<&str> = owner.rsplit('.').collect();
    Publisher::Site(parts.join("."))
}

/// The first package and the first address that can be used, or else the reason
/// against the first one.
fn ways(entry: &Entry) -> (Vec<Way>, Option<Refusal>) {
    if !matches!(entry.status.as_str(), "" | "active") {
        return (Vec::new(), Some(Refusal::Withdrawn));
    }
    let (program, against_program) = first(entry.packages.iter().map(program::way));
    let (address, against_address) = first(entry.remotes.iter().map(address::way));
    let ways: Vec<Way> = program.into_iter().chain(address).collect();
    let reason = against_program.or(against_address);
    let refusal = ways
        .is_empty()
        .then_some(reason.unwrap_or(Refusal::Nothing));
    (ways, refusal)
}

fn first(ways: impl Iterator<Item = Result<Way, Refusal>>) -> (Option<Way>, Option<Refusal>) {
    let mut against = None;
    for way in ways {
        match way {
            Ok(way) => return (Some(way), against),
            Err(reason) => {
                against.get_or_insert(reason);
            }
        }
    }
    (None, against)
}

#[cfg(test)]
mod tests;
