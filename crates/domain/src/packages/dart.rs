//! What a `pubspec.lock` says. It knows why every package is there, but not
//! who brought it along.

use std::collections::{HashMap, HashSet};

use super::{Ask, Budget, List, Origin, Package, Text};

/// Why a package is there, in the words of the lock file.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Reason {
    /// `direct main`
    Main,
    /// `direct dev`
    Dev,
    /// `direct overridden`: the project only says which one is to be taken.
    Overridden,
    /// `transitive`
    Brought,
}

impl Reason {
    pub fn parse(text: &str) -> Option<Reason> {
        Some(match text {
            "direct main" => Reason::Main,
            "direct dev" => Reason::Dev,
            "direct overridden" => Reason::Overridden,
            "transitive" => Reason::Brought,
            _ => return None,
        })
    }
}

/// One entry of the lock file.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Locked {
    pub name: Text,
    pub version: Option<Text>,
    pub reason: Option<Reason>,
    pub origin: Option<Origin>,
    /// Code of the project itself, or of another folder on this computer.
    pub own: bool,
}

/// What one part of the project asks for.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Manifest {
    pub name: Option<Text>,
    pub asks: Vec<Ask>,
}

/// What shares one lock file.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Parts {
    /// One package, and its manifest is beside the lock file.
    One,
    /// A workspace. `complete` says that all manifests of it were read.
    Workspace { complete: bool },
}

