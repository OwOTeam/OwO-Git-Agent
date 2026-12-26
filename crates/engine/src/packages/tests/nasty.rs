//! Every kind of file in every shape that makes work: files that nobody wrote,
//! but somebody could. The point is not what comes out. It is that no reader
//! has a way around the budget, that little of a file is kept, and that a good
//! file beside it is still read.

use std::collections::HashSet;
use std::fmt::Write;

use owo_git_domain::packages::Text;
use owo_git_domain::packages::budget::MOST_STEPS;

use super::*;

/// Bytes of everything that is kept while these files are taken apart.
const MOST_KEPT: usize = 60_000_000;
/// Bytes of all texts in the lists. Shared ones count once.
const MOST_SHOWN: usize = 20_000_000;

#[derive(Debug, Clone, Copy)]
enum Shape {
    /// Very many packages.
    Wide,
    /// Every package needs every other one.
    Dense,
    /// Names, versions and wishes with thousands of letters.
    Long,
    /// Always the same name with other versions, and wishes that are about all.
    Same,
    /// Names that are paths with many parts.
    Deep,
}

const SHAPES: [Shape; 5] = [
    Shape::Wide,
    Shape::Dense,
    Shape::Long,
    Shape::Same,
    Shape::Deep,
];

struct Item {
    name: String,
    version: String,
    wish: String,
    /// The places of what it needs.
    needs: Vec<usize>,
}

fn items(shape: Shape) -> Vec<Item> {
    let (all, needs) = match shape {
        Shape::Wide => (6000, 2),
        Shape::Dense => (200, 200),
        Shape::Long => (30, 10),
        Shape::Same => (2000, 20),
        Shape::Deep => (500, 5),
    };
    let item = |at: usize| Item {
        name: match shape {
            Shape::Wide | Shape::Dense => format!("p{at}"),
            Shape::Long => format!("{}{at}", "p".repeat(3000)),
            Shape::Same => "p".to_owned(),
            Shape::Deep => format!("{}{at}", "p/".repeat(100)),
        },
        version: match shape {
            Shape::Long => format!("1.0.{at}-{}", "a.".repeat(1500)),
            _ => format!("1.0.{at}"),
        },
        wish: match shape {
            Shape::Same => [">=1.0.0"; 10].join(", "),
            Shape::Long => format!("^1.0.{at}-{}", "a.".repeat(1500)),
            _ => format!("^1.0.{at}"),
        },
        needs: (1..=needs).map(|step| (at + step) % all).collect(),
    };
    (0..all).map(item).collect()
}

fn manifest(kind: Kind, items: &[Item]) -> String {
    let patterns = vec!["\"**/p*/**\""; 50].join(",");
    let mut text = match kind {
        Kind::Cargo => "[package]\nname = \"shop\"\n[dependencies]\n".to_owned(),
        Kind::Go => "module a.b/c\ngo 1.16\n".to_owned(),
        Kind::Dart => format!("name: shop\nworkspace: [{patterns}]\ndependencies:\n"),
        _ => format!("{{\"workspaces\":[{patterns}],\"dependencies\":{{\"a\":\"1\""),
    };
    for Item {
        name,
        version,
        wish,
        ..
    } in items
    {
        let _ = match kind {
            Kind::Cargo => writeln!(text, "\"{name}\" = \"{wish}\""),
            Kind::Go => writeln!(text, "require {name} v{version}"),
            Kind::Dart => writeln!(text, "  \"{name}\": \"{wish}\""),
            _ => write!(text, ",\"{name}\":\"{wish}\""),
        };
    }
    if matches!(kind, Kind::Npm | Kind::Pnpm | Kind::Yarn) {
        text.push_str("}}");
    }
    text
}

fn lock(kind: Kind, items: &[Item]) -> String {
    let mut text = match kind {
        Kind::Npm => "{\"lockfileVersion\":3,\"packages\":{\"\":{}",
        Kind::Pnpm => "lockfileVersion: '9.0'\nimporters:\n  .:\n    dependencies:\n",
        Kind::Yarn => "__metadata:\n  version: 8\n",
        Kind::Cargo => "version = 4\n",
        Kind::Go => "",
        Kind::Dart => "packages:\n",
    }
    .to_owned();
    if kind == Kind::Pnpm {
        for one in items {
            let (name, version, wish) = (&one.name, &one.version, &one.wish);
            let _ = writeln!(
                text,
                "      \"{name}\": {{specifier: \"{wish}\", version: \"{version}\"}}"
            );
        }
        text.push_str("snapshots:\n");
    }
    for one in items {
        let (name, version, wish) = (&one.name, &one.version, &one.wish);
        let needs = |line: &dyn Fn(&Item) -> String| -> String {
            one.needs.iter().map(|at| line(&items[*at])).collect()
        };
        let _ = match kind {
            Kind::Npm => write!(
                text,
                ",\"node_modules/{name}\":{{\"version\":\"{version}\",\"os\":[\"{name}\"]}}"
            ),
            Kind::Pnpm => writeln!(
                text,
                "  \"{name}@{version}\":\n    dependencies:\n{}",
                needs(&|need| format!("      \"{}\": \"{}\"\n", need.name, need.version))
            ),
            Kind::Yarn => writeln!(
                text,
                "\"{name}@npm:{wish}\":\n  version: \"{version}\"\n  dependencies:\n{}",
                needs(&|need| format!("    \"{}\": \"npm:{}\"\n", need.name, need.wish))
            ),
            Kind::Cargo => writeln!(
                text,
                "[[package]]\nname = \"{name}\"\nversion = \"{version}\"\n\
                 source = \"registry+a\"\ndependencies = [{}]",
                needs(&|need| format!("\"{} {}\",", need.name, need.version))
            ),
            Kind::Go => writeln!(text, "{name} v{version} h1:a="),
            Kind::Dart => writeln!(text, "  \"{name}\": {{version: \"{version}\"}}"),
        };
    }
    if kind == Kind::Npm {
        text.push_str("}}");
    }
    text
}

