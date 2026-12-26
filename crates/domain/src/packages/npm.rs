//! What belongs to what in a `package-lock.json`. Its entries are the places
//! where npm puts the packages, such as `node_modules/a/node_modules/b`.

use std::collections::HashMap;
use std::iter::once;
use std::sync::Arc;

use super::files::around;
use super::package_json::Manifest;
use super::version::{Version, fits_npm, none_fits};
use super::{Ask, Budget, List, Origin, Package, Systems, Text};

const FOLDER: &str = "node_modules/";

/// One entry of the lock file.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Locked {
    /// Relative to the lock file.
    pub place: Text,
    /// Only there if the place has another name.
    pub name: Option<Text>,
    pub version: Option<Text>,
    pub licence: Option<Text>,
    /// Leads to a part of the project.
    pub link: bool,
    pub dev: bool,
    pub script: bool,
    pub origin: Option<Origin>,
    pub systems: Arc<Systems>,
}

/// Everything that is locked, and what only a manifest names.
pub fn list(locked: &[Locked], manifests: &[Manifest], budget: &Budget) -> List {
    let mut list = List::default();
    let mut asked: HashMap<usize, Vec<&Ask>> = HashMap::new();
    let places = places(locked, budget);
    for manifest in budget.each(manifests) {
        // Node looks beside the part of the project, then folder by folder
        // further up. Which folders have packages is the same for every wish.
        let folders = once(manifest.folder.as_str()).chain(around(&manifest.folder));
        let folders: Vec<_> = folders.filter_map(|folder| places.get(folder)).collect();
        for ask in budget.each(&manifest.asks) {
            let found = budget
                .each(&folders)
                .find_map(|names| names.get(ask.key.as_str()));
            match found {
                Some(at) => asked.entry(*at).or_default().push(ask),
                // Perhaps it is there, but nobody looked any further.
                None if budget.is_over() => break,
                None => list.add_unlocked(ask),
            }
        }
    }
    for (at, one) in budget.each(locked.iter().enumerate()) {
        // The first entry is the project itself. A link leads to an entry that
        // is counted on its own.
        if one.place.is_empty() || one.link {
            continue;
        }
        let Some((_, name)) = one.place.rsplit_once(FOLDER) else {
            list.own += 1;
            continue;
        };
        let name = one.name.clone().unwrap_or_else(|| budget.text(name));
        let mut package = Package::named(&name, one.version.as_ref());
        package.licence.clone_from(&one.licence);
        package.only_dev = Some(one.dev);
        package.script = Some(one.script);
        package.origin = one.origin;
        package.systems = Arc::clone(&one.systems);
        if let Some(asks) = asked.remove(&at) {
            let version = one.version.as_deref().and_then(Version::parse);
            package.probable = none_fits(&asks, version.as_ref(), fits_npm, budget);
            package.asked_by(budget.each(asks));
        }
        list.add(package);
    }
    list
}

