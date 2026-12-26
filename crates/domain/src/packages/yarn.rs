//! What belongs to what in a `yarn.lock`, the one of Yarn 1 as well as the one
//! since Yarn 2. It has the wishes themselves as names of its entries, such as
//! `react@^19.0.0`. What is only for development follows from the manifests.

use std::collections::HashSet;
use std::collections::hash_map::{Entry, HashMap};
use std::sync::Arc;

use super::graph::{Uses, reach};
use super::package_json::{Manifest, is_name, names, sign, split};
use super::version::{Version, fits_npm};
use super::{Ask, Budget, List, Origin, Package, Systems, Text};

pub use rules::{Resolution, Rules};

mod rules;

/// Of one package that are looked at if none has the same words.
const MOST_VERSIONS: usize = 20;

/// One entry of the lock file.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Locked {
    /// Every wish that leads here, such as `react@npm:^19.0.0`.
    pub wishes: Vec<Text>,
    pub name: Text,
    pub version: Option<Text>,
    pub origin: Option<Origin>,
    pub systems: Arc<Systems>,
    /// Code of the project itself, or of another folder on this computer.
    pub own: bool,
    /// For a part of the project, relative to the lock file.
    pub folder: Option<Text>,
    /// Name and wish.
    pub needs: Vec<(Text, Text)>,
}

/// The real name of a package that the project calls something else, as in
/// `old@npm:lodash@^3`.
pub fn real_name(wish: &str) -> &str {
    let (name, wanted) = split(wish);
    match wanted.strip_prefix("npm:") {
        Some(real) if is_name(real) && real.contains('@') => split(real).0,
        _ => name,
    }
}

/// Everything that is locked, and what only a manifest names.
pub fn list(locked: &[Locked], manifests: &[Manifest], rules: &Rules, budget: &Budget) -> List {
    let book = Book::new(locked, rules, budget);
    let mut list = List::default();
    let mut asked: HashMap<usize, Vec<&Ask>> = HashMap::new();
    let (mut for_use, mut for_dev) = (Vec::new(), Vec::new());
    let parts = names(manifests);
    // What the project itself asks for by a name. `None` if that is not one and
    // the same entry everywhere.
    let mut chosen: HashMap<&str, Option<usize>> = HashMap::new();
    let mut certain: HashSet<usize> = HashSet::new();
    let mut complete = true;
    for ask in all_asks(manifests, false, budget) {
        let exact = book.find_ask(ask);
        let is_part = parts.contains(ask.name());
        // The lock file can be older than the wish, or a setting that nobody
        // reads here changes it.
        let at = exact.or_else(|| book.likely(ask).filter(|_| !is_part));
        let known = chosen.entry(&ask.key).or_insert(at);
        if *known != at {
            *known = None;
        }
        if let Some(at) = exact {
            certain.insert(at);
            let start = if ask.dev { &mut for_dev } else { &mut for_use };
            start.push(at);
        }
        match at {
            Some(at) => {
                complete &= exact.is_some();
                asked.entry(at).or_default().push(ask);
            }
            // Yarn 1 does not note the parts of the project.
            None if is_part => {}
            None => list.add_unlocked(ask),
        }
    }
    // Yarn does not install what the user of a part has to bring. Inside of the
    // project, that can only be what another line asks for. It is no use of its
    // own, so no way starts from it.
    for ask in all_asks(manifests, true, budget) {
        match chosen.get(ask.key.as_str()) {
            Some(Some(at)) => asked.entry(*at).or_default().push(ask),
            // Already in the list, but nobody knows which one this gets.
            Some(None) => {}
            None if parts.contains(ask.name()) => {}
            None => list.add_unlocked(ask),
        }
    }
    let mut needs: Vec<Vec<usize>> = Vec::new();
    let read: HashSet<&str> = manifests.iter().map(|one| one.folder.as_str()).collect();
    for one in budget.each(locked) {
        // What a part of the project needs is in its manifest, and only there
        // it says what is for development.
        if let Some(folder) = &one.folder {
            complete &= read.contains(folder.as_str());
            needs.push(Vec::new());
            continue;
        }
        let mut found = Vec::new();
        for (name, wanted) in budget.each(&one.needs) {
            let at = book.find_need(one, name, wanted);
            complete &= at.is_some();
            found.extend(at);
        }
        needs.push(found);
    }
    // Yarn notes a package twice if it has a small change for it. Whoever needs
    // one of them needs the other one, too.
    let mut twins: HashMap<(&str, &Option<Text>), usize> = HashMap::new();
    let others = budget.each(locked.iter().enumerate());
    for (at, one) in others.filter(|(_, one)| !one.own) {
        if let Some(other) = twins.insert((&one.name, &one.version), at) {
            needs[at].push(other);
            needs[other].push(at);
        }
    }
    let for_use = reach(for_use, &needs, budget);
    let for_dev = reach(for_dev, &needs, budget);
    // Something that nobody needs must have a manifest that was not found.
    let mut all = budget.each(locked.iter().enumerate());
    let complete = complete && all.all(|(at, one)| one.own || for_use[at] || for_dev[at]);
    let uses = Uses {
        for_use,
        for_dev,
        complete,
    };
    for (at, one) in budget.each(locked.iter().enumerate()) {
        if one.own {
            // The project around all others is no part of itself.
            list.own += usize::from(one.folder.as_deref() != Some(""));
            continue;
        }
        let mut package = Package::named(&one.name, one.version.as_ref());
        package.origin = one.origin;
        package.systems = Arc::clone(&one.systems);
        package.only_dev = uses.only_dev(at);
        package.asked_by(budget.each(asked.remove(&at).unwrap_or_default()));
        package.probable = package.direct && !certain.contains(&at);
        list.add(package);
    }
    // Yarn 1 again: here only the manifests tell.
    if locked.iter().all(|one| one.folder.is_none()) {
        list.own += manifests
            .iter()
            .filter(|one| !one.folder.is_empty())
            .count();
    }
    list
}

