//! What belongs to what in a `Cargo.lock`. It names the packages and what each
//! of them needs, but not what is only for development. That follows from the
//! manifests of the project, one step after the other.

use std::collections::{HashMap, HashSet};

use super::version::{Version, fits, none_fits};
use super::{Ask, Budget, List, Origin, Package, Text};

/// Versions of one package that are looked at. Real projects have a few.
const MOST_VERSIONS: usize = 20;

/// One entry of the lock file.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Locked {
    pub name: Text,
    pub version: Text,
    /// Missing for the parts of the project itself.
    pub source: Option<Text>,
    pub needs: Vec<Need>,
}

/// What an entry needs: `syn`, `syn 2.0.1` or `syn 2.0.1 (registry+https://…)`,
/// only as much as is necessary to find it.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Need {
    pub name: Text,
    pub version: Option<Text>,
    pub source: Option<Text>,
}

impl Need {
    pub fn parse(text: &str, budget: &Budget) -> Self {
        let mut words = text.splitn(3, ' ');
        Need {
            name: budget.text(words.next().unwrap_or_default()),
            version: words.next().map(|version| budget.text(version)),
            source: words
                .next()
                .map(|source| budget.text(source.trim_matches(['(', ')']))),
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
pub fn by_key<'a>(shared: &'a [Ask], budget: &Budget) -> HashMap<&'a str, &'a Ask> {
    let shared = budget.each(shared);
    shared.map(|ask| (ask.key.as_str(), ask)).collect()
}

/// `serde = { workspace = true }` gets the rest from the workspace.
pub fn inherit(asks: &mut [Ask], shared: &HashMap<&str, &Ask>, budget: &Budget) {
    for ask in budget.each(asks).filter(|ask| ask.inherits) {
        if let Some(shared) = shared.get(ask.key.as_str()) {
            ask.package.clone_from(&shared.package);
            ask.wanted.clone_from(&shared.wanted);
            ask.own = shared.own;
        }
    }
}

/// Everything that is locked, and what only a manifest names. `complete` says
/// that all manifests that were found could also be read.
pub fn list(locked: &[Locked], manifests: &[Manifest], complete: bool, budget: &Budget) -> List {
    let graph = Graph::new(locked, budget);
    let mut list = List::default();
    let mut asked: HashMap<usize, Vec<&Ask>> = HashMap::new();
    let mut parts = HashSet::new();
    // Several manifests can have the same name.
    let mut needs_of: HashMap<usize, HashMap<&str, Vec<usize>>> = HashMap::new();
    // Where the ways into the packages of others begin.
    let (mut for_use, mut for_dev) = (Vec::new(), Vec::new());
    for manifest in budget.each(manifests) {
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
        for ask in budget.each(&manifest.asks) {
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
    for (at, one) in budget.each(locked.iter().enumerate()) {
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
        let asks = asked.remove(&at).unwrap_or_default();
        package.probable = none_fits(&asks, graph.versions.get(&at), fits, budget);
        package.asked_by(budget.each(asks));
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
    /// Taken apart once, as many wishes ask for them again.
    versions: HashMap<usize, Version>,
    budget: &'a Budget,
}

impl<'a> Graph<'a> {
    fn new(locked: &'a [Locked], budget: &'a Budget) -> Self {
        let mut by_name: HashMap<&str, Vec<usize>> = HashMap::new();
        for (at, one) in budget.each(locked.iter().enumerate()) {
            let known = by_name.entry(&one.name).or_default();
            if known.len() < MOST_VERSIONS {
                known.push(at);
            }
        }
        let versions = budget.each(by_name.values().flatten().copied());
        let versions = versions.filter_map(|at| Some((at, Version::parse(&locked[at].version)?)));
        Graph {
            versions: versions.collect(),
            locked,
            by_name,
            budget,
        }
    }

    /// A part of the project.
    fn part(&self, name: &str) -> Option<usize> {
        let mut found = self.by_name.get(name)?.iter();
        found.find(|at| self.locked[**at].source.is_none()).copied()
    }

    fn needs_by_name(&self, part: usize) -> HashMap<&'a str, Vec<usize>> {
        let mut needs: HashMap<&str, Vec<usize>> = HashMap::new();
        for need in self.budget.each(&self.locked[part].needs) {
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
        self.budget.each(known.iter().copied()).filter(|at| {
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
            let fitting = self.budget.each(known.iter().copied());
            let fitting: Vec<usize> = fitting
                .filter(|at| {
                    let version = self.versions.get(at);
                    // Every condition is read again for every version.
                    self.budget.spend(wanted.len());
                    version.is_some_and(|version| fits(wanted, version) == Some(true))
                })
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
            if !self.budget.spend(1) {
                break;
            }
            if seen.insert(at) && !parts.contains(&at) {
                for need in self.budget.each(&self.locked[at].needs) {
                    open.extend(self.find(need));
                }
            }
        }
        seen
    }
}

#[cfg(test)]
mod tests;
