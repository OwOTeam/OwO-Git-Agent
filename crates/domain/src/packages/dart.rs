//! What a `pubspec.lock` says. It knows why every package is there, but not
//! who brought it along.

use std::collections::{HashMap, HashSet};

use super::{Ask, List, Origin, Package};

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
    pub name: String,
    pub version: Option<String>,
    pub reason: Option<Reason>,
    pub origin: Option<Origin>,
    /// Code of the project itself, or of another folder on this computer.
    pub own: bool,
}

/// What one part of the project asks for.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Manifest {
    pub name: Option<String>,
    pub asks: Vec<Ask>,
}

/// Everything that is locked, and what only a manifest names.
pub fn list(locked: &[Locked], manifests: &[Manifest]) -> List {
    let parts: HashSet<&str> = manifests
        .iter()
        .filter_map(|one| one.name.as_deref())
        .collect();
    let known: HashSet<&str> = locked.iter().map(|one| one.name.as_str()).collect();
    let mut list = List {
        own: manifests.len().saturating_sub(1),
        ..List::default()
    };
    let mut asked: HashMap<&str, Vec<&Ask>> = HashMap::new();
    for ask in manifests.iter().flat_map(|manifest| &manifest.asks) {
        if known.contains(ask.name()) {
            asked.entry(ask.name()).or_default().push(ask);
        } else if !parts.contains(ask.name()) {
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
    for one in locked {
        if one.own {
            list.own += usize::from(!parts.contains(one.name.as_str()));
            continue;
        }
        let mut package = Package::named(&one.name, one.version.as_deref());
        package.origin = one.origin;
        package.asked_by(asked.get(one.name.as_str()).map_or(&[], Vec::as_slice));
        package.direct |= one.reason.is_some_and(|reason| reason != Reason::Brought);
        package.only_dev = match one.reason {
            Some(Reason::Main) => Some(false),
            Some(Reason::Dev) => Some(true),
            Some(Reason::Brought) => brought_for_dev,
            Some(Reason::Overridden) | None => None,
        };
        list.add(package);
    }
    list
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;

    fn locked(name: &str, reason: Reason) -> Locked {
        Locked {
            name: name.to_owned(),
            version: Some("1.0.0".into()),
            reason: Some(reason),
            origin: Some(Origin::Registry),
            own: false,
        }
    }

    fn ask(name: &str, wanted: &str, dev: bool) -> Ask {
        Ask {
            key: name.to_owned(),
            wanted: Some(wanted.to_owned()),
            dev,
            ..Ask::default()
        }
    }

    fn only_dev(locked: &[Locked], name: &str) -> Option<bool> {
        let packages = list(locked, &[]).sorted();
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
        let packages = list(&[pinned], &[]).sorted();
        assert_eq!((packages[0].direct, packages[0].only_dev), (true, None));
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
        let list = list(&[locked("http", Reason::Main), folder], &[shop, till]);
        assert_eq!(list.own, 2);
        let packages = list.sorted();
        let names: Vec<_> = packages.iter().map(|one| one.name.as_str()).collect();
        assert_eq!(names, ["http", "new"]);
        assert_eq!(packages[0].asked, ["^1.2.0", "^1.0.0"]);
        assert_eq!(
            (packages[1].version.as_deref(), packages[1].only_dev),
            (None, Some(true))
        );
    }
}
