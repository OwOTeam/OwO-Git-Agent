//! Which files of a project say something about packages.

use std::iter::successors;

use super::Kind;

/// Who wrote a lock file.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Writer {
    Known(Kind),
    /// Without a module here.
    Other(&'static str),
}

impl Writer {
    /// As it calls itself.
    pub fn name(self) -> &'static str {
        match self {
            Writer::Known(Kind::Npm) => "npm",
            Writer::Known(Kind::Pnpm) => "pnpm",
            Writer::Known(Kind::Yarn) => "Yarn",
            Writer::Known(Kind::Cargo) => "Cargo",
            Writer::Known(Kind::Go) => "Go",
            Writer::Known(Kind::Dart) => "Dart",
            Writer::Other(name) => name,
        }
    }
}

/// Files that lock the versions for a `package.json`, the preferred one first.
pub const PACKAGE_JSON_LOCKS: [(&str, Writer); 6] = [
    ("npm-shrinkwrap.json", Writer::Known(Kind::Npm)),
    ("package-lock.json", Writer::Known(Kind::Npm)),
    ("pnpm-lock.yaml", Writer::Known(Kind::Pnpm)),
    ("yarn.lock", Writer::Known(Kind::Yarn)),
    ("bun.lock", Writer::Other("Bun")),
    ("bun.lockb", Writer::Other("Bun")),
];

pub const CARGO_LOCK: &str = "Cargo.lock";
pub const PUBSPEC_LOCK: &str = "pubspec.lock";
/// No lock file, but it names the modules whose code was checked.
pub const GO_SUM: &str = "go.sum";
/// Has the catalogs of Yarn, but also things that are secret.
pub const YARN_SETTINGS: &str = ".yarnrc.yml";
/// Says which modules on this computer belong together.
pub const GO_WORK: &str = "go.work";

/// In every folder that `cargo vendor` has filled with the code of others.
const VENDORED: &str = ".cargo-checksum.json";
/// `go mod vendor` puts the code of others into one folder with this list.
const VENDORED_BY_GO: &str = "vendor/modules.txt";

/// Package managers without a module here. One file for each is enough to know
/// that a project uses it.
const OTHERS: [(&str, &str); 15] = [
    ("pyproject.toml", "Python"),
    ("requirements.txt", "Python"),
    ("Pipfile", "Python"),
    ("setup.py", "Python"),
    ("pom.xml", "Java"),
    ("build.gradle", "Java"),
    ("build.gradle.kts", "Java"),
    ("Gemfile", "Ruby"),
    ("composer.json", "PHP"),
    ("packages.config", ".NET"),
    ("Directory.Packages.props", ".NET"),
    ("Package.swift", "Swift"),
    ("mix.exs", "Elixir"),
    ("deno.json", "Deno"),
    ("deno.jsonc", "Deno"),
];

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Paper {
    /// What a part of the project asks for.
    Manifest(Kind),
    /// For a package manager that is not supported yet.
    Other(&'static str),
    /// Says that the folder holds the code of somebody else.
    Vendored,
}

/// What a file is, by its path relative to the project.
pub fn paper(path: &str) -> Option<Paper> {
    let name = name_of(path);
    // What was installed has manifests of its own. They are not the project's.
    if folders(path).any(|folder| folder == "node_modules") {
        return None;
    }
    match name {
        "package.json" => return Some(Paper::Manifest(Kind::Npm)),
        "Cargo.toml" => return Some(Paper::Manifest(Kind::Cargo)),
        "go.mod" => return Some(Paper::Manifest(Kind::Go)),
        "pubspec.yaml" => return Some(Paper::Manifest(Kind::Dart)),
        VENDORED => return Some(Paper::Vendored),
        "modules.txt" if path == VENDORED_BY_GO || path.ends_with("/vendor/modules.txt") => {
            return Some(Paper::Vendored);
        }
        _ => {}
    }
    if [".csproj", ".fsproj", ".vbproj"]
        .iter()
        .any(|ending| name.ends_with(ending))
    {
        return Some(Paper::Other(".NET"));
    }
    let known = OTHERS.iter().find(|(file, _)| *file == name);
    known.map(|(_, manager)| Paper::Other(manager))
}

pub fn name_of(path: &str) -> &str {
    path.rsplit_once('/').map_or(path, |(_, name)| name)
}

/// The folder a file is in, or the folder around a folder. Empty at the top.
pub fn folder_of(path: &str) -> &str {
    path.rsplit_once('/').map_or("", |(folder, _)| folder)
}

/// Folders around another one that are looked at. No real project goes that
/// deep, but a path can have two thousand names.
pub const DEEPEST: usize = 60;

/// The folders around a folder or a file, the nearest one first and the
/// project itself, which is empty, last.
pub fn around(path: &str) -> impl Iterator<Item = &str> {
    let all = successors(Some(path), |path| {
        (!path.is_empty()).then(|| folder_of(path))
    });
    all.skip(1).take(DEEPEST)
}

pub fn join(folder: &str, name: &str) -> String {
    if folder.is_empty() {
        name.to_owned()
    } else {
        format!("{folder}/{name}")
    }
}

/// Where a path such as `../till` leads from a folder. `None` if it leaves the
/// project.
pub fn follow(folder: &str, path: &str) -> Option<String> {
    if path.starts_with('/') {
        return None;
    }
    let mut names: Vec<&str> = folder.split('/').filter(|name| !name.is_empty()).collect();
    for name in path.split(['/', '\\']) {
        match name {
            "" | "." => {}
            ".." => {
                names.pop()?;
            }
            name => names.push(name),
        }
    }
    Some(names.join("/"))
}

/// `inner` as seen from `folder`, or `None` if it is not in there.
pub fn below<'a>(folder: &str, inner: &'a str) -> Option<&'a str> {
    if folder.is_empty() {
        return Some(inner);
    }
    let rest = inner.strip_prefix(folder)?;
    if rest.is_empty() {
        return Some("");
    }
    rest.strip_prefix('/')
}

