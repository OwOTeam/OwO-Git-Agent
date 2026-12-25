//! Which files of a project say something about packages.

use super::Kind;

/// Files that lock the versions for a `package.json`, the preferred one first.
/// Only the ones of npm can be read so far.
pub const NPM_LOCKS: [(&str, Option<&str>); 6] = [
    ("npm-shrinkwrap.json", None),
    ("package-lock.json", None),
    ("pnpm-lock.yaml", Some("pnpm")),
    ("yarn.lock", Some("Yarn")),
    ("bun.lock", Some("Bun")),
    ("bun.lockb", Some("Bun")),
];

pub const CARGO_LOCK: &str = "Cargo.lock";

/// In every folder that `cargo vendor` has filled with the code of others.
const VENDORED: &str = ".cargo-checksum.json";

/// Package managers without a module here. One file for each is enough to know
/// that a project uses it.
const OTHERS: [(&str, &str); 17] = [
    ("go.mod", "Go"),
    ("pubspec.yaml", "Dart"),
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
        VENDORED => return Some(Paper::Vendored),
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

pub fn join(folder: &str, name: &str) -> String {
    if folder.is_empty() {
        name.to_owned()
    } else {
        format!("{folder}/{name}")
    }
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
        assert_eq!(paper("tools/go.mod"), Some(Paper::Other("Go")));
        assert_eq!(paper("app/pubspec.yaml"), Some(Paper::Other("Dart")));
        assert_eq!(paper("src/Shop.csproj"), Some(Paper::Other(".NET")));
        assert_eq!(
            paper("vendor/a/.cargo-checksum.json"),
            Some(Paper::Vendored)
        );
        for none in [
            "my-package.json",
            "Cargo.toml.orig",
            "cargo.toml",
            "go.mod/readme",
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
        assert_eq!(below("a", "a/b/c"), Some("b/c"));
        assert_eq!(below("a", "a"), Some(""));
        assert_eq!(below("", "a"), Some("a"));
        assert_eq!(below("a", "ab/c"), None);
    }
}
