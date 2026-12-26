//! Which packages of other people a project uses, as its own files say it.
//!
//! Every kind of package manager is one module here, which knows its rules, and
//! one in the engine, which reads its files. All of them give the same list.

pub mod cargo;
pub mod dart;
pub mod files;
pub mod go;
mod graph;
pub mod npm;
pub mod package_json;
pub mod pnpm;
pub mod systems;
pub mod version;
pub mod yarn;

use std::collections::HashMap;
use std::sync::Arc;

use serde::Serialize;

pub use systems::Systems;
use version::Version;

/// Longer names, versions and licences are cut. No real one is that long.
const LONGEST: usize = 300;
/// Parts of one project that ask for a package in different ways.
const MOST_ASKED: usize = 10;

/// Text from a file that many entries can share. A copy is only a pointer to
/// it, as with a string in Go. Every copy of a `String` takes memory of its own.
pub type Text = Arc<str>;

/// As much of a text as can matter. Whatever is read goes through here before
/// it is kept, as one long text can belong to thousands of entries. It has one
/// letter more than is shown, so that `List` still sees that something is gone.
pub fn cut(text: &str) -> &str {
    let end = text.char_indices().nth(LONGEST + 1);
    end.map_or(text, |(end, _)| &text[..end])
}

pub fn text(from: &str) -> Text {
    cut(from).into()
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Kind {
    Npm,
    Pnpm,
    Yarn,
    Cargo,
    Go,
    Dart,
}

/// Where the code of a package comes from.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Origin {
    /// The place where the package manager looks for all packages.
    Registry,
    /// Straight from a Git repository.
    Git,
    /// A file on this computer.
    File,
    /// Comes with Dart or Flutter itself, and has no version of its own.
    Sdk,
}

/// `None` always means that the files do not say it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Package {
    pub name: String,
    /// The one in use.
    pub version: Option<String>,
    pub licence: Option<String>,
    /// The project asks for it itself. The others came along with one of these.
    pub direct: bool,
    /// The project says which version is taken, whoever needs the package.
    pub pinned: bool,
    /// Needed to work on the project, but no part of what comes out.
    pub only_dev: Option<bool>,
    /// Runs a program of its own while it is installed.
    pub script: Option<bool>,
    /// What the project asks for, such as `^1.2`.
    pub asked: Vec<String>,
    /// What the project calls it, if that is another name.
    pub aliases: Vec<String>,
    pub origin: Option<Origin>,
    pub systems: Systems,
}

/// One line of a manifest: the project wants a package.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Ask {
    /// The name in the manifest.
    pub key: Text,
    /// The name of the package, if the manifest calls it something else.
    pub package: Option<Text>,
    /// `None` for what is not a version. An address could hold a password, so
    /// it is not kept.
    pub wanted: Option<Text>,
    pub dev: bool,
    /// Whoever uses this part of the project has to bring it along.
    pub peer: bool,
    /// Code of the project itself, or of another folder on this computer.
    pub own: bool,
    /// Cargo: the rest is in the manifest of the workspace.
    pub inherits: bool,
    /// Dart: a part of Flutter or of Dart itself.
    pub sdk: bool,
    /// Made of the exact words, to find them again in a `yarn.lock`. The words
    /// themselves could hold a password, so they are not kept.
    pub sign: u64,
    pub systems: Arc<Systems>,
}

impl Ask {
    pub fn name(&self) -> &str {
        self.package.as_deref().unwrap_or(&self.key)
    }
}

/// Something in the files that could not be used, and what is missing now.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Trouble {
    pub path: String,
    /// The name of a code in `codes`.
    pub code: &'static str,
    /// For `packages_unreadable` the line, for `packages_unsupported` what
    /// wrote the file.
    pub detail: String,
}

/// One lock file with all manifests that belong to it, or a manifest alone.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Group {
    pub kind: Kind,
    /// Relative to the project, and empty for the project itself.
    pub folder: String,
    /// What was read, the manifest of the folder first.
    pub files: Vec<String>,
    /// How many the project asks for, and how many these brought along.
    pub direct: usize,
    pub brought: usize,
    /// Parts of the project itself. They are not in the list.
    pub own: usize,
    /// The ones the project asks for come first.
    pub packages: Vec<Package>,
    /// Counted above, but too many for the list.
    pub left_out: usize,
    pub troubles: Vec<Trouble>,
}

/// Files of a package manager that the program cannot read yet.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Other {
    pub name: &'static str,
    /// Only the first ones, if there are many.
    pub files: Vec<String>,
    pub count: usize,
}

/// Everything about one project.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize)]
pub struct Overview {
    pub groups: Vec<Group>,
    pub others: Vec<Other>,
    /// Manifests that ask for nothing.
    pub bare: usize,
    /// There are more manifests than are read.
    pub cut: bool,
}