/// Everything that a reader looks for.
const FIELDS: [&str; 26] = [
    ".",
    "catalog",
    "catalogs",
    "conditions",
    "configDependencies",
    "default",
    "dependencies",
    "dev-dependencies",
    "devDependencies",
    "importers",
    "name",
    "optionalDependencies",
    "os",
    "package",
    "packages",
    "peerDependencies",
    "resolution",
    "resolutions",
    "snapshots",
    "source",
    "specifier",
    "target",
    "version",
    "workspace",
    "workspaces",
    "sdk",
];

/// Each of the names inside of each other one.
fn tree(sign: &str, depth: usize) -> String {
    if depth == 0 {
        return "\"1\"".to_owned();
    }
    let inner = tree(sign, depth - 1);
    let fields = FIELDS.map(|name| format!("\"{name}\"{sign}{inner}"));
    format!("{{{}}}", fields.join(","))
}

fn all_fields(kind: Kind) -> String {
    let start = match kind {
        Kind::Npm => return tree(":", 3).replacen('{', "{\"lockfileVersion\":3,", 1),
        Kind::Pnpm => "lockfileVersion: '9.0'\n",
        Kind::Yarn => "__metadata: {version: 8}\n",
        _ => "",
    };
    let sign = if kind == Kind::Cargo { " = " } else { ": " };
    let inner = tree(sign, 2);
    let lines = FIELDS.map(|name| format!("\"{name}\"{sign}{inner}\n"));
    format!("{start}{}", lines.concat())
}

/// Bytes of all texts, and each one only once if several places share it.
fn shown(groups: &[Group]) -> usize {
    let packages = groups.iter().flat_map(|group| &group.packages);
    let texts = packages.flat_map(|one| -> Vec<&Text> {
        let named = [Some(&one.name), one.version.as_ref(), one.licence.as_ref()];
        let systems = one.systems.only.iter().chain(&one.systems.except);
        let lists = one.asked.iter().chain(&one.aliases).chain(systems);
        named.into_iter().flatten().chain(lists).collect()
    });
    let mut seen = HashSet::new();
    let texts = texts.filter(|text| seen.insert(text.as_ptr()));
    texts.map(|text| text.len()).sum()
}

fn survives(kind: Kind, what: &str, manifest: &str, lock: &str) {
    let mut reading = reading();
    reading.add(found(kind, "", manifest, Some(lock)));
    // More manifests that belong to it, far away from it.
    for at in 0..5 {
        let folder = format!("p{at}/{}", vec!["p"; 40].join("/"));
        reading.add(found(kind, &folder, manifest, None));
    }
    reading.add(npm("z", REACT, Some(LOCKED)));
    let (groups, _) = reading.groups();
    let good = groups.last().unwrap();
    assert_eq!(names(&good.packages), ["react 19.2.0"], "{what}");
    assert!(good.troubles.is_empty(), "{what}");
    for (steps, kept) in [reading.for_files.spent(), reading.for_lists.spent()] {
        assert!(steps < 3 * MOST_STEPS, "{what}: {steps}");
        assert!(kept < MOST_KEPT, "{what}: {kept}");
    }
    assert!(shown(&groups) < MOST_SHOWN, "{what}: {}", shown(&groups));
}

fn survives_everything(kind: Kind) {
    for shape in SHAPES {
        let items = items(shape);
        let what = format!("{kind:?} {shape:?}");
        survives(kind, &what, &manifest(kind, &items), &lock(kind, &items));
    }
    let all = all_fields(kind);
    let own = match kind {
        Kind::Pnpm | Kind::Yarn => &all_fields(Kind::Npm),
        _ => &all,
    };
    survives(kind, &format!("{kind:?} with all fields"), own, &all);
}

// One test for each kind, so that they run at the same time.

#[test]
fn npm_has_no_way_around_the_budget() {
    survives_everything(Kind::Npm);
}

#[test]
fn pnpm_has_no_way_around_the_budget() {
    survives_everything(Kind::Pnpm);
}

#[test]
fn yarn_has_no_way_around_the_budget() {
    survives_everything(Kind::Yarn);
}

#[test]
fn cargo_has_no_way_around_the_budget() {
    survives_everything(Kind::Cargo);
}

#[test]
fn go_has_no_way_around_the_budget() {
    survives_everything(Kind::Go);
}

#[test]
fn dart_has_no_way_around_the_budget() {
    survives_everything(Kind::Dart);
}
