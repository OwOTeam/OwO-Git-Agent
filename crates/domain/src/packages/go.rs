//! Which modules a `go.mod` asks for. Go has no lock file: the version in
//! `go.mod` is the lowest one that will do, and the highest of all these wins.
//! See <https://go.dev/ref/mod>.

use std::collections::{BTreeMap, HashMap, HashSet};
use std::iter::successors;

use super::files::folder_of;
use super::version::Version;
use super::{Ask, Budget, List, MOST_ASKED, Package, Text};

/// Folders of a tool that are looked at. Real paths have fewer than ten.
const DEEPEST_TOOL: usize = 30;
/// Since then, `go.mod` names everything that is needed.
const COMPLETE_SINCE: (u32, u32) = (1, 17);
/// Without the line `go`, Go takes this for granted.
const UNSAID: (u32, u32) = (1, 16);

/// One `go.mod`.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Module {
    pub path: Option<Text>,
    /// From the line `go 1.26.0`, without the last number.
    pub go: Option<(u32, u32)>,
    pub requires: Vec<Require>,
    pub replaces: Vec<Replace>,
    /// Programs that the project wants for its own work.
    pub tools: Vec<Text>,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Require {
    pub path: Text,
    pub version: Text,
    /// Has the remark `// indirect`: no code of the project uses it itself.
    pub indirect: bool,
}

/// `path version => with`: other code than usual.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Replace {
    pub path: Text,
    /// `None` for all versions.
    pub version: Option<Text>,
    pub with: With,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum With {
    /// On this computer.
    Folder,
    Module {
        path: Text,
        version: Text,
    },
}

/// `1.21.3` or `1.22rc1`, as far as it matters here.
pub fn release(text: &str) -> Option<(u32, u32)> {
    let mut numbers = text.split('.').map(|part| {
        let end = part.find(|letter: char| !letter.is_ascii_digit());
        part[..end.unwrap_or(part.len())].parse().ok()
    });
    Some((numbers.next()??, numbers.next().flatten().unwrap_or(0)))
}

/// Whether modules may be missing in an old `go.mod`. `summed` are the ones
/// whose code was checked according to `go.sum`, or `None` without this file.
pub fn is_partial(module: &Module, summed: Option<&HashSet<Text>>) -> bool {
    if module.go.unwrap_or(UNSAID) >= COMPLETE_SINCE || module.requires.is_empty() {
        return false;
    }
    let mut named: HashSet<&str> = module
        .requires
        .iter()
        .map(|one| one.path.as_str())
        .collect();
    for replace in &module.replaces {
        if let With::Module { path, .. } = &replace.with {
            named.insert(path);
        }
    }
    summed.is_none_or(|summed| summed.iter().any(|path| !named.contains(path.as_str())))
}

/// All modules that are used together: one alone, or the ones of a workspace
/// with what its `go.work` replaces.
pub fn list(modules: &[Module], replaces: &[Replace], budget: &Budget) -> List {
    let own: HashSet<&str> = modules
        .iter()
        .filter_map(|one| one.path.as_deref())
        .collect();
    let mut chosen: BTreeMap<&str, Chosen> = BTreeMap::new();
    for require in budget.each(modules.iter().flat_map(|module| &module.requires)) {
        if own.contains(require.path.as_str()) {
            continue;
        }
        let known = parse(&require.version);
        let one = chosen.entry(&require.path).or_insert_with(|| Chosen {
            version: &require.version,
            known: known.clone(),
            direct: false,
            asked: Vec::new(),
        });
        if known > one.known {
            one.version = &require.version;
            one.known = known;
        }
        if !require.indirect {
            one.direct = true;
            // One more than is shown, as the version in use is left out.
            let version = &require.version;
            if one.asked.len() <= MOST_ASKED && !one.asked.contains(&version) {
                one.asked.push(version);
            }
        }
    }
    // Go marks the module of a tool as indirect, as no code uses it.
    for tool in budget.each(modules.iter().flat_map(|module| &module.tools)) {
        let folders = successors(Some(tool.as_str()), |path| {
            Some(folder_of(path)).filter(|path| !path.is_empty())
        });
        for path in budget.each(folders).take(DEEPEST_TOOL) {
            if let Some(one) = chosen.get_mut(path) {
                one.direct = true;
                break;
            }
        }
    }
    let modules_replace = modules.iter().flat_map(|module| &module.replaces);
    let book = Replaced {
        of_all: collect(budget.each(replaces)),
        of_one: collect(budget.each(modules_replace)),
    };
    let mut list = List {
        own: if modules.len() > 1 { modules.len() } else { 0 },
        ..List::default()
    };
    for (path, one) in budget.each(chosen) {
        let path = &Text::from(path);
        let (name, version) = match book.find(path, one.version) {
            Some(With::Folder) => {
                list.own += 1;
                continue;
            }
            Some(With::Module { path, version }) => (path, version),
            None => (path, one.version),
        };
        let mut package = Package::named(name, Some(version));
        // Neither downloading nor building runs code of a module. That is a
        // promise of Go: <https://go.dev/blog/supply-chain>.
        package.script = Some(false);
        if one.direct {
            // The same version again would tell nothing new.
            let lower = one.asked.into_iter().filter(|asked| *asked != version);
            let plain = Ask {
                key: path.clone(),
                package: Some(name.clone()),
                ..Ask::default()
            };
            let mut asks: Vec<Ask> = lower
                .map(|asked| Ask {
                    wanted: Some(asked.clone()),
                    ..plain.clone()
                })
                .collect();
            if asks.is_empty() {
                asks.push(plain);
            }
            package.asked_by(&asks);
        }
        list.add(package);
    }
    list
}

