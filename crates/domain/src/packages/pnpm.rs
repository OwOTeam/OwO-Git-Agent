//! What belongs to what in a `pnpm-lock.yaml`. For every part of the project it
//! names what was chosen for every wish, so nothing has to be searched for.

use std::collections::{HashMap, HashSet};

use super::graph::{Uses, reach};
use super::package_json::{Manifest, names, split};
use super::{Ask, List, Origin, Package, Systems};

/// One entry of the lock file.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Locked {
    /// Such as `react-dom@19.2.0(react@19.2.0)`: a package has several entries
    /// if it was put together with different others.
    pub key: String,
    pub name: String,
    pub version: Option<String>,
    pub origin: Option<Origin>,
    pub script: Option<bool>,
    pub systems: Systems,
    /// For the copy of a folder of the project, relative to the lock file.
    pub folder: Option<String>,
    /// Name and choice, as in `Wish`.
    pub needs: Vec<(String, String)>,
    /// Only noted for pnpm itself and its settings.
    pub aside: bool,
}

/// What one part of the project wants, and what it got.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Importer {
    /// Relative to the lock file, and empty right beside it.
    pub folder: String,
    pub wishes: Vec<Wish>,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Wish {
    pub ask: Ask,
    /// A version, the key of an entry, or `link:` with a folder.
    pub chosen: String,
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

/// Everything that is locked, and what only a manifest names.
pub fn list(locked: &[Locked], importers: &[Importer], manifests: &[Manifest]) -> List {
    let places = locked.iter().enumerate();
    let places: HashMap<&str, usize> = places.map(|(at, one)| (one.key.as_str(), at)).collect();
    let find = |name: &str, chosen: &str| {
        let key = format!("{name}@{chosen}");
        places
            .get(key.as_str())
            .or_else(|| places.get(chosen))
            .copied()
    };
    let mut list = List::default();
    let mut asked: HashMap<usize, Vec<&Ask>> = HashMap::new();
    let mut wishes: HashMap<(&str, &str), &Wish> = HashMap::new();
    let read: HashSet<&str> = manifests.iter().map(|one| one.folder.as_str()).collect();
    let (mut for_use, mut for_dev, mut in_settings) = (Vec::new(), Vec::new(), Vec::new());
    for importer in importers {
        for wish in &importer.wishes {
            let at = find(&wish.ask.key, &wish.chosen);
            if wish.in_settings {
                in_settings.extend(at);
            } else if wish.ask.dev {
                for_dev.extend(at);
            } else {
                for_use.extend(at);
            }
            // Otherwise the manifest says what is wanted now.
            if wish.in_settings || !read.contains(importer.folder.as_str()) {
                if let Some(at) = at {
                    asked.entry(at).or_default().push(&wish.ask);
                }
            } else {
                wishes.insert((&importer.folder, &wish.ask.key), wish);
            }
        }
    }
    let parts = names(manifests);
    for manifest in manifests {
        for ask in &manifest.asks {
            let wish = wishes.get(&(manifest.folder.as_str(), ask.key.as_str()));
            // A folder of the project has no entry.
            if wish.is_some_and(|wish| wish.chosen.starts_with("link:")) {
                continue;
            }
            match wish.and_then(|wish| Some((wish, find(&ask.key, &wish.chosen)?))) {
                Some((wish, at)) => {
                    // `catalog:` stands for what the lock file knows.
                    let ask = if ask.wanted.is_some() { ask } else { &wish.ask };
                    asked.entry(at).or_default().push(ask);
                }
                None if parts.contains(ask.name()) => {}
                None => list.add_unlocked(ask),
            }
        }
    }
    let needs = locked.iter().map(|one| {
        let needs = one.needs.iter();
        needs
            .filter_map(|(name, chosen)| find(name, chosen))
            .collect()
    });
    let needs: Vec<Vec<usize>> = needs.collect();
    // All parts of the project are in the lock file, so nothing is missing.
    let uses = Uses {
        for_use: reach(for_use, &needs),
        for_dev: reach(for_dev, &needs),
        complete: true,
    };
    let in_settings = reach(in_settings, &needs);
    let folders = importers.iter().map(|one| one.folder.as_str());
    let mut own: HashSet<&str> = folders.filter(|folder| !folder.is_empty()).collect();
    for (at, one) in locked.iter().enumerate() {
        if let Some(folder) = &one.folder {
            own.insert(folder);
            continue;
        }
        // pnpm notes itself as well, but it is no part of the project.
        if one.aside && !in_settings[at] {
            continue;
        }
        let mut package = Package::named(&one.name, one.version.as_deref());
        package.origin = one.origin;
        package.script = one.script;
        package.systems = one.systems.clone();
        package.only_dev = uses.only_dev(at);
        package.asked_by(asked.get(&at).map_or(&[], Vec::as_slice));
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

    fn locked(key: &str, needs: &[(&str, &str)]) -> Locked {
        let (name, version) = take_apart(key);
        let needs = needs.iter();
        Locked {
            key: key.to_owned(),
            name: name.to_owned(),
            version: version.map(str::to_owned),
            origin: Some(Origin::Registry),
            needs: needs
                .map(|(name, chosen)| ((*name).to_owned(), (*chosen).to_owned()))
                .collect(),
            ..Locked::default()
        }
    }

    fn wish(name: &str, wanted: &str, chosen: &str, dev: bool) -> Wish {
        Wish {
            ask: ask(name, wanted, dev),
            chosen: chosen.to_owned(),
            in_settings: false,
        }
    }

    fn importer(folder: &str, wishes: Vec<Wish>) -> Importer {
        Importer {
            folder: folder.to_owned(),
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
        let packages = list.sorted();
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
        let asks = vec![
            ask("old", "npm:lodash@^3", false),
            ask("ms", "catalog:", false),
            ask("till", "catalog:", false),
            ask("new", "^1", true),
        ];
        let packages = list(&entries, &importers, &[manifest("", asks)]).sorted();
        assert_eq!(packages.len(), 3);
        assert_eq!(one(&packages, "lodash").aliases, ["old"]);
        assert_eq!(one(&packages, "ms").asked, ["^2.1.0"]);
        let new = one(&packages, "new");
        assert_eq!((new.version.as_deref(), new.only_dev), (None, Some(true)));
    }

    #[test]
    fn a_part_without_a_manifest_still_says_what_it_wants() {
        let entries = [locked("ms@2.1.3", &[])];
        let importers = [importer("sub", vec![wish("ms", "2", "2.1.3", true)])];
        let packages = list(&entries, &importers, &[manifest("", Vec::new())]).sorted();
        let ms = one(&packages, "ms");
        assert_eq!((ms.direct, ms.only_dev), (true, Some(true)));
        assert_eq!(ms.asked, ["2"]);
    }

    #[test]
    fn copies_of_the_project_and_pnpm_itself_are_not_counted() {
        let copy = Locked {
            folder: Some("till".into()),
            ..locked("till@file:till(ms@2.1.3)", &[("ms", "2.1.3")])
        };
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
        let packages = list.sorted();
        assert_eq!(packages.len(), 2);
        // What the copy needs is needed by the project.
        assert_eq!(one(&packages, "ms").only_dev, Some(false));
        let shared = one(&packages, "shared-settings");
        assert_eq!((shared.direct, shared.only_dev), (true, None));
    }
}
