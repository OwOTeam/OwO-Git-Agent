//! What belongs to what in a `Cargo.lock`. It names the packages and what each
//! of them needs, but not what is only for development. That follows from the
//! manifests of the project, one step after the other.

use std::collections::{HashMap, HashSet};

use super::version::fits;
use super::{Ask, List, Origin, Package, Text, cut};

/// Versions of one package that are looked at. Real projects have a few.
const MOST_VERSIONS: usize = 20;

/// One entry of the lock file.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Locked {
    pub name: String,
    /// Not longer than `cut` makes it, as it is compared with many wishes.
    pub version: String,
    /// Missing for the parts of the project itself.
    pub source: Option<String>,
    pub needs: Vec<Need>,
}

/// What an entry needs: `syn`, `syn 2.0.1` or `syn 2.0.1 (registry+https://…)`,
/// only as much as is necessary to find it.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Need {
    pub name: String,
    pub version: Option<String>,
    pub source: Option<String>,
}

impl Need {
    pub fn parse(text: &str) -> Self {
        let mut words = text.splitn(3, ' ').map(str::to_owned);
        Need {
            name: words.next().unwrap_or_default(),
            version: words.next().map(|version| cut(&version).to_owned()),
            source: words
                .next()
                .map(|source| source.trim_matches(['(', ')']).to_owned()),
        }
    }
}

/// What one part of the project asks for.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Manifest {
    /// The name of the part. A manifest can also be there only for the others.
    pub package: Option<Text>,
    pub asks: Vec<Ask>,
}

/// What the parts of a workspace share, by its name there. It is made once for
/// all of them.
pub fn by_key(shared: &[Ask]) -> HashMap<&str, &Ask> {
    shared.iter().map(|ask| (&*ask.key, ask)).collect()
}

/// `serde = { workspace = true }` gets the rest from the workspace.
pub fn inherit(asks: &mut [Ask], shared: &HashMap<&str, &Ask>) {
    for ask in asks.iter_mut().filter(|ask| ask.inherits) {
        if let Some(shared) = shared.get(&*ask.key) {
            ask.package.clone_from(&shared.package);
            ask.wanted.clone_from(&shared.wanted);
            ask.own = shared.own;
        }
    }
}

/// Everything that is locked, and what only a manifest names. `complete` says
/// that all manifests that were found could also be read.
pub fn list(locked: &[Locked], manifests: &[Manifest], complete: bool) -> List {
    let graph = Graph::new(locked);
    let mut list = List::default();
    let mut asked: HashMap<usize, Vec<&Ask>> = HashMap::new();
    let mut parts = HashSet::new();
    // Several manifests can have the same name.
    let mut needs_of: HashMap<usize, HashMap<&str, Vec<usize>>> = HashMap::new();
    // Where the ways into the packages of others begin.
    let (mut for_use, mut for_dev) = (Vec::new(), Vec::new());
    for manifest in manifests {
        let part = manifest
            .package
            .as_deref()
            .and_then(|name| graph.part(name));
        parts.extend(part);
        if let Some(at) = part {
            needs_of
                .entry(at)
                .or_insert_with(|| graph.needs_by_name(at));
        }
        let needs = part.and_then(|at| needs_of.get(&at));
        for ask in &manifest.asks {
            let known = needs.and_then(|needs| needs.get(ask.name()));
            let known = known.map_or(&[][..], Vec::as_slice);
            let found = graph.chosen(known, ask);
            if found.is_empty() {
                list.add_unlocked(ask);
            }
            for at in found {
                let start = if ask.dev { &mut for_dev } else { &mut for_use };
                start.push(at);
                asked.entry(at).or_default().push(ask);
            }
        }
    }
    let for_use = graph.reach(for_use, &parts);
    let for_dev = graph.reach(for_dev, &parts);
    // A part that nobody needs must have a manifest somewhere, for example in a
    // submodule. Without it, nobody knows what it needs only for development.
    let is_lost = |at: &usize| {
        let needed = for_use.contains(at) || for_dev.contains(at) || parts.contains(at);
        locked[*at].source.is_none() && !needed
    };
    let complete = complete && !(0..locked.len()).any(|at| is_lost(&at));
    for (at, one) in locked.iter().enumerate() {
        let Some(source) = &one.source else {
            list.own += 1;
            continue;
        };
        let only_dev = if for_use.contains(&at) {
            Some(false)
        } else if for_dev.contains(&at) && complete {
            Some(true)
        } else {
            None
        };
        let mut package = Package::named(&one.name, Some(&one.version));
        package.only_dev = only_dev;
        package.origin = origin(source);
        package.asked_by(asked.get(&at).map_or(&[], Vec::as_slice));
        list.add(package);
    }
    list
}

/// Of the address itself nothing is kept, as it could hold a password.
fn origin(source: &str) -> Option<Origin> {
    match source.split_once('+')?.0 {
        "registry" | "sparse" => Some(Origin::Registry),
        "git" => Some(Origin::Git),
        _ => None,
    }
}

/// The entries with quick ways to find one.
struct Graph<'a> {
    locked: &'a [Locked],
    by_name: HashMap<&'a str, Vec<usize>>,
}

impl<'a> Graph<'a> {
    fn new(locked: &'a [Locked]) -> Self {
        let mut by_name: HashMap<&str, Vec<usize>> = HashMap::new();
        for (at, one) in locked.iter().enumerate() {
            let known = by_name.entry(&one.name).or_default();
            if known.len() < MOST_VERSIONS {
                known.push(at);
            }
        }
        Graph { locked, by_name }
    }

    /// A part of the project.
    fn part(&self, name: &str) -> Option<usize> {
        let mut found = self.by_name.get(name)?.iter();
        found.find(|at| self.locked[**at].source.is_none()).copied()
    }

    fn needs_by_name(&self, part: usize) -> HashMap<&'a str, Vec<usize>> {
        let mut needs: HashMap<&str, Vec<usize>> = HashMap::new();
        for need in &self.locked[part].needs {
            let known = needs.entry(&need.name).or_default();
            if known.len() < MOST_VERSIONS {
                known.extend(self.find(need));
            }
        }
        needs
    }

    fn find(&self, need: &Need) -> impl Iterator<Item = usize> {
        let known = self.by_name.get(need.name.as_str());
        let known = known.map_or(&[][..], Vec::as_slice);
        known.iter().copied().filter(|at| {
            let one = &self.locked[*at];
            need.version
                .as_ref()
                .is_none_or(|version| *version == one.version)
                && (need.source.is_none() || need.source == one.source)
        })
    }

    /// The ones that an ask is about. With several versions of a package in one
    /// part of the project, the wanted version tells them apart.
    fn chosen(&self, known: &[usize], ask: &Ask) -> Vec<usize> {
        if let ([_, _, ..], Some(wanted)) = (known, &ask.wanted) {
            let fitting = known.iter().copied();
            let fitting: Vec<usize> = fitting
                .filter(|at| fits(wanted, &self.locked[*at].version))
                .collect();
            if !fitting.is_empty() {
                return fitting;
            }
        }
        known.to_vec()
    }

    /// Everything that is needed from there on. What a part of the project
    /// needs is only followed if no manifest tells more about it.
    fn reach(&self, start: Vec<usize>, parts: &HashSet<usize>) -> HashSet<usize> {
        let mut seen = HashSet::new();
        let mut open = start;
        while let Some(at) = open.pop() {
            if seen.insert(at) && !parts.contains(&at) {
                for need in &self.locked[at].needs {
                    open.extend(self.find(need));
                }
            }
        }
        seen
    }
}

#[cfg(test)]
mod tests;
