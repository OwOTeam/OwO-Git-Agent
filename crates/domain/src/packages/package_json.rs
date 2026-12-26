//! What npm, pnpm and Yarn share: the manifest `package.json` and the way it
//! says what the project wants.

use std::collections::HashSet;
use std::hash::{DefaultHasher, Hash, Hasher};

use super::{Ask, Budget, List, Origin, Text};

/// Patterns in the field `workspaces` that are looked at. Real ones have a few.
const MOST_PATTERNS: usize = 200;
/// Longer ones fit nothing, and so do folders that are deeper than this. Every
/// part of a pattern is compared with every part of a path.
const LONGEST_PATTERN: usize = 300;
const DEEPEST: usize = 60;

/// What one part of the project asks for.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Manifest {
    /// Relative to the lock file, and empty right beside it.
    pub folder: String,
    /// What the other parts of the project call it.
    pub name: Option<Text>,
    pub asks: Vec<Ask>,
}

/// One line of a manifest.
pub fn ask(name: &str, wanted: &str, dev: bool) -> Ask {
    let mut wanted = wanted.trim();
    let mut ask = Ask {
        key: name.into(),
        dev,
        sign: sign(name, wanted),
        ..Ask::default()
    };
    // `"old": "npm:lodash@^3"` is lodash, but the project calls it "old".
    if let Some(real) = wanted.strip_prefix("npm:") {
        if is_name(real) {
            let (package, version) = split(real);
            ask.package = Some(package.into());
            wanted = version;
        } else {
            wanted = real;
        }
    }
    ask.catalog = wanted.strip_prefix("catalog:").map(Text::from);
    let here = ["workspace:", "file:", "link:", "portal:", ".", "/", "~/"];
    ask.own = here.iter().any(|start| wanted.starts_with(start));
    // Everything with such a sign is an address or a folder.
    if !wanted.is_empty() && !wanted.contains([':', '/']) {
        ask.wanted = Some(wanted.into());
    }
    ask
}

/// A number that is the same for the same words, and says nothing about them.
pub(super) fn sign(name: &str, wanted: &str) -> u64 {
    let mut hasher = DefaultHasher::new();
    (name, wanted).hash(&mut hasher);
    hasher.finish()
}

/// Yarn also writes `npm:^3`, which is a version and no other name.
pub(super) fn is_name(text: &str) -> bool {
    text.starts_with(|first: char| first.is_ascii_alphabetic() || first == '@')
}

/// `@scope/name@^3` in its two parts. The first letter ends no name, and what
/// comes before the `@` in an address is none either.
pub fn split(text: &str) -> (&str, &str) {
    let mut letters = text.char_indices().skip(1);
    match letters.find(|(_, letter)| *letter == '@') {
        Some((at, _)) if !text[..at].contains("//") => (&text[..at], &text[at + 1..]),
        _ => (text, ""),
    }
}

/// Where a package comes from, by the address in the lock file. Of the address
/// itself nothing is kept, as it could hold a password.
pub fn origin(address: &str) -> Option<Origin> {
    // GitHub packs a repository on this server.
    if address.starts_with("git") || address.starts_with("https://codeload.github.com/") {
        return Some(Origin::Git);
    }
    if address.starts_with("file:") {
        return Some(Origin::File);
    }
    // Registries have it in the address of every package.
    address.contains("/-/").then_some(Origin::Registry)
}

/// What the manifests say, for a lock file that cannot tell more.
pub fn unlocked(manifests: &[Manifest], budget: &Budget) -> List {
    let mut list = List::default();
    let parts = names(manifests);
    let asks = manifests.iter().flat_map(|manifest| &manifest.asks);
    for ask in budget.each(asks) {
        if !parts.contains(ask.name()) {
            list.add_unlocked(ask);
        }
    }
    list
}

/// The names of the parts of the project. They can ask for each other like for
/// any package, as in `"@shop/till": "*"`.
pub(super) fn names(manifests: &[Manifest]) -> HashSet<&str> {
    let names = manifests.iter().filter_map(|one| one.name.as_deref());
    names.collect()
}

/// Whether the field `workspaces` means a folder: `packages/*` means
/// `packages/till`. The last pattern that fits decides, and `!` takes away.
pub fn is_part(patterns: &[Text], folder: &str, budget: &Budget) -> bool {
    let mut is_part = false;
    for pattern in budget.each(patterns).take(MOST_PATTERNS) {
        let (pattern, wanted) = match pattern.strip_prefix('!') {
            Some(pattern) => (pattern, false),
            None => (pattern.as_str(), true),
        };
        let pattern = pattern.strip_prefix("./").unwrap_or(pattern);
        if fits(pattern.trim_end_matches('/'), folder, budget) {
            is_part = wanted;
        }
    }
    is_part
}

/// Goes through the pattern once and notes all places in the path where it can
/// be, so that many `**` cannot make it slow.
fn fits(pattern: &str, path: &str, budget: &Budget) -> bool {
    let names: Vec<&str> = path.split('/').take(DEEPEST + 1).collect();
    if pattern.len() > LONGEST_PATTERN || names.len() > DEEPEST {
        return false;
    }
    let mut at = vec![false; names.len() + 1];
    at[0] = true;
    for word in pattern.split('/') {
        // Every place, with a name that is up to 255 letters long.
        if !budget.spend(path.len() + at.len()) {
            return false;
        }
        let mut next = vec![false; at.len()];
        for place in 0..at.len() {
            if word == "**" {
                next[place] = at[place] || (place > 0 && next[place - 1]);
            } else if place > 0 {
                next[place] = at[place - 1] && fits_word(word, names[place - 1]);
            }
        }
        at = next;
    }
    at[names.len()]
}