/// Folder by folder, the names of the packages in its `node_modules` with the
/// number of the entry.
fn places<'a>(locked: &'a [Locked], budget: &Budget) -> HashMap<&'a str, HashMap<&'a str, usize>> {
    let mut places: HashMap<&str, HashMap<&str, usize>> = HashMap::new();
    for (at, one) in budget.each(locked.iter().enumerate()) {
        budget.spend(one.place.len());
        if let Some((folder, name)) = one.place.rsplit_once(FOLDER) {
            let folder = folder.strip_suffix('/').unwrap_or(folder);
            places.entry(folder).or_default().insert(name, at);
        }
    }
    places
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::super::package_json::ask;
    use super::*;

    fn list(locked: Vec<Locked>, manifests: &[Manifest]) -> List {
        super::list(&locked, manifests, &Budget::default())
    }

    fn locked(place: &str, version: &str) -> Locked {
        Locked {
            place: place.into(),
            version: Some(version.into()),
            origin: Some(Origin::Registry),
            ..Locked::default()
        }
    }

    fn manifest(folder: &str, asks: Vec<Ask>) -> Manifest {
        Manifest {
            folder: folder.to_owned(),
            name: None,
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
    fn every_part_of_the_project_sees_the_nearest_package() {
        let entries = vec![
            locked("", "1.0.0"),
            locked("node_modules/chalk", "5.0.0"),
            locked("node_modules/color", "4.0.0"),
            locked("packages/cli", "1.0.0"),
            locked("packages/cli/node_modules/chalk", "4.0.0"),
            Locked {
                link: true,
                ..locked("node_modules/cli", "1.0.0")
            },
        ];
        let list = list(
            entries,
            &[
                manifest("", vec![ask("cli", "*", false)]),
                manifest(
                    "packages/cli",
                    vec![ask("chalk", "^4", false), ask("color", "^4", false)],
                ),
            ],
        );
        assert_eq!(list.own, 1);
        let packages = list.sorted(&Budget::default());
        assert_eq!(packages.len(), 3);
        assert!(one(&packages, "chalk", "4.0.0").direct);
        assert!(one(&packages, "color", "4.0.0").direct);
        assert!(!one(&packages, "chalk", "5.0.0").direct);
        // The ones the project asks for come first.
        assert_eq!(packages[2].version.as_deref(), Some("5.0.0"));
    }

    #[test]
    fn the_same_version_in_two_places_is_one_package() {
        let dev = Locked {
            dev: true,
            ..locked("node_modules/a/node_modules/ms", "2.0.0")
        };
        let entries = vec![
            locked("node_modules/a", "1.0.0"),
            dev,
            locked("node_modules/b/node_modules/ms", "2.0.0"),
            locked("node_modules/ms", "2.1.0"),
        ];
        let packages = list(entries, &[]).sorted(&Budget::default());
        assert_eq!(packages.len(), 3);
        assert_eq!(one(&packages, "ms", "2.0.0").only_dev, Some(false));
        let versions: Vec<_> = packages[1..]
            .iter()
            .map(|one| one.version.clone().unwrap())
            .collect();
        assert_eq!(versions, ["2.0.0", "2.1.0"]);
    }

    #[test]
    fn a_part_that_is_very_deep_takes_few_steps() {
        // Looking for each of the names in each of the folders would mean
        // forty million paths with up to four thousand letters.
        let folder = vec!["a"; 2000].join("/");
        let asks = (0..20_000).map(|at| ask(&format!("p{at}"), "1", false));
        let manifests = [manifest(&folder, asks.collect())];
        let entries = vec![locked("node_modules/p7", "1.0.0")];
        let budget = Budget::default();
        let packages = super::list(&entries, &manifests, &budget).sorted(&budget);
        assert_eq!(packages.len(), 20_001);
        assert!(budget.spent() < 1_000_000, "{}", budget.spent());
    }

    #[test]
    fn keeps_both_names_of_a_renamed_package() {
        let renamed = Locked {
            name: Some("lodash".into()),
            ..locked("node_modules/old", "3.10.1")
        };
        let asks = vec![
            ask("old", "npm:lodash@^3", false),
            ask("lodash", "^4", true),
        ];
        let entries = vec![renamed, locked("node_modules/lodash", "4.18.1")];
        let packages = list(entries, &[manifest("", asks)]).sorted(&Budget::default());
        let old = one(&packages, "lodash", "3.10.1");
        assert_eq!(
            (&old.aliases[..], &old.asked[..]),
            (&["old".into()][..], &["^3".into()][..])
        );
        assert!(one(&packages, "lodash", "4.18.1").aliases.is_empty());
    }

    #[test]
    fn says_what_no_lock_file_knows() {
        let asks = vec![
            ask("react", "^19", false),
            ask("shared", "workspace:*", false),
        ];
        let twice = manifest("app", vec![ask("react", "^18", true)]);
        let packages = list(Vec::new(), &[manifest("", asks), twice]).sorted(&Budget::default());
        assert_eq!(packages.len(), 1);
        let react = one(&packages, "react", "");
        assert_eq!(
            (react.direct, react.only_dev, react.script),
            (true, Some(false), None)
        );
        assert_eq!(react.asked, ["^19", "^18"]);
    }

    #[test]
    fn a_version_that_does_not_fit_is_only_likely() {
        let entries = vec![
            locked("node_modules/a", "1.4.0"),
            locked("node_modules/b", "1.4.0"),
            locked("node_modules/c", "1.4.0"),
            locked("node_modules/d", "1.4.0"),
        ];
        let replaced = Ask {
            replaced: true,
            ..ask("c", "^2", false)
        };
        let asks = vec![
            ask("a", "^1.2 || ^2", false),
            ask("b", "^2", false),
            replaced,
            ask("d", "latest", false),
        ];
        let manifest = Manifest {
            asks,
            ..Manifest::default()
        };
        let packages = list(entries, &[manifest]).sorted(&Budget::default());
        let probable: Vec<bool> = packages.iter().map(|one| one.probable).collect();
        assert_eq!(probable, [false, true, false, false]);
    }
}
