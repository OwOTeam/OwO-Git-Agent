//! What belongs to what in a `yarn.lock`, the one of Yarn 1 as well as the one
//! since Yarn 2. It has the wishes themselves as names of its entries, such as
//! `react@^19.0.0`. What is only for development follows from the manifests.

use std::collections::HashSet;
use std::collections::hash_map::{Entry, HashMap};

use super::graph::{Uses, reach};
use super::package_json::{Manifest, is_name, names, sign, split};
use super::{Ask, List, Origin, Package, Systems};

/// One entry of the lock file.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Locked {
    /// Every wish that leads here, such as `react@npm:^19.0.0`.
    pub wishes: Vec<String>,
    pub name: String,
    pub version: Option<String>,
    pub origin: Option<Origin>,
    pub systems: Systems,
    /// Code of the project itself, or of another folder on this computer.
    pub own: bool,
    /// For a part of the project, relative to the lock file.
    pub folder: Option<String>,
    /// Name and wish.
    pub needs: Vec<(String, String)>,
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
pub fn list(locked: &[Locked], manifests: &[Manifest]) -> List {
    let book = Book::new(locked);
    let mut list = List::default();
    let mut asked: HashMap<usize, Vec<&Ask>> = HashMap::new();
    let (mut for_use, mut for_dev) = (Vec::new(), Vec::new());
    let parts = names(manifests);
    // What the project itself asks for by a name. `None` if that is not one and
    // the same entry everywhere.
    let mut chosen: HashMap<&str, Option<usize>> = HashMap::new();
    for ask in all_asks(manifests, false) {
        let at = book.find_ask(ask);
        let known = chosen.entry(&ask.key).or_insert(at);
        if *known != at {
            *known = None;
        }
        match at {
            Some(at) => {
                asked.entry(at).or_default().push(ask);
                let start = if ask.dev { &mut for_dev } else { &mut for_use };
                start.push(at);
            }
            // Yarn 1 does not note the parts of the project.
            None if parts.contains(ask.name()) => {}
            None => list.add_unlocked(ask),
        }
    }
    // Yarn does not install what the user of a part has to bring. Inside of the
    // project, that can only be what another line asks for. It is no use of its
    // own, so no way starts from it.
    for ask in all_asks(manifests, true) {
        match chosen.get(&*ask.key) {
            Some(Some(at)) => asked.entry(*at).or_default().push(ask),
            // Already in the list, but nobody knows which one this gets.
            Some(None) => {}
            None if parts.contains(ask.name()) => {}
            None => list.add_unlocked(ask),
        }
    }
    let mut complete = true;
    let mut needs: Vec<Vec<usize>> = Vec::new();
    let read: HashSet<&str> = manifests.iter().map(|one| one.folder.as_str()).collect();
    for one in locked {
        // What a part of the project needs is in its manifest, and only there
        // it says what is for development.
        if let Some(folder) = &one.folder {
            complete &= read.contains(folder.as_str());
            needs.push(Vec::new());
            continue;
        }
        let mut found = Vec::new();
        for (name, wanted) in &one.needs {
            let at = book.find(name, wanted);
            complete &= at.is_some();
            found.extend(at);
        }
        needs.push(found);
    }
    // Yarn notes a package twice if it has a small change for it. Whoever needs
    // one of them needs the other one, too.
    let mut twins: HashMap<(&str, &Option<String>), usize> = HashMap::new();
    for (at, one) in locked.iter().enumerate().filter(|(_, one)| !one.own) {
        if let Some(other) = twins.insert((&one.name, &one.version), at) {
            needs[at].push(other);
            needs[other].push(at);
        }
    }
    let for_use = reach(for_use, &needs);
    let for_dev = reach(for_dev, &needs);
    // Something that nobody needs must have a manifest that was not found.
    let is_lost = |at: usize| !locked[at].own && !for_use[at] && !for_dev[at];
    let complete = complete && !(0..locked.len()).any(is_lost);
    let uses = Uses {
        for_use,
        for_dev,
        complete,
    };
    for (at, one) in locked.iter().enumerate() {
        if one.own {
            // The project around all others is no part of itself.
            list.own += usize::from(one.folder.as_deref() != Some(""));
            continue;
        }
        let mut package = Package::named(&one.name, one.version.as_deref());
        package.origin = one.origin;
        package.systems = one.systems.clone();
        package.only_dev = uses.only_dev(at);
        package.asked_by(asked.get(&at).map_or(&[], Vec::as_slice));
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

fn all_asks(manifests: &[Manifest], peer: bool) -> impl Iterator<Item = &Ask> {
    let asks = manifests.iter().flat_map(|manifest| &manifest.asks);
    asks.filter(move |ask| ask.peer == peer)
}

/// The entries by the words of the wishes that lead to them. Without the exact
/// words nobody knows which one is in use, not even if there is only one.
struct Book(HashMap<u64, Option<usize>>);

impl Book {
    fn new(locked: &[Locked]) -> Self {
        let mut book = Book(HashMap::new());
        for (at, one) in locked.iter().enumerate() {
            for wish in &one.wishes {
                let (name, wanted) = split(wish);
                book.note(sign(name, wanted), at);
                // `::` begins what Yarn adds, such as who asks for a file.
                if let Some((wanted, _)) = wanted.split_once("::") {
                    book.note(sign(name, wanted), at);
                }
            }
        }
        book
    }

    /// With two entries for the same words, neither of them is certain.
    fn note(&mut self, sign: u64, at: usize) {
        match self.0.entry(sign) {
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

    fn find_ask(&self, ask: &Ask) -> Option<usize> {
        let exact = self.0.get(&ask.sign).copied().flatten();
        exact.or_else(|| match (&ask.package, &ask.wanted) {
            (None, Some(wanted)) => self.find(&ask.key, wanted),
            _ => None,
        })
    }

    /// Since Yarn 2, `npm:` stands in front of a version.
    fn find(&self, name: &str, wanted: &str) -> Option<usize> {
        let signs = [sign(name, wanted), sign(name, &format!("npm:{wanted}"))];
        signs.iter().find_map(|sign| *self.0.get(sign)?)
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::super::package_json::ask;
    use super::*;

    fn locked(wishes: &[&str], version: &str, needs: &[(&str, &str)]) -> Locked {
        let needs = needs.iter();
        Locked {
            wishes: wishes.iter().map(|wish| (*wish).to_owned()).collect(),
            name: real_name(wishes[0]).to_owned(),
            version: Some(version.to_owned()),
            origin: Some(Origin::Registry),
            needs: needs
                .map(|(name, wanted)| ((*name).to_owned(), (*wanted).to_owned()))
                .collect(),
            ..Locked::default()
        }
    }

    fn part(wishes: &[&str], folder: &str) -> Locked {
        Locked {
            own: true,
            folder: Some(folder.to_owned()),
            ..locked(wishes, "0.0.0-use.local", &[])
        }
    }

    fn manifest(folder: &str, name: &str, asks: Vec<Ask>) -> Manifest {
        Manifest {
            folder: folder.to_owned(),
            name: Some(name.to_owned()),
            asks,
        }
    }

    fn one<'a>(packages: &'a [Package], name: &str, version: &str) -> &'a Package {
        let mut found = packages.iter().filter(|package| {
            package.name == name && package.version.as_deref().unwrap_or_default() == version
        });
        let first = found.next().unwrap();
        assert_eq!(found.next(), None, "{name} {version} is there twice");
        first
    }

    #[test]
    fn knows_the_real_name() {
        for (wish, name) in [
            ("lodash@^4", "lodash"),
            ("@a/b@npm:^4", "@a/b"),
            ("old@npm:lodash@^3", "lodash"),
            ("old@npm:@a/b@^3", "@a/b"),
            ("lodash@npm:latest", "lodash"),
        ] {
            assert_eq!(real_name(wish), name, "{wish}");
        }
    }

    #[test]
    fn follows_the_wishes_from_the_manifests() {
        let entries = [
            locked(&["a@^1"], "1.0.0", &[("ms", "^2.1.0")]),
            locked(&["b@^1"], "1.0.0", &[("ms", "2.0.0")]),
            locked(&["ms@2.0.0"], "2.0.0", &[]),
            locked(&["ms@^2.1.0", "ms@^2.1.1"], "2.1.3", &[]),
        ];
        let shop = manifest(
            "",
            "shop",
            vec![ask("a", "^1", false), ask("till", "*", false)],
        );
        let till = manifest("till", "till", vec![ask("b", "^1", true)]);
        let list = list(&entries, &[shop, till]);
        assert_eq!(list.own, 1);
        let packages = list.sorted();
        assert_eq!(packages.len(), 4);
        assert_eq!(one(&packages, "ms", "2.1.3").only_dev, Some(false));
        assert_eq!(one(&packages, "ms", "2.0.0").only_dev, Some(true));
        assert!(!one(&packages, "ms", "2.0.0").direct);
    }

    #[test]
    fn does_not_guess_what_is_for_development() {
        let entries = [
            locked(&["a@^1"], "1.0.0", &[]),
            // Nobody asks for it, so there must be another manifest.
            locked(&["b@^1"], "1.0.0", &[]),
        ];
        let shop = manifest("", "shop", vec![ask("a", "^1", true)]);
        let packages = list(&entries, &[shop]).sorted();
        assert!(packages.iter().all(|one| one.only_dev.is_none()));
        // Since Yarn 2, the lock file names the parts itself.
        let entries = [
            locked(&["a@npm:^1"], "1.0.0", &[]),
            part(&["shop@workspace:."], ""),
            part(&["till@workspace:till"], "till"),
        ];
        let shop = || manifest("", "shop", vec![ask("a", "^1", true)]);
        let all = list(&entries, &[shop(), manifest("till", "till", Vec::new())]);
        assert_eq!(all.own, 1);
        assert_eq!(all.sorted()[0].only_dev, Some(true));
        assert_eq!(list(&entries, &[shop()]).sorted()[0].only_dev, None);
    }

    #[test]
    fn a_package_with_a_small_change_is_one_package() {
        let patch = "typescript@patch:typescript@npm%3A^5#optional!builtin<compat/typescript>";
        let entries = [
            locked(&["typescript@npm:^5"], "5.9.3", &[]),
            locked(&[patch], "5.9.3", &[]),
        ];
        let shop = manifest("", "shop", vec![ask("typescript", "^5", true)]);
        let packages = list(&entries, &[shop]).sorted();
        let typescript = one(&packages, "typescript", "5.9.3");
        assert_eq!((typescript.direct, typescript.only_dev), (true, Some(true)));
    }

    #[test]
    fn takes_only_what_has_the_same_words() {
        let bound = "file@file:./a.tgz::hash=1f&locator=shop%40workspace%3A.";
        let entries = [
            locked(&["a@github:x/a"], "1.0.0", &[]),
            locked(&["b@npm:^1"], "1.0.0", &[]),
            locked(&["old@npm:c@^1"], "1.0.0", &[]),
            locked(&[bound], "1.0.0", &[]),
        ];
        let asks = vec![
            ask("a", "github:x/a", false),
            ask("b", "^3", false),
            ask("old", "npm:c@^1", false),
            ask("file", "file:./a.tgz", false),
        ];
        let packages = list(&entries, &[manifest("", "shop", asks)]).sorted();
        assert!(one(&packages, "a", "1.0.0").direct);
        assert!(one(&packages, "file", "1.0.0").direct);
        assert_eq!(one(&packages, "c", "1.0.0").aliases, ["old"]);
        // The lock file is older than the wish, so nobody knows the version,
        // and nobody knows either what the entry is there for.
        assert_eq!(one(&packages, "b", "").asked, ["^3"]);
        let b = one(&packages, "b", "1.0.0");
        assert_eq!((b.direct, b.only_dev), (false, None));
    }

    #[test]
    fn what_others_have_to_bring_is_no_use_of_its_own() {
        let entries = [
            locked(&["react@^19"], "19.2.0", &[("ms", "^2")]),
            locked(&["ms@^2"], "2.1.3", &[]),
            locked(&["vue@^2"], "2.7.0", &[]),
            locked(&["vue@^3"], "3.5.0", &[]),
        ];
        let peer = |name: &str, wanted: &str| Ask {
            peer: true,
            ..ask(name, wanted, false)
        };
        let till = vec![
            peer("react", ">=18"),
            peer("vue", ">=2"),
            peer("svelte", "^5"),
            ask("vue", "^2", true),
        ];
        let shop = vec![ask("react", "^19", true), ask("vue", "^3", true)];
        let manifests = [manifest("till", "till", till), manifest("", "shop", shop)];
        let packages = list(&entries, &manifests).sorted();
        assert_eq!(packages.len(), 5);
        // The shop is the only one that could bring it.
        let react = one(&packages, "react", "19.2.0");
        assert_eq!((react.direct, react.only_dev), (true, Some(true)));
        assert_eq!(react.asked, ["^19", ">=18"]);
        assert_eq!(one(&packages, "ms", "2.1.3").only_dev, Some(true));
        // It could get either of them.
        assert_eq!(one(&packages, "vue", "2.7.0").asked, ["^2"]);
        assert_eq!(one(&packages, "vue", "3.5.0").asked, ["^3"]);
        // Nobody here brings it.
        let svelte = one(&packages, "svelte", "");
        assert_eq!((svelte.direct, svelte.only_dev), (true, None));
        assert_eq!(svelte.asked, ["^5"]);
    }
}