/// One name, in which `*` stands for any letters.
fn fits_word(word: &str, name: &str) -> bool {
    let Some((start, rest)) = word.split_once('*') else {
        return word == name;
    };
    let Some(mut name) = name.strip_prefix(start) else {
        return false;
    };
    let (middle, end) = rest.rsplit_once('*').unwrap_or(("", rest));
    for part in middle.split('*') {
        match name.find(part) {
            Some(at) => name = &name[at + part.len()..],
            None => return false,
        }
    }
    name.ends_with(end)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_what_a_manifest_can_ask_for() {
        let version = ask("react", "^19.0.0", true);
        assert_eq!(
            (version.name(), version.wanted.as_deref()),
            ("react", Some("^19.0.0"))
        );
        assert!(version.dev && !version.own);
        let renamed = ask("old", "npm:@scope/lodash@^3", false);
        assert_eq!((&*renamed.key, renamed.name()), ("old", "@scope/lodash"));
        assert_eq!(renamed.wanted.as_deref(), Some("^3"));
        assert_eq!(ask("old", "npm:lodash", false).wanted, None);
        // Yarn writes it like this for the package itself.
        let plain = ask("lodash", "npm:^4.17.0", false);
        assert_eq!(
            (plain.name(), plain.wanted.as_deref()),
            ("lodash", Some("^4.17.0"))
        );
        for own in ["workspace:*", "file:../shared", "link:./x", "./x"] {
            let ask = ask("shared", own, false);
            assert_eq!((ask.own, ask.wanted), (true, None), "{own}");
        }
        // Whatever is in an address stays in the file.
        for address in [
            "git+https://me:secret@example.com/x.git",
            "ann/tool",
            "https://a.b/c.tgz",
            "catalog:",
        ] {
            let ask = ask("tool", address, false);
            assert_eq!((ask.own, ask.wanted), (false, None), "{address}");
        }
    }

    #[test]
    fn knows_where_packages_come_from() {
        let registry = "https://registry.npmjs.org/a/-/a-1.0.0.tgz";
        assert_eq!(origin(registry), Some(Origin::Registry));
        for git in [
            "git+ssh://git@github.com/a/b.git#1f",
            "https://codeload.github.com/a/b/tar.gz/1f",
        ] {
            assert_eq!(origin(git), Some(Origin::Git), "{git}");
        }
        assert_eq!(origin("file:a.tgz"), Some(Origin::File));
        assert_eq!(origin("https://example.com/a.tgz"), None);
    }

    #[test]
    fn takes_names_apart() {
        assert_eq!(split("lodash@^3"), ("lodash", "^3"));
        assert_eq!(split("@a/b@npm:@c/d@1"), ("@a/b", "npm:@c/d@1"));
        assert_eq!(split("@a/b"), ("@a/b", ""));
        assert_eq!(split(""), ("", ""));
    }

    #[test]
    fn knows_which_folders_a_pattern_means() {
        let is = |patterns: &[&str], folder: &str| {
            let patterns: Vec<Text> = patterns.iter().map(|one| Text::from(*one)).collect();
            is_part(&patterns, folder, &Budget::default())
        };
        assert!(is(&["packages/*"], "packages/till"));
        assert!(is(&["./packages/till/"], "packages/till"));
        assert!(!is(&["packages/*"], "packages/till/example"));
        assert!(!is(&["packages/*"], "packages"));
        assert!(is(&["packages/**"], "packages/a/b"));
        assert!(is(&["**/web"], "web") && is(&["**/web"], "a/b/web"));
        assert!(is(&["apps/shop-*"], "apps/shop-web"));
        assert!(is(&["apps/*-w*b"], "apps/shop-web"));
        assert!(!is(&["apps/*-w*c"], "apps/shop-web"));
        assert!(!is(&["packages/*", "!packages/old"], "packages/old"));
        assert!(!is(&[], "packages/till"));
        // Would take for ever if every way were tried on its own.
        let slow = "**/a/".repeat(59);
        assert!(!is(&[&slow], &"a/".repeat(50)));
        // And these are not looked at in the first place.
        assert!(!is(&["**"], &"a/".repeat(DEEPEST)));
        assert!(!is(&[&"**/".repeat(LONGEST_PATTERN)], "a"));
    }

    #[test]
    fn parts_of_the_project_are_no_packages_of_others() {
        let shop = Manifest {
            asks: vec![ask("@shop/till", "*", false), ask("react", "^19", false)],
            ..Manifest::default()
        };
        let till = Manifest {
            folder: "till".into(),
            name: Some("@shop/till".into()),
            asks: vec![ask("ms", "2", true)],
        };
        let budget = Budget::default();
        let packages = unlocked(&[shop, till], &budget).sorted(&budget);
        let names: Vec<_> = packages.iter().map(|one| one.name.as_str()).collect();
        assert_eq!(names, ["ms", "react"]);
    }
}
