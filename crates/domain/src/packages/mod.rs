//! Which packages of other people a project uses, as its own files say it.
//!
//! Every kind of package manager is one module here, which knows its rules, and
//! one in the engine, which reads its files. All of them give the same list.

pub mod budget;
pub mod cargo;
pub mod dart;
pub mod files;
pub mod go;
mod graph;
pub mod npm;
pub mod package_json;
pub mod pnpm;
pub mod systems;
mod text;
pub mod version;
pub mod yarn;

use std::collections::HashMap;
use std::sync::Arc;

use serde::{Serialize, Serializer};

pub use budget::Budget;
pub use systems::Systems;
pub use text::Text;
use version::Version;

/// Parts of one project that ask for a package in different ways.
const MOST_ASKED: usize = 10;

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
    pub name: Text,
    /// The one in use.
    pub version: Option<Text>,
    pub licence: Option<Text>,
    /// The project asks for it itself. The others came along with one of these.
    pub direct: bool,
    /// The lock file does not have what the project asks for, so this is only
    /// the most likely entry.
    pub probable: bool,
    /// The project says which version is taken, whoever needs the package.
    pub pinned: bool,
    /// Needed to work on the project, but no part of what comes out.
    pub only_dev: Option<bool>,
    /// Runs a program of its own while it is installed.
    pub script: Option<bool>,
    /// What the project asks for, such as `^1.2`.
    pub asked: Vec<Text>,
    /// What the project calls it, if that is another name.
    pub aliases: Vec<Text>,
    pub origin: Option<Origin>,
    #[serde(serialize_with = "plainly")]
    pub systems: Arc<Systems>,
}

/// Shared or not makes no difference for whoever reads it.
fn plainly<S: Serializer>(systems: &Arc<Systems>, to: S) -> Result<S::Ok, S::Error> {
    Systems::serialize(systems, to)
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
    /// npm: `overrides` sets another version for all packages.
    pub replaced: bool,
    /// Dart: a part of Flutter or of Dart itself.
    pub sdk: bool,
    /// pnpm and Yarn: the version is in a list for the whole project. This is
    /// the name of the list.
    pub catalog: Option<Text>,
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
    /// There are more manifests than are read, or finding them took too long.
    pub cut: bool,
    /// Groups that are not in here because there are too many.
    pub left_out: usize,
}

impl Overview {
    /// Keeps the first `most` groups, the ones in the outer folders first.
    pub fn keep_groups(&mut self, most: usize) {
        if self.groups.len() <= most {
            return;
        }
        let depth = |group: &Group| match group.folder.as_str() {
            "" => 0,
            folder => folder.matches('/').count() + 1,
        };
        self.left_out = self.groups.len() - most;
        self.groups.sort_by_cached_key(depth);
        self.groups.truncate(most);
        self.groups.sort_by(|a, b| a.folder.cmp(&b.folder));
    }

    /// Keeps the first `most` packages of the whole project, as long as all of
    /// their texts together are not longer than `letters`. Here a text counts
    /// for every package that has it, because the answer repeats it. The counts
    /// of the groups stay.
    pub fn shorten(&mut self, most: usize, letters: usize) {
        let (mut room, mut letters) = (most, letters);
        for group in &mut self.groups {
            let first = group.packages.iter().take(room);
            let first = first.take_while(|one| {
                let rest = letters.checked_sub(one.letters());
                letters = rest.unwrap_or(0);
                rest.is_some()
            });
            let fitting = first.count();
            group.left_out = group.packages.len() - fitting;
            group.packages.truncate(fitting);
            room -= fitting;
        }
    }
}

/// The packages of one group. The same version in several places is one entry.
#[derive(Debug, Default)]
pub struct List {
    packages: Vec<Package>,
    places: HashMap<(Text, Option<Text>, Option<Origin>), usize>,
    pub own: usize,
}

impl List {
    pub fn add(&mut self, package: Package) {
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
        let mut package = Package::named(ask.package.as_ref().unwrap_or(&ask.key), None);
        package.origin = ask.sdk.then_some(Origin::Sdk);
        package.asked_by([ask]);
        package.only_dev = (!ask.peer).then_some(ask.dev);
        self.add(package);
    }

    pub fn is_empty(&self) -> bool {
        self.packages.is_empty()
    }

    /// The ones the project asks for first, then by name and version. As they
    /// came if there are no steps left for it.
    pub fn sorted(self, budget: &Budget) -> Vec<Package> {
        let mut packages = self.packages;
        // Every one is compared with about twenty others.
        if budget.spend(packages.len() * 20) {
            packages.sort_by_cached_key(|package| {
                let version = package.version.clone();
                let known = version.as_deref().and_then(Version::parse);
                let name = package.name.to_lowercase();
                (!package.direct, name, known, version)
            });
        }
        packages
    }
}

impl Package {
    /// One of which nothing else is known.
    fn named(name: &Text, version: Option<&Text>) -> Package {
        Package {
            name: name.clone(),
            version: version.cloned(),
            licence: None,
            direct: false,
            probable: false,
            pinned: false,
            only_dev: None,
            script: None,
            asked: Vec::new(),
            aliases: Vec::new(),
            origin: None,
            systems: Systems::default().shared(),
        }
    }

    fn letters(&self) -> usize {
        let named = [
            Some(&self.name),
            self.version.as_ref(),
            self.licence.as_ref(),
        ];
        let systems = self.systems.only.iter().chain(&self.systems.except);
        let lists = self.asked.iter().chain(&self.aliases).chain(systems);
        let texts = named.into_iter().flatten().chain(lists);
        texts.map(|text| text.len()).sum()
    }

    /// Notes who asks for it. Without anybody, it only came along.
    fn asked_by<'a>(&mut self, asks: impl IntoIterator<Item = &'a Ask>) {
        let mut asks_for: Option<Arc<Systems>> = None;
        for ask in asks {
            self.direct = true;
            if let Some(wanted) = &ask.wanted {
                put(&mut self.asked, wanted);
            }
            if ask.key != self.name {
                put(&mut self.aliases, &ask.key);
            }
            asks_for = Some(match asks_for {
                Some(systems) => Systems::either(&systems, &ask.systems),
                None => Arc::clone(&ask.systems),
            });
        }
        if let Some(systems) = asks_for {
            self.systems = Systems::both(&self.systems, &systems);
        }
    }
}

/// The same package in another place.
fn join(package: &mut Package, other: Package) {
    // Whoever is certain of it decides.
    package.probable = match (package.direct, other.direct) {
        (true, true) => package.probable && other.probable,
        _ => package.probable || other.probable,
    };
    package.direct |= other.direct;
    package.pinned |= other.pinned;
    package.only_dev = both(package.only_dev, other.only_dev);
    package.script = either(package.script, other.script);
    package.licence = package.licence.take().or(other.licence);
    package.systems = Systems::either(&package.systems, &other.systems);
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

fn put(list: &mut Vec<Text>, text: &Text) {
    if !text.is_empty() && list.len() < MOST_ASKED && !list.contains(text) {
        list.push(text.clone());
    }
}

#[cfg(test)]
mod tests;