/// Everything that is locked, and what only a manifest names.
///
/// In a workspace, pub writes down only why the manifest beside the lock file
/// asks for something: `http` counts as brought along if only an inner part
/// uses it. So there, all manifests together have to tell. See `SolveResult` in
/// <https://github.com/dart-lang/pub/blob/master/lib/src/solver/result.dart>.
pub fn list(locked: &[Locked], manifests: &[Manifest], parts: Parts, budget: &Budget) -> List {
    let names: HashSet<&str> = manifests
        .iter()
        .filter_map(|one| one.name.as_deref())
        .collect();
    let known: HashSet<&str> = budget.each(locked).map(|one| one.name.as_str()).collect();
    let mut list = List {
        own: manifests.len().saturating_sub(1),
        ..List::default()
    };
    let mut asked: HashMap<&str, Vec<&Ask>> = HashMap::new();
    // Something that is not only for development and could bring others along.
    let mut has_use = false;
    for ask in budget.each(manifests.iter().flat_map(|manifest| &manifest.asks)) {
        has_use |= !ask.dev && !names.contains(ask.name());
        if known.contains(ask.name()) {
            asked.entry(ask.name()).or_default().push(ask);
        } else if !names.contains(ask.name()) {
            list.add_unlocked(ask);
        }
    }
    let has = |reason| locked.iter().any(|one| one.reason == Some(reason));
    // Nobody notes who brought a package along. That matters only if there are
    // several who could have done it.
    let brought_for_dev = match (has(Reason::Main), has(Reason::Dev), has(Reason::Overridden)) {
        (true, false, false) => Some(false),
        (false, true, false) => Some(true),
        _ => None,
    };
    for one in budget.each(locked) {
        if one.own {
            list.own += usize::from(!names.contains(one.name.as_str()));
            continue;
        }
        let mut package = Package::named(&one.name, one.version.as_ref());
        package.origin = one.origin;
        let asks = asked.remove(one.name.as_str()).unwrap_or_default();
        package.asked_by(budget.each(asks.iter().copied()));
        package.direct |= matches!(one.reason, Some(Reason::Main | Reason::Dev));
        package.pinned = one.reason == Some(Reason::Overridden);
        package.only_dev = match (parts, one.reason) {
            (_, Some(Reason::Main)) => Some(false),
            (Parts::One, Some(Reason::Dev)) => Some(true),
            (Parts::One, Some(Reason::Brought)) => brought_for_dev,
            (Parts::One, _) => None,
            // One use that is not for development is enough.
            _ if asks.iter().any(|ask| !ask.dev) => Some(false),
            // For pub it came along, so something else could have brought it.
            (_, Some(Reason::Brought)) if has_use => None,
            (Parts::Workspace { complete }, _) => (complete && !asks.is_empty()).then_some(true),
        };
        list.add(package);
    }
    list
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;

    fn list(locked: &[Locked], manifests: &[Manifest], parts: Parts) -> List {
        super::list(locked, manifests, parts, &Budget::default())
    }

    fn locked(name: &str, reason: Reason) -> Locked {
        Locked {
            name: name.into(),
            version: Some("1.0.0".into()),
            reason: Some(reason),
            origin: Some(Origin::Registry),
            own: false,
        }
    }

    fn ask(name: &str, wanted: &str, dev: bool) -> Ask {
        Ask {
            key: name.into(),
            wanted: Some(wanted.into()),
            dev,
            ..Ask::default()
        }
    }

    fn only_dev(locked: &[Locked], name: &str) -> Option<bool> {
        let packages = list(locked, &[], Parts::One).sorted(&Budget::default());
        packages
            .iter()
            .find(|one| one.name == name)
            .unwrap()
            .only_dev
    }

    #[test]
    fn reads_why_a_package_is_there() {
        for text in [
            "direct main",
            "direct dev",
            "direct overridden",
            "transitive",
        ] {
            assert!(Reason::parse(text).is_some(), "{text}");
        }
        assert_eq!(Reason::parse("direct"), None);
    }

    #[test]
    fn says_what_is_for_development_only_if_that_is_certain() {
        let (http, lints, meta) = (
            locked("http", Reason::Main),
            locked("lints", Reason::Dev),
            locked("meta", Reason::Brought),
        );
        let both = [http.clone(), lints.clone(), meta.clone()];
        assert_eq!(only_dev(&both, "http"), Some(false));
        assert_eq!(only_dev(&both, "lints"), Some(true));
        assert_eq!(only_dev(&both, "meta"), None);
        assert_eq!(only_dev(&[http, meta.clone()], "meta"), Some(false));
        assert_eq!(only_dev(&[lints.clone(), meta.clone()], "meta"), Some(true));
        let pinned = locked("path", Reason::Overridden);
        assert_eq!(only_dev(&[lints, meta, pinned.clone()], "meta"), None);
        // Nobody says that the project uses it.
        let pinned = &list(&[pinned], &[], Parts::One).sorted(&Budget::default())[0];
        assert_eq!(
            (pinned.direct, pinned.pinned, pinned.only_dev),
            (false, true, None)
        );
    }

    #[test]
    fn the_parts_of_a_workspace_are_the_projects_own() {
        let shop = Manifest {
            name: Some("shop".into()),
            asks: vec![ask("till", "^1.0.0", false), ask("http", "^1.2.0", false)],
        };
        let till = Manifest {
            name: Some("till".into()),
            asks: vec![ask("http", "^1.0.0", false), ask("new", "any", true)],
        };
        let folder = Locked {
            own: true,
            ..locked("beside", Reason::Main)
        };
        let entries = [locked("http", Reason::Main), folder];
        let parts = Parts::Workspace { complete: true };
        let list = list(&entries, &[shop, till], parts);
        assert_eq!(list.own, 2);
        let packages = list.sorted(&Budget::default());
        let names: Vec<_> = packages.iter().map(|one| one.name.as_str()).collect();
        assert_eq!(names, ["http", "new"]);
        assert_eq!(packages[0].asked, ["^1.2.0", "^1.0.0"]);
        assert_eq!(
            (packages[1].version.as_deref(), packages[1].only_dev),
            (None, Some(true))
        );
    }
    #[test]
    fn all_manifests_of_a_workspace_say_what_is_for_development() {
        // Only `melos` is in the manifest beside the lock file.
        let entries = [
            locked("melos", Reason::Dev),
            locked("http", Reason::Brought),
            locked("http_parser", Reason::Brought),
            locked("test", Reason::Brought),
            locked("meta", Reason::Overridden),
        ];
        let part = |name: &str, asks| Manifest {
            name: Some(name.into()),
            asks,
        };
        let manifests = [
            part("shop", vec![ask("melos", "^7", true)]),
            part(
                "app",
                vec![ask("http", "^1", false), ask("test", "^1", true)],
            ),
            part(
                "till",
                vec![ask("http", "^1", true), ask("meta", "^1", false)],
            ),
        ];
        let told = |complete: bool| {
            let packages = list(&entries, &manifests, Parts::Workspace { complete })
                .sorted(&Budget::default());
            let told = packages.into_iter();
            told.map(|one| (one.name.to_string(), one.direct, one.only_dev))
                .collect::<Vec<_>>()
        };
        let line = |name: &str, direct, only_dev| (name.to_owned(), direct, only_dev);
        assert_eq!(
            told(true),
            [
                line("http", true, Some(false)),
                line("melos", true, Some(true)),
                line("meta", true, Some(false)),
                // `http` could have brought it along as well.
                line("test", true, None),
                line("http_parser", false, None),
            ]
        );
        // The manifest that is missing could use them as well.
        let unknown = told(false).into_iter().filter(|one| one.2.is_none());
        let unknown: Vec<_> = unknown.map(|one| one.0).collect();
        assert_eq!(unknown, ["melos", "test", "http_parser"]);
        // Without `http` and `meta`, nothing in there is for the program.
        let tools = [
            part("shop", vec![ask("melos", "^7", true)]),
            part(
                "app",
                vec![ask("test", "^1", true), ask("till", "^1", false)],
            ),
            part("till", Vec::new()),
        ];
        let packages = list(&entries, &tools, Parts::Workspace { complete: true });
        let packages = packages.sorted(&Budget::default());
        let test = packages.iter().find(|one| one.name == "test").unwrap();
        assert_eq!(test.only_dev, Some(true));
    }
}
