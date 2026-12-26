//! What belongs to what in a `pnpm-lock.yaml`. For every part of the project it
//! names what was chosen for every wish, so nothing has to be searched for.

use std::collections::{HashMap, HashSet};
use std::sync::Arc;

use super::graph::{Uses, reach};
use super::package_json::{Manifest, names, split};
use super::{Ask, Budget, List, Origin, Package, Systems, Text};

/// What is the same for all entries of a package. It is there only once, as one
/// package can have thousands of entries.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct About {
    pub name: Text,
    pub version: Option<Text>,
    pub origin: Option<Origin>,
    pub script: Option<bool>,
    pub systems: Arc<Systems>,
    /// For the copy of a folder of the project, relative to the lock file.
    pub folder: Option<Text>,
}

/// One entry of the lock file.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Locked {
    /// Such as `react-dom@19.2.0(react@19.2.0)`: a package has several entries
    /// if it was put together with different others.
    pub key: Text,
    pub about: Arc<About>,
    /// Name and choice, as in `Wish`.
    pub needs: Vec<(Text, Text)>,
    /// Only noted for pnpm itself and its settings.
    pub aside: bool,
}

/// What one part of the project wants, and what it got.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Importer {
    /// Relative to the lock file, and empty right beside it.
    pub folder: Text,
    pub wishes: Vec<Wish>,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Wish {
    pub ask: Ask,
    /// A version, the key of an entry, or `link:` with a folder.
    pub chosen: Text,
    /// It is in the settings of pnpm, and in no manifest.
    pub in_settings: bool,
}

/// The name and the version in the key of an entry. The version is `None` if
/// there is an address or a folder instead.
pub fn take_apart(key: &str) -> (&str, Option<&str>) {
    let (name, rest) = split(key);
    let rest = rest.split('(').next().unwrap_or_default();
    // `work:1.0.0` is from a registry that the project calls "work", and
    // `runtime:24.1.0` is Node.js itself.
    let version = match rest.split_once(':') {
        Some(("file" | "link", _)) => return (name, None),
        Some((_, version)) => version,
        None => rest,
    };
    let is_version = version.starts_with(|first: char| first.is_ascii_digit());
    (name, is_version.then_some(version))
}

/// A folder of the project itself, which has no entry.
fn is_folder(chosen: &str) -> bool {
    chosen.starts_with("link:")
}

