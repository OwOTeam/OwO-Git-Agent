//! What belongs to what in a `package-lock.json`. Its entries are the places
//! where npm puts the packages, such as `node_modules/a/node_modules/b`.

use std::collections::HashMap;
use std::iter::once;

use super::files::around;
use super::package_json::Manifest;
use super::{Ask, List, Origin, Package, Systems};

const FOLDER: &str = "node_modules/";

/// One entry of the lock file.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Locked {
    /// Relative to the lock file.
    pub place: String,
    /// Only there if the place has another name.
    pub name: Option<String>,
    pub version: Option<String>,
    pub licence: Option<String>,
    /// Leads to a part of the project.
    pub link: bool,
    pub dev: bool,
    pub script: bool,
    pub origin: Option<Origin>,
    pub systems: Systems,
}

/// Everything that is locked, and what only a manifest names.
pub fn list(locked: Vec<Locked>, manifests: &[Manifest]) -> List {
    let mut list = List::default();
    let mut asked: HashMap<usize, Vec<&Ask>> = HashMap::new();
    let places = places(&locked);
    for manifest in manifests {
        // Node looks beside the part of the project, then folder by folder
        // further up. Which folders have packages is the same for every wish.
        let folders = once(manifest.folder.as_str()).chain(around(&manifest.folder));
        let folders: Vec<_> = folders.filter_map(|folder| places.get(folder)).collect();
        for ask in &manifest.asks {
            let found = folders.iter().find_map(|names| names.get(&*ask.key));
            match found {
                Some(at) => asked.entry(*at).or_default().push(ask),
                None => list.add_unlocked(ask),
            }
        }
    }
    for (at, one) in locked.iter().enumerate() {
        // The first entry is the project itself. A link leads to an entry that
        // is counted on its own.
        if one.place.is_empty() || one.link {
            continue;
        }
        let Some((_, name)) = one.place.rsplit_once(FOLDER) else {
            list.own += 1;
            continue;
        };
        let name = one.name.as_deref().unwrap_or(name);
        let mut package = Package::named(name, one.version.as_deref());
        package.licence.clone_from(&one.licence);
        package.only_dev = Some(one.dev);
        package.script = Some(one.script);
        package.origin = one.origin;
        package.systems = one.systems.clone();
        package.asked_by(asked.get(&at).map_or(&[], Vec::as_slice));
        list.add(package);
    }
    list
}

/// Folder by folder, the names of the packages in its `node_modules` with the
/// number of the entry.
fn places(locked: &[Locked]) -> HashMap<&str, HashMap<&str, usize>> {
    let mut places: HashMap<&str, HashMap<&str, usize>> = HashMap::new();
    for (at, one) in locked.iter().enumerate() {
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
    use super::super::tests::quickly;
    use super::*;

    fn locked(place: &str, version: &str) -> Locked {
        Locked {
            place: place.to_owned(),
            version: Some(version.to_owned()),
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
        let packages = list.sorted();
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
        let packages = list(entries, &[]).sorted();
        assert_eq!(packages.len(), 3);
        assert_eq!(one(&packages, "ms", "2.0.0").only_dev, Some(false));
        let versions: Vec<_> = packages[1..]
            .iter()
            .map(|one| one.version.clone().unwrap())
            .collect();
        assert_eq!(versions, ["2.0.0", "2.1.0"]);
    }

    #[test]
    fn a_part_that_is_very_deep_is_not_slow() {
        // Looking for each of the names in each of the folders would mean
        // forty million paths with up to four thousand letters.
        let folder = vec!["a"; 2000].join("/");
        let asks = (0..20_000).map(|at| ask(&format!("p{at}"), "1", false));
        let manifests = [manifest(&folder, asks.collect())];
        let entries = vec![locked("node_modules/p7", "1.0.0")];
        let packages = quickly(|| list(entries, &manifests)).sorted();
        assert_eq!(packages.len(), 20_001);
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
        let packages = list(entries, &[manifest("", asks)]).sorted();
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
        let packages = list(Vec::new(), &[manifest("", asks), twice]).sorted();
        assert_eq!(packages.len(), 1);
        let react = one(&packages, "react", "");
        assert_eq!(
            (react.direct, react.only_dev, react.script),
            (true, Some(false), None)
        );
        assert_eq!(react.asked, ["^19", "^18"]);
    }
}