fn folders(path: &str) -> impl Iterator<Item = &str> {
    folder_of(path).split('/')
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn knows_the_files_of_package_managers() {
        assert_eq!(paper("package.json"), Some(Paper::Manifest(Kind::Npm)));
        assert_eq!(paper("a/b/Cargo.toml"), Some(Paper::Manifest(Kind::Cargo)));
        assert_eq!(paper("tools/go.mod"), Some(Paper::Manifest(Kind::Go)));
        assert_eq!(paper("app/pubspec.yaml"), Some(Paper::Manifest(Kind::Dart)));
        assert_eq!(paper("tool/setup.py"), Some(Paper::Other("Python")));
        assert_eq!(paper("src/Shop.csproj"), Some(Paper::Other(".NET")));
        assert_eq!(
            paper("vendor/a/.cargo-checksum.json"),
            Some(Paper::Vendored)
        );
        assert_eq!(paper("vendor/modules.txt"), Some(Paper::Vendored));
        assert_eq!(paper("a/vendor/modules.txt"), Some(Paper::Vendored));
        for none in [
            "my-package.json",
            "Cargo.toml.orig",
            "cargo.toml",
            "go.mod/readme",
            "docs/modules.txt",
            "my-vendor/modules.txt",
        ] {
            assert_eq!(paper(none), None, "{none}");
        }
        // Somebody put what was installed into Git, too.
        assert_eq!(paper("web/node_modules/react/package.json"), None);
        assert_eq!(paper("node_modules/x/go.mod"), None);
        assert!(paper("my_node_modules/package.json").is_some());
    }

    #[test]
    fn takes_paths_apart() {
        assert_eq!((folder_of("a/b/c"), name_of("a/b/c")), ("a/b", "c"));
        assert_eq!((folder_of("c"), name_of("c")), ("", "c"));
        assert_eq!(
            (join("", "c"), join("a/b", "c")),
            ("c".into(), "a/b/c".into())
        );
        let all = |path| around(path).collect::<Vec<_>>();
        assert_eq!(all("a/b/c"), ["a/b", "a", ""]);
        assert!(all("").is_empty());
        assert_eq!(all(&"a/".repeat(2000)).len(), DEEPEST);
        assert_eq!(below("a", "a/b/c"), Some("b/c"));
        assert_eq!(below("a", "a"), Some(""));
        assert_eq!(below("", "a"), Some("a"));
        assert_eq!(below("a", "ab/c"), None);
        assert_eq!(follow("a/b", "../c"), Some("a/c".into()));
        assert_eq!(follow("", "./a/"), Some("a".into()));
        assert_eq!(follow("a", "."), Some("a".into()));
        assert_eq!(follow("a", "../.."), None);
        assert_eq!(follow("a", "/etc"), None);
    }
}
