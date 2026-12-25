//! A folder that becomes a repository: which rules for ignored files it should
//! have before the first commit. Decided by names and sizes only.

use std::collections::{BTreeMap, HashSet};

use serde::Serialize;

use crate::ignore::{Scope, literal, rules_for};
use crate::secrets::is_private;

/// GitHub warns above this, and refuses files of twice the size.
pub const LARGE: u64 = 50 * 1024 * 1024;

/// Why something should rather stay out. In the order they are shown.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Reason {
    /// Downloaded, and named in another file.
    Dependencies,
    /// Made from the other files.
    Output,
    /// Keys and passwords.
    Private,
    Large,
    /// Left behind by the system.
    System,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NewFile {
    /// With `/` between folders, as Git writes it.
    pub path: String,
    pub size: u64,
}

/// What belongs together, such as all folders with the same name.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Suggestion {
    pub reason: Reason,
    /// A folder ends with `/`.
    pub name: String,
    /// One line each.
    pub rules: Vec<String>,
    pub files: usize,
    pub size: u64,
}

/// What shows that a folder is what its name says.
enum Sign {
    /// Nobody uses this name for anything else.
    Name,
    /// One of these files is next to it.
    Beside(&'static [&'static str]),
    /// A file with one of these endings is next to it.
    BesideEnding(&'static [&'static str]),
    /// This file is in it.
    Inside(&'static str),
}

use Reason::{Dependencies, Output};
use Sign::{Beside, BesideEnding, Inside, Name};

const DOTNET: &[&str] = &["csproj", "fsproj", "vbproj"];

const FOLDERS: &[(&str, Reason, Sign)] = &[
    ("node_modules", Dependencies, Name),
    ("bower_components", Dependencies, Name),
    (".venv", Dependencies, Name),
    ("venv", Dependencies, Inside("pyvenv.cfg")),
    ("env", Dependencies, Inside("pyvenv.cfg")),
    // Go projects often keep theirs in the repository on purpose.
    ("vendor", Dependencies, Beside(&["composer.json"])),
    ("Pods", Dependencies, Beside(&["Podfile"])),
    (".terraform", Dependencies, Name),
    ("__pycache__", Output, Name),
    (".pytest_cache", Output, Name),
    (".mypy_cache", Output, Name),
    (".ruff_cache", Output, Name),
    (".tox", Output, Name),
    (".gradle", Output, Name),
    (".dart_tool", Output, Name),
    (".next", Output, Name),
    (".nuxt", Output, Name),
    (".svelte-kit", Output, Name),
    (".turbo", Output, Name),
    (".parcel-cache", Output, Name),
    (".vs", Output, Name),
    ("CMakeFiles", Output, Name),
    ("cmake-build-debug", Output, Name),
    ("cmake-build-release", Output, Name),
    ("DerivedData", Output, Name),
    (
        "target",
        Output,
        Beside(&["Cargo.toml", "pom.xml", "build.sbt"]),
    ),
    (
        "build",
        Output,
        Beside(&[
            "build.gradle",
            "build.gradle.kts",
            "CMakeLists.txt",
            "package.json",
            "pubspec.yaml",
            "pyproject.toml",
            "setup.py",
        ]),
    ),
    (
        "dist",
        Output,
        Beside(&["package.json", "pyproject.toml", "setup.py"]),
    ),
    ("coverage", Output, Beside(&["package.json"])),
    ("bin", Output, BesideEnding(DOTNET)),
    ("obj", Output, BesideEnding(DOTNET)),
];
const SYSTEM: [&str; 3] = [".DS_Store", "Thumbs.db", "desktop.ini"];

/// `new` is what Git would take in, so rules that are there already have done
/// their work. `others` are files it knows; they only serve as signs.
pub fn suggest_rules(new: &[NewFile], others: &[String]) -> Vec<Suggestion> {
    let signs = Signs::read(new.iter().map(|file| &file.path).chain(others));
    let mut found: BTreeMap<(Reason, String), Suggestion> = BTreeMap::new();
    for file in new {
        let Some((reason, name, rule)) = reason_for(file, &signs) else {
            continue;
        };
        let entry = found
            .entry((reason, name.clone()))
            .or_insert_with(|| Suggestion {
                reason,
                name,
                rules: Vec::new(),
                files: 0,
                size: 0,
            });
        if !entry.rules.contains(&rule) {
            entry.rules.push(rule);
        }
        entry.files += 1;
        entry.size += file.size;
    }
    found.into_values().collect()
}

/// The reason, the name to show, and the rule.
fn reason_for(file: &NewFile, signs: &Signs) -> Option<(Reason, String, String)> {
    let path = file.path.as_str();
    // From the top: `node_modules/x/dist` belongs to `node_modules`.
    for (slash, _) in path.match_indices('/') {
        let folder = &path[..slash];
        let (around, name) = folder.rsplit_once('/').unwrap_or(("", folder));
        for (known, reason, sign) in FOLDERS {
            if *known != name || !signs.show(sign, folder, around) {
                continue;
            }
            // Other folders of this name may be meant to stay.
            let rule = match sign {
                Name => format!("{name}/"),
                _ => format!("/{}/", literal(folder)),
            };
            return Some((*reason, format!("{name}/"), rule));
        }
    }
    let name = path.rsplit('/').next().unwrap_or(path);
    if SYSTEM.iter().any(|known| known.eq_ignore_ascii_case(name)) {
        return Some((Reason::System, name.to_owned(), literal(name)));
    }
    if is_private(path) {
        // At the start of a line, these two mean something else.
        let mark = if name.starts_with(['#', '!']) {
            "\\"
        } else {
            ""
        };
        let rule = format!("{mark}{}", literal(name));
        return Some((Reason::Private, name.to_owned(), rule));
    }
    if file.size >= LARGE {
        let rules = rules_for(path, "");
        let own = rules.into_iter().find(|offer| offer.scope == Scope::File);
        return own.map(|offer| (Reason::Large, path.to_owned(), offer.rule));
    }
    None
}