struct Chosen<'a> {
    version: &'a Text,
    known: Option<Version>,
    direct: bool,
    /// Without repeats, and only as many as can be shown.
    asked: Vec<&'a Text>,
}

fn parse(version: &str) -> Option<Version> {
    Version::parse(version.strip_prefix('v')?)
}

type Lines<'a> = HashMap<(&'a str, Option<&'a str>), &'a With>;

/// What is replaced in the workspace comes before what a module says.
struct Replaced<'a> {
    of_all: Lines<'a>,
    of_one: Lines<'a>,
}

impl<'a> Replaced<'a> {
    fn find(&self, path: &str, version: &str) -> Option<&'a With> {
        [&self.of_all, &self.of_one].into_iter().find_map(|lines| {
            let exact = lines.get(&(path, Some(version)));
            exact.or_else(|| lines.get(&(path, None))).copied()
        })
    }
}

fn collect<'a>(replaces: impl Iterator<Item = &'a Replace>) -> Lines<'a> {
    let lines = replaces.map(|one| ((one.path.as_str(), one.version.as_deref()), &one.with));
    lines.collect()
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;

    fn list(modules: &[Module], replaces: &[Replace]) -> List {
        super::list(modules, replaces, &Budget::default())
    }

    fn require(path: &str, version: &str, indirect: bool) -> Require {
        Require {
            path: path.into(),
            version: version.into(),
            indirect,
        }
    }

    fn module(path: &str, requires: Vec<Require>) -> Module {
        Module {
            path: Some(path.into()),
            go: Some((1, 26)),
            requires,
            ..Module::default()
        }
    }

    fn replace(path: &str, version: Option<&str>, with: Option<(&str, &str)>) -> Replace {
        Replace {
            path: path.into(),
            version: version.map(Text::from),
            with: match with {
                Some((path, version)) => With::Module {
                    path: path.into(),
                    version: version.into(),
                },
                None => With::Folder,
            },
        }
    }

    fn one<'a>(packages: &'a [Package], name: &str) -> &'a Package {
        packages.iter().find(|one| one.name == name).unwrap()
    }

    #[test]
    fn reads_the_release_of_go() {
        assert_eq!(release("1.21.3"), Some((1, 21)));
        assert_eq!(release("1.22rc1"), Some((1, 22)));
        assert_eq!(release("2"), Some((2, 0)));
        assert_eq!(release("next"), None);
    }

    #[test]
    fn a_remark_says_what_came_along() {
        let mut shop = module(
            "example.com/shop",
            vec![
                require("github.com/spf13/cobra", "v1.10.2", false),
                require("github.com/spf13/pflag", "v1.0.10", true),
                require("golang.org/x/tools", "v0.40.0", true),
            ],
        );
        shop.tools = vec!["golang.org/x/tools/cmd/stringer".into(), "other".into()];
        let packages = list(&[shop], &[]).sorted(&Budget::default());
        let direct: Vec<_> = packages.iter().map(|one| one.direct).collect();
        assert_eq!(direct, [true, true, false]);
        let cobra = one(&packages, "github.com/spf13/cobra");
        assert_eq!(cobra.version.as_deref(), Some("v1.10.2"));
        assert!(cobra.asked.is_empty() && cobra.aliases.is_empty());
        // Nothing tells what only the tests need.
        assert!(packages.iter().all(|one| one.only_dev.is_none()));
        assert!(packages.iter().all(|one| one.script == Some(false)));
        assert!(one(&packages, "golang.org/x/tools").direct);
    }

    #[test]
    fn the_highest_version_of_a_workspace_is_used() {
        let shop = module(
            "example.com/shop",
            vec![
                require("golang.org/x/text", "v0.9.0", false),
                require("example.com/till", "v0.0.0", false),
            ],
        );
        let till = module(
            "example.com/till",
            vec![require("golang.org/x/text", "v0.31.0", true)],
        );
        let list = list(&[shop, till], &[]);
        assert_eq!(list.own, 2);
        let packages = list.sorted(&Budget::default());
        assert_eq!(packages.len(), 1);
        assert_eq!(packages[0].version.as_deref(), Some("v0.31.0"));
        assert_eq!(
            (packages[0].direct, &packages[0].asked[..]),
            (true, &["v0.9.0".into()][..])
        );
    }

    #[test]
    fn compares_versions_as_go_does() {
        for (lower, higher) in [
            ("v1.9.0", "v1.10.0"),
            ("v1.0.0-rc.1", "v1.0.0"),
            (
                "v0.0.0-20230101000000-aaaaaaaaaaaa",
                "v0.0.0-20240101000000-000000000000",
            ),
            ("v2.0.0+incompatible", "v2.0.1+incompatible"),
            ("master", "v0.0.1"),
        ] {
            assert!(parse(lower) < parse(higher), "{lower} {higher}");
        }
    }

    #[test]
    fn follows_what_is_replaced() {
        let path = |name: &str| format!("example.com/{name}");
        let requires = ["a", "b", "c", "d"].map(|name| require(&path(name), "v1.0.0", false));
        let mut shop = module("example.com/shop", requires.to_vec());
        shop.replaces = vec![
            replace(&path("a"), None, Some(("example.com/fork", "v1.2.0"))),
            replace(&path("b"), None, None),
            replace(&path("c"), Some("v0.9.0"), None),
            replace(&path("d"), None, Some(("example.com/wrong", "v1.0.0"))),
        ];
        let work = [replace(
            &path("d"),
            Some("v1.0.0"),
            Some(("example.com/right", "v1.0.0")),
        )];
        let list = list(&[shop], &work);
        assert_eq!(list.own, 1);
        let packages = list.sorted(&Budget::default());
        let names: Vec<_> = packages.iter().map(|one| one.name.as_str()).collect();
        assert_eq!(
            names,
            ["example.com/c", "example.com/fork", "example.com/right"]
        );
        let fork = one(&packages, "example.com/fork");
        assert_eq!(fork.version.as_deref(), Some("v1.2.0"));
        assert_eq!(
            (&fork.aliases[..], fork.direct),
            (&[Text::from(path("a").as_str())][..], true)
        );
    }

    #[test]
    fn a_long_name_is_not_copied_for_every_version() {
        let long = "x".repeat(400_000);
        let requires = (0..45_000).map(|at| require("a", &format!("v1.0.{at}"), false));
        let mut shop = module("example.com/shop", requires.collect());
        shop.replaces = vec![replace("a", None, Some((&long, "v1.0.0")))];
        // A copy for each of them would be 18 GB.
        let packages = list(&[shop], &[]).sorted(&Budget::default());
        assert_eq!(packages.len(), 1);
        assert!(packages[0].name.len() < 400);
        assert_eq!(packages[0].asked.len(), MOST_ASKED);
    }

    #[test]
    fn an_old_file_may_not_name_everything() {
        let mut old = module("example.com/shop", vec![require("a.b/c", "v1.0.0", false)]);
        let sums = |paths: &[&str]| -> HashSet<Text> {
            paths.iter().map(|path| Text::from(*path)).collect()
        };
        let more = sums(&["a.b/c", "a.b/d"]);
        assert!(!is_partial(&old, Some(&more)));
        old.go = Some((1, 16));
        assert!(is_partial(&old, Some(&more)));
        assert!(!is_partial(&old, Some(&sums(&["a.b/c"]))));
        assert!(is_partial(&old, None));
        old.go = None;
        assert!(is_partial(&old, Some(&more)));
        old.replaces = vec![replace("a.b/c", None, Some(("a.b/d", "v1.0.0")))];
        assert!(!is_partial(&old, Some(&more)));
        old.requires.clear();
        assert!(!is_partial(&old, None));
    }
}