impl Overview {
    /// Keeps the first `most` packages of the whole project. The counts stay.
    pub fn shorten(&mut self, most: usize) {
        let mut room = most;
        for group in &mut self.groups {
            let all = group.packages.len();
            group.packages.truncate(room);
            group.left_out = all - group.packages.len();
            room -= group.packages.len();
        }
    }
}

/// The packages of one group. The same version in several places is one entry.
#[derive(Debug, Default)]
pub struct List {
    packages: Vec<Package>,
    places: HashMap<(String, Option<String>, Option<Origin>), usize>,
    pub own: usize,
}

impl List {
    pub fn add(&mut self, mut package: Package) {
        shorten(&mut package.name);
        package.version.iter_mut().for_each(shorten);
        package.licence.iter_mut().for_each(shorten);
        package.asked.iter_mut().for_each(shorten);
        package.aliases.iter_mut().for_each(shorten);
        let key = (
            package.name.clone(),
            package.version.clone(),
            package.origin,
        );
        match self.places.get(&key) {
            Some(at) => join(&mut self.packages[*at], package),
            None => {
                self.places.insert(key, self.packages.len());
                self.packages.push(package);
            }
        }
    }

    /// Something the project asks for, but no lock file has.
    pub fn add_unlocked(&mut self, ask: &Ask) {
        if ask.own {
            return;
        }
        let mut package = Package::named(ask.name(), None);
        package.origin = ask.sdk.then_some(Origin::Sdk);
        package.asked_by(&[ask]);
        package.only_dev = (!ask.peer).then_some(ask.dev);
        self.add(package);
    }

    pub fn is_empty(&self) -> bool {
        self.packages.is_empty()
    }

    /// The ones the project asks for first, then by name and version.
    pub fn sorted(self) -> Vec<Package> {
        let mut packages = self.packages;
        packages.sort_by_cached_key(|package| {
            let version = package.version.clone();
            let known = version.as_deref().and_then(Version::parse);
            let name = package.name.to_lowercase();
            (!package.direct, name, known, version)
        });
        packages
    }
}

impl Package {
    /// One of which nothing else is known.
    fn named(name: &str, version: Option<&str>) -> Package {
        Package {
            name: name.to_owned(),
            version: version.map(str::to_owned),
            licence: None,
            direct: false,
            pinned: false,
            only_dev: None,
            script: None,
            asked: Vec::new(),
            aliases: Vec::new(),
            origin: None,
            systems: Systems::default(),
        }
    }

    /// Notes who asks for it. Without anybody, it only came along.
    fn asked_by(&mut self, asks: &[&Ask]) {
        self.direct = !asks.is_empty();
        let mut asks_for: Option<Systems> = None;
        for ask in asks {
            if let Some(wanted) = &ask.wanted {
                put(&mut self.asked, wanted);
            }
            if *ask.key != *self.name {
                put(&mut self.aliases, &ask.key);
            }
            asks_for = Some(match asks_for {
                Some(systems) => systems.or(&ask.systems),
                None => Systems::clone(&ask.systems),
            });
        }
        if let Some(systems) = asks_for {
            self.systems = self.systems.and(&systems);
        }
    }
}

/// The same package in another place.
fn join(package: &mut Package, other: Package) {
    package.direct |= other.direct;
    package.pinned |= other.pinned;
    package.only_dev = both(package.only_dev, other.only_dev);
    package.script = either(package.script, other.script);
    package.licence = package.licence.take().or(other.licence);
    package.systems = package.systems.or(&other.systems);
    for wanted in &other.asked {
        put(&mut package.asked, wanted);
    }
    for alias in &other.aliases {
        put(&mut package.aliases, alias);
    }
}

/// One place that is not only for development is enough for "no".
fn both(a: Option<bool>, b: Option<bool>) -> Option<bool> {
    match (a, b) {
        (Some(false), _) | (_, Some(false)) => Some(false),
        (Some(true), Some(true)) => Some(true),
        _ => None,
    }
}

fn either(a: Option<bool>, b: Option<bool>) -> Option<bool> {
    both(a.map(|yes| !yes), b.map(|yes| !yes)).map(|no| !no)
}

fn put(list: &mut Vec<String>, text: &str) {
    if !text.is_empty() && list.len() < MOST_ASKED && !list.iter().any(|known| known == text) {
        list.push(text.to_owned());
    }
}

fn shorten(text: &mut String) {
    if let Some((end, _)) = text.char_indices().nth(LONGEST) {
        text.truncate(end);
        text.push('…');
    }
}

#[cfg(test)]
mod tests;