/// The files that say something about the folders around them.
struct Signs<'a> {
    files: HashSet<&'a str>,
    /// Folder and ending.
    endings: HashSet<(&'a str, &'a str)>,
}

impl<'a> Signs<'a> {
    fn read(paths: impl Iterator<Item = &'a String>) -> Self {
        let mut files = HashSet::new();
        let mut endings = HashSet::new();
        for path in paths {
            files.insert(path.as_str());
            let (folder, name) = path.rsplit_once('/').unwrap_or(("", path));
            if let Some((_, ending)) = name.rsplit_once('.') {
                endings.insert((folder, ending));
            }
        }
        Signs { files, endings }
    }

    fn show(&self, sign: &Sign, folder: &str, around: &str) -> bool {
        let there = |folder: &str, name: &str| match folder {
            "" => self.files.contains(name),
            _ => self.files.contains(format!("{folder}/{name}").as_str()),
        };
        match sign {
            Name => true,
            Beside(names) => names.iter().any(|name| there(around, name)),
            BesideEnding(endings) => endings
                .iter()
                .any(|ending| self.endings.contains(&(around, *ending))),
            Inside(name) => there(folder, name),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn suggested(files: &[(&str, u64)], others: &[&str]) -> Vec<(Reason, String, Vec<String>)> {
        let new: Vec<NewFile> = files
            .iter()
            .map(|(path, size)| NewFile {
                path: (*path).to_owned(),
                size: *size,
            })
            .collect();
        let others: Vec<String> = others.iter().map(|path| (*path).to_owned()).collect();
        suggest_rules(&new, &others)
            .into_iter()
            .map(|found| (found.reason, found.name, found.rules))
            .collect()
    }

    fn one(reason: Reason, name: &str, rules: &[&str]) -> (Reason, String, Vec<String>) {
        let rules = rules.iter().map(|rule| (*rule).to_owned()).collect();
        (reason, name.to_owned(), rules)
    }

    #[test]
    fn names_what_is_downloaded_and_built() {
        let files = [
            ("web/package.json", 1),
            ("web/node_modules/a/dist/a.js", 1),
            ("web/dist/app.js", 1),
            ("app/Cargo.toml", 1),
            ("app/target/debug/app", LARGE * 2),
            ("lib/node_modules/b.js", 1),
            ("src/main.rs", 1),
        ];
        assert_eq!(
            suggested(&files, &[]),
            [
                one(Dependencies, "node_modules/", &["node_modules/"]),
                one(Output, "dist/", &["/web/dist/"]),
                one(Output, "target/", &["/app/target/"]),
            ]
        );
    }

    #[test]
    fn a_common_name_alone_says_nothing() {
        let files = [
            ("build/plan.md", 1),
            ("docs/target/goals.md", 1),
            ("bin/start.sh", 1),
            ("vendor/lib.go", 1),
            ("go.mod", 1),
            ("env/production.txt", 1),
        ];
        assert_eq!(suggested(&files, &[]), []);
        // Git may know the sign already.
        assert_eq!(
            suggested(&files[..1], &["package.json"]),
            [one(Output, "build/", &["/build/"])]
        );
        let python = [("env/pyvenv.cfg", 1), ("env/bin/python", 1)];
        assert_eq!(
            suggested(&python, &[]),
            [one(Dependencies, "env/", &["/env/"])]
        );
        let dotnet = [
            ("工具/a b/App.csproj", 1),
            ("工具/a b/bin/App.dll", 1),
            ("其他/bin/x", 1),
        ];
        assert_eq!(
            suggested(&dotnet, &[]),
            [one(Output, "bin/", &["/工具/a b/bin/"])]
        );
    }

    #[test]
    fn single_files_that_should_stay_out() {
        let files = [
            (".env", 1),
            ("api/.env", 1),
            (".env.example", 1),
            ("!own.key", 1),
            ("a/.DS_Store", 1),
            ("视频/片[1].mov", LARGE),
            ("small.mov", LARGE - 1),
        ];
        assert_eq!(
            suggested(&files, &[]),
            [
                one(Reason::Private, "!own.key", &["\\!own.key"]),
                one(Reason::Private, ".env", &[".env"]),
                one(Reason::Large, "视频/片[1].mov", &["/视频/片\\[1].mov"]),
                one(Reason::System, ".DS_Store", &[".DS_Store"]),
            ]
        );
    }

    #[test]
    fn counts_what_a_rule_covers() {
        let new: Vec<NewFile> = (0..3)
            .map(|at| NewFile {
                path: format!("node_modules/{at}.js"),
                size: 10,
            })
            .collect();
        let found = suggest_rules(&new, &[]);
        assert_eq!((found[0].files, found[0].size), (3, 30));
    }
}