/// Everything that is locked, and what only a manifest names.
pub fn list(
    locked: &[Locked],
    importers: &[Importer],
    manifests: &[Manifest],
    budget: &Budget,
) -> List {
    let places = budget.each(locked.iter().enumerate());
    let places: HashMap<&str, usize> = places.map(|(at, one)| (one.key.as_str(), at)).collect();
    let find = |name: &str, chosen: &str| {
        budget.spend(name.len() + chosen.len());
        let key = format!("{name}@{chosen}");
        let at = places
            .get(key.as_str())
            .or_else(|| places.get(chosen))
            .copied();
        at.filter(|_| !budget.is_over())
    };
    let mut list = List::default();
    let mut asked: HashMap<usize, Vec<&Ask>> = HashMap::new();
    // By the folder of the part, and then by the name: what is wanted, and the
    // entry that was found for it.
    let mut wishes: HashMap<&str, HashMap<&str, (&Wish, Option<usize>)>> = HashMap::new();
    let read: HashSet<&str> = manifests.iter().map(|one| one.folder.as_str()).collect();
    let (mut for_use, mut for_dev, mut in_settings) = (Vec::new(), Vec::new(), Vec::new());
    // Something without an entry can bring along what nobody knows of.
    let mut complete = true;
    for importer in budget.each(importers) {
        let is_read = read.contains(importer.folder.as_str());
        let of_part = wishes.entry(importer.folder.as_str()).or_default();
        for wish in budget.each(&importer.wishes) {
            let at = find(&wish.ask.key, &wish.chosen);
            complete &= at.is_some() || is_folder(&wish.chosen);
            if wish.in_settings {
                in_settings.extend(at);
            } else if wish.ask.dev {
                for_dev.extend(at);
            } else {
                for_use.extend(at);
            }
            // Otherwise the manifest says what is wanted now.
            if wish.in_settings || !is_read {
                if let Some(at) = at {
                    asked.entry(at).or_default().push(&wish.ask);
                }
            } else {
                of_part.insert(&wish.ask.key, (wish, at));
            }
        }
    }
    let parts = names(manifests);
    let asks = budget.each(manifests.iter().flat_map(|manifest| &manifest.asks));
    let asks = asks.filter(|ask| !ask.peer);
    let used: HashSet<&str> = asks.map(|ask| ask.key.as_str()).collect();
    for manifest in budget.each(manifests) {
        let of_part = wishes.get(manifest.folder.as_str());
        for ask in budget.each(&manifest.asks) {
            let wish = of_part.and_then(|wishes| wishes.get(ask.key.as_str()));
            match wish {
                // A folder of the project has no entry.
                Some((wish, _)) if is_folder(&wish.chosen) => {}
                Some((wish, Some(at))) => {
                    // `catalog:` stands for what the lock file knows.
                    let ask = if ask.wanted.is_some() { ask } else { &wish.ask };
                    asked.entry(*at).or_default().push(ask);
                }
                _ if parts.contains(ask.name()) => {}
                // Depending on its settings, pnpm leaves out what the user of a
                // part has to bring. Then another line says what is in use.
                _ if ask.peer && used.contains(ask.key.as_str()) => {}
                _ => list.add_unlocked(ask),
            }
        }
    }
    let mut needs: Vec<Vec<usize>> = Vec::new();
    for one in budget.each(locked) {
        let mut found = Vec::new();
        for (name, chosen) in budget.each(&one.needs) {
            let at = find(name, chosen);
            complete &= at.is_some() || is_folder(chosen);
            found.extend(at);
        }
        needs.push(found);
    }
    let uses = Uses {
        for_use: reach(for_use, &needs, budget),
        for_dev: reach(for_dev, &needs, budget),
        complete,
    };
    let in_settings = reach(in_settings, &needs, budget);
    let folders = importers.iter().map(|one| one.folder.as_str());
    let mut own: HashSet<&str> = folders.filter(|folder| !folder.is_empty()).collect();
    for (at, one) in budget.each(locked.iter().enumerate()) {
        let about = &one.about;
        if let Some(folder) = &about.folder {
            own.insert(folder);
            continue;
        }
        // pnpm notes itself as well, but it is no part of the project.
        if one.aside && !in_settings[at] {
            continue;
        }
        let mut package = Package::named(&about.name, about.version.as_ref());
        package.origin = about.origin;
        package.script = about.script;
        package.systems = Arc::clone(&about.systems);
        package.only_dev = uses.only_dev(at);
        package.asked_by(budget.each(asked.remove(&at).unwrap_or_default()));
        list.add(package);
    }
    list.own = own.len();
    list
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::super::package_json::ask;
    use super::*;

    fn list(locked: &[Locked], importers: &[Importer], manifests: &[Manifest]) -> List {
        super::list(locked, importers, manifests, &Budget::default())
    }

    fn locked(key: &str, needs: &[(&str, &str)]) -> Locked {
        let (name, version) = take_apart(key);
        let needs = needs.iter();
        let about = About {
            name: name.into(),
            version: version.map(Text::from),
            origin: Some(Origin::Registry),
            ..About::default()
        };
        Locked {
            key: Text::whole(key),
            about: Arc::new(about),
            needs: needs
                .map(|(name, chosen)| (Text::from(*name), Text::from(*chosen)))
                .collect(),
            ..Locked::default()
        }
    }

    fn wish(name: &str, wanted: &str, chosen: &str, dev: bool) -> Wish {
        Wish {
            ask: ask(name, wanted, dev),
            chosen: chosen.into(),
            in_settings: false,
        }
    }

    fn importer(folder: &str, wishes: Vec<Wish>) -> Importer {
        Importer {
            folder: Text::whole(folder),
            wishes,
        }
    }

    fn manifest(folder: &str, asks: Vec<Ask>) -> Manifest {
        Manifest {
            folder: folder.to_owned(),
            name: None,
            asks,
        }
    }

    fn one<'a>(packages: &'a [Package], name: &str) -> &'a Package {
        let mut found = packages.iter().filter(|package| package.name == name);
        let first = found.next().unwrap();
        assert_eq!(found.next(), None, "{name} is there twice");
        first
    }

    #[test]
    fn takes_keys_apart() {
        for (key, name, version) in [
            ("react@19.2.0", "react", Some("19.2.0")),
            ("@a/b@1.0.0(c@2.0.0(d@3.0.0))", "@a/b", Some("1.0.0")),
            ("node@runtime:24.1.0", "node", Some("24.1.0")),
            ("lib@work:1.0.0", "lib", Some("1.0.0")),
            ("lib@file:packages/lib(c@2.0.0)", "lib", None),
            ("lib@file:1.0.tgz", "lib", None),
            ("lib@https://a.b/c.tgz", "lib", None),
            ("lib", "lib", None),
        ] {
            assert_eq!(take_apart(key), (name, version), "{key}");
        }
    }

    #[test]
    fn one_package_with_different_others_is_one_line() {
        let entries = [
            locked("dom@1.0.0(react@18.0.0)", &[("react", "18.0.0")]),
            locked("dom@1.0.0(react@19.0.0)", &[("react", "19.0.0")]),
            locked("react@18.0.0", &[]),
            locked("react@19.0.0", &[]),
        ];
        let importers = [
            importer("", vec![wish("dom", "^1", "1.0.0(react@19.0.0)", false)]),
            importer("old", vec![wish("dom", "1", "1.0.0(react@18.0.0)", true)]),
        ];
        let manifests = [
            manifest("", vec![ask("dom", "^1", false)]),
            manifest("old", vec![ask("dom", "1", true)]),
        ];
        let list = list(&entries, &importers, &manifests);
        assert_eq!(list.own, 1);
        let packages = list.sorted(&Budget::default());
        assert_eq!(packages.len(), 3);
        let dom = one(&packages, "dom");
        assert_eq!((dom.direct, dom.only_dev), (true, Some(false)));
        assert_eq!(dom.asked, ["1", "^1"]);
        let only_dev: Vec<_> = packages[1..].iter().map(|one| one.only_dev).collect();
        assert_eq!(only_dev, [Some(true), Some(false)]);
    }

    #[test]
    fn a_catalog_and_another_name_are_looked_up() {
        let entries = [locked("lodash@3.10.1", &[]), locked("ms@2.1.3", &[])];
        let importers = [importer(
            "",
            vec![
                wish("old", "npm:lodash@^3", "lodash@3.10.1", false),
                wish("ms", "^2.1.0", "2.1.3", false),
                wish("till", "workspace:*", "link:till", false),
            ],
        )];
        let peer = |name: &str| Ask {
            peer: true,
            ..ask(name, "*", false)
        };
        let asks = vec![
            ask("old", "npm:lodash@^3", false),
            ask("ms", "catalog:", false),
            ask("till", "catalog:", false),
            ask("new", "^1", true),
            peer("new"),
        ];
        let packages = list(&entries, &importers, &[manifest("", asks)]).sorted(&Budget::default());
        assert_eq!(packages.len(), 3);
        assert_eq!(one(&packages, "lodash").aliases, ["old"]);
        assert_eq!(one(&packages, "ms").asked, ["^2.1.0"]);
        let new = one(&packages, "new");
        assert_eq!((new.version.as_deref(), new.only_dev), (None, Some(true)));
    }

    #[test]
    fn the_name_of_a_folder_is_looked_up_once() {
        // Once for each wish would be to read 20 GB, three times over.
        let folder = "x".repeat(1_000_000);
        let names: Vec<String> = (0..20_000).map(|at| format!("p{at}")).collect();
        let wishes = names.iter().map(|name| wish(name, "1", "1.0.0", false));
        let importers = [importer(&folder, wishes.collect())];
        let asks = names.iter().map(|name| ask(name, "1", false));
        let manifests = [manifest(&folder, asks.collect())];
        let entries = [locked("p7@1.0.0", &[])];
        let packages = list(&entries, &importers, &manifests).sorted(&Budget::default());
        assert_eq!(packages.len(), 20_000);
        assert_eq!(one(&packages, "p7").version.as_deref(), Some("1.0.0"));
    }

    #[test]
    fn a_part_without_a_manifest_still_says_what_it_wants() {
        let entries = [locked("ms@2.1.3", &[])];
        let importers = [importer("sub", vec![wish("ms", "2", "2.1.3", true)])];
        let packages =
            list(&entries, &importers, &[manifest("", Vec::new())]).sorted(&Budget::default());
        let ms = one(&packages, "ms");
        assert_eq!((ms.direct, ms.only_dev), (true, Some(true)));
        assert_eq!(ms.asked, ["2"]);
    }

    #[test]
    fn copies_of_the_project_and_pnpm_itself_are_not_counted() {
        let mut copy = locked("till@file:till(ms@2.1.3)", &[("ms", "2.1.3")]);
        copy.about = Arc::new(About {
            folder: Some("till".into()),
            ..About::default()
        });
        let aside = |key: &str| Locked {
            aside: true,
            ..locked(key, &[])
        };
        let entries = [
            copy,
            locked("ms@2.1.3", &[]),
            aside("pnpm@12.30.1"),
            aside("shared-settings@1.0.0"),
        ];
        let settings = Wish {
            in_settings: true,
            ..wish("shared-settings", "1.0.0", "1.0.0", false)
        };
        let copied = wish("till", "workspace:*", "file:till(ms@2.1.3)", false);
        let importers = [
            importer("", vec![copied, settings]),
            importer("till", Vec::new()),
        ];
        let asks = vec![ask("till", "workspace:*", false)];
        let list = list(&entries, &importers, &[manifest("", asks)]);
        assert_eq!(list.own, 1);
        let packages = list.sorted(&Budget::default());
        assert_eq!(packages.len(), 2);
        // What the copy needs is needed by the project.
        assert_eq!(one(&packages, "ms").only_dev, Some(false));
        let shared = one(&packages, "shared-settings");
        assert_eq!((shared.direct, shared.only_dev), (true, None));
    }
}
