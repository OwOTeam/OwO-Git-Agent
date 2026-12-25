//! What belongs to what in a `package-lock.json`. Its entries are the places
//! where npm puts the packages, such as `node_modules/a/node_modules/b`.

use std::collections::HashMap;

use super::files::{folder_of, join};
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

/// What one part of the project asks for.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Manifest {
    /// Relative to the lock file, and empty right beside it.
    pub folder: String,
    pub asks: Vec<Ask>,
}

/// One line of a manifest.
pub fn ask(name: &str, wanted: &str, dev: bool) -> Ask {
    let mut ask = Ask {
        key: name.to_owned(),
        dev,
        ..Ask::default()
    };
    let mut wanted = wanted.trim();
    // `"old": "npm:lodash@^3"` is lodash, but the project calls it "old".
    if let Some(real) = wanted.strip_prefix("npm:") {
        // The first letter of `@scope/name` is no end of a name.
        let end = real
            .char_indices()
            .skip(1)
            .find(|(_, letter)| *letter == '@');
        let (package, version) = end.map_or((real, ""), |(at, _)| (&real[..at], &real[at + 1..]));
        ask.package = Some(package.to_owned());
        wanted = version;
    }
    let here = ["workspace:", "file:", "link:", "portal:", ".", "/", "~/"];
    ask.own = here.iter().any(|start| wanted.starts_with(start));
    // Everything with such a sign is an address or a folder.
    if !wanted.is_empty() && !wanted.contains([':', '/']) {
        ask.wanted = Some(wanted.to_owned());
    }
    ask
}

/// Where a package comes from, by the address in the lock file. Of the address
/// itself nothing is kept, as it could hold a password.
pub fn origin(address: &str) -> Option<Origin> {
    if address.starts_with("git") {
        return Some(Origin::Git);
    }
    if address.starts_with("file:") {
        return Some(Origin::File);
    }
    // Registries have it in the address of every package.
    address.contains("/-/").then_some(Origin::Registry)
}

/// Everything that is locked, and what only a manifest names.
pub fn list(locked: Vec<Locked>, manifests: &[Manifest]) -> List {
    let mut list = List::default();
    let mut asked: HashMap<usize, Vec<&Ask>> = HashMap::new();
    let places = locked.iter().enumerate();
    let places: HashMap<&str, usize> = places.map(|(at, one)| (one.place.as_str(), at)).collect();
    for manifest in manifests {
        for ask in &manifest.asks {
            match find(&places, &manifest.folder, &ask.key) {
                Some(at) => asked.entry(at).or_default().push(ask),
                None => list.add_unlocked(ask),
            }
        }
    }
    for (at, one) in locked.into_iter().enumerate() {
        // The first entry is the project itself. A link leads to an entry that
        // is counted on its own.
        if one.place.is_empty() || one.link {
            continue;
        }
        let Some((_, name)) = one.place.rsplit_once(FOLDER) else {
            list.own += 1;
            continue;
        };
        let mut package = Package {
            name: one.name.unwrap_or_else(|| name.to_owned()),
            version: one.version,
            licence: one.licence,
            direct: false,
            only_dev: Some(one.dev),
            script: Some(one.script),
            asked: Vec::new(),
            aliases: Vec::new(),
            origin: one.origin,
            systems: one.systems,
        };
        package.asked_by(asked.get(&at).map_or(&[], Vec::as_slice));
        list.add(package);
    }
    list
}

/// Looks for a package as Node does: beside the part of the project, then
/// folder by folder further up.
fn find(places: &HashMap<&str, usize>, folder: &str, name: &str) -> Option<usize> {
    let mut folder = folder;
    loop {
        let place = join(folder, &format!("{FOLDER}{name}"));
        if let Some(at) = places.get(place.as_str()) {
            return Some(*at);
        }
        if folder.is_empty() {
            return None;
        }
        folder = folder_of(folder);
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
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
    fn reads_what_a_manifest_can_ask_for() {
        let version = ask("react", "^19.0.0", true);
        assert_eq!(
            (version.name(), version.wanted.as_deref()),
            ("react", Some("^19.0.0"))
        );
        assert!(version.dev && !version.own);
        let renamed = ask("old", "npm:@scope/lodash@^3", false);
        assert_eq!(
            (renamed.key.as_str(), renamed.name()),
            ("old", "@scope/lodash")
        );
        assert_eq!(renamed.wanted.as_deref(), Some("^3"));
        assert_eq!(ask("old", "npm:lodash", false).wanted, None);
        for own in ["workspace:*", "file:../shared", "link:./x", "./x"] {
            let ask = ask("shared", own, false);
            assert_eq!((ask.own, ask.wanted), (true, None), "{own}");
        }
        // Whatever is in an address stays in the file.
        for address in [
            "git+https://me:secret@example.com/x.git",
            "ann/tool",
            "https://a.b/c.tgz",
        ] {
            let ask = ask("tool", address, false);
            assert_eq!((ask.own, ask.wanted), (false, None), "{address}");
        }
    }

    #[test]
    fn knows_where_packages_come_from() {
        let registry = "https://registry.npmjs.org/a/-/a-1.0.0.tgz";
        assert_eq!(origin(registry), Some(Origin::Registry));
        assert_eq!(
            origin("git+ssh://git@github.com/a/b.git#1f"),
            Some(Origin::Git)
        );
        assert_eq!(origin("file:a.tgz"), Some(Origin::File));
        assert_eq!(origin("https://example.com/a.tgz"), None);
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