fn all_asks<'a>(
    manifests: &'a [Manifest],
    peer: bool,
    budget: &'a Budget,
) -> impl Iterator<Item = &'a Ask> {
    let asks = manifests.iter().flat_map(|manifest| &manifest.asks);
    budget.each(asks).filter(move |ask| ask.peer == peer)
}

/// The entries by the words of the wishes that lead to them.
struct Book<'a> {
    by_wish: HashMap<u64, Option<usize>>,
    /// All entries with the same name, the newest one first.
    by_name: HashMap<&'a str, Vec<usize>>,
    versions: Vec<Option<Version>>,
    rules: &'a Rules,
    budget: &'a Budget,
}

impl<'a> Book<'a> {
    fn new(locked: &'a [Locked], rules: &'a Rules, budget: &'a Budget) -> Self {
        let mut book = Book {
            by_wish: HashMap::new(),
            by_name: HashMap::new(),
            versions: Vec::new(),
            rules,
            budget,
        };
        let versions = budget.each(locked).map(|one| {
            let version = one.version.as_deref();
            version.and_then(Version::parse)
        });
        book.versions = versions.collect();
        for (at, one) in budget.each(locked.iter().enumerate()) {
            for wish in budget.each(&one.wishes) {
                budget.spend(wish.len());
                let (name, wanted) = split(wish);
                book.note(sign(name, wanted), at);
                // `::` begins what Yarn adds, such as who asks for a file.
                if let Some((wanted, _)) = wanted.split_once("::") {
                    book.note(sign(name, wanted), at);
                }
                let known = book.by_name.entry(name).or_default();
                if !one.own && known.last() != Some(&at) {
                    known.push(at);
                }
            }
        }
        let versions = &book.versions;
        for known in budget.each(book.by_name.values_mut()) {
            budget.spend(known.len() * 20);
            known.sort_by(|a, b| versions[*b].cmp(&versions[*a]));
            known.truncate(MOST_VERSIONS);
        }
        book
    }

    /// With two entries for the same words, neither of them is certain.
    fn note(&mut self, sign: u64, at: usize) {
        match self.by_wish.entry(sign) {
            Entry::Vacant(free) => {
                free.insert(Some(at));
            }
            Entry::Occupied(mut known) => {
                if *known.get() != Some(at) {
                    known.insert(None);
                }
            }
        }
    }

    /// Without the same words, the newest one that fits, even if only another
    /// part of the project has it. Or else simply the newest one.
    fn likely(&self, ask: &Ask) -> Option<usize> {
        let known = self.by_name.get(ask.key.as_str())?;
        let fitting = self.budget.each(known).find(|at| {
            let wanted = ask.wanted.as_deref().unwrap_or_default();
            self.budget.spend(wanted.len());
            let version = self.versions[**at].as_ref();
            version.and_then(|version| fits_npm(wanted, version)) == Some(true)
        });
        fitting.or(known.first()).copied()
    }

    fn find_ask(&self, ask: &Ask) -> Option<usize> {
        // What the project sets for all its parts comes before the wish itself.
        let set = self.rules.for_ask(ask, self.budget);
        let exact = set.and_then(|wanted| self.find(&ask.key, wanted));
        let exact = exact.or_else(|| self.by_wish.get(&ask.sign).copied().flatten());
        exact.or_else(|| match (&ask.package, &ask.wanted) {
            (None, Some(wanted)) => self.find(&ask.key, wanted),
            _ => None,
        })
    }

    fn find_need(&self, by: &Locked, name: &str, wanted: &str) -> Option<usize> {
        let set = self.rules.for_need(by, name, wanted, self.budget);
        let found = set.and_then(|wanted| self.find(name, wanted));
        found.or_else(|| self.find(name, wanted))
    }

    /// Since Yarn 2, `npm:` stands in front of a version.
    fn find(&self, name: &str, wanted: &str) -> Option<usize> {
        // Four times the words, to make a number of them.
        self.budget.spend((name.len() + wanted.len()) * 4);
        let signs = [sign(name, wanted), sign(name, &format!("npm:{wanted}"))];
        signs.iter().find_map(|sign| *self.by_wish.get(sign)?)
    }
}

#[cfg(test)]
mod tests;
