//! `yarn.lock`. Yarn 1 has a format of its own. Since Yarn 2 it is YAML, and
//! Yarn 6 is about to change that to JSON.
//! See <https://classic.yarnpkg.com/lang/en/docs/yarn-lock/>.

use std::collections::HashSet;

use owo_git_domain::packages::files::follow;
use owo_git_domain::packages::package_json::{Manifest, origin, split};
use owo_git_domain::packages::yarn::{Locked, list, real_name};
use owo_git_domain::packages::{List, Origin, Systems, Trouble};

use super::package_json::{Locks, ReadLock};
use super::yaml::{self, MARKS, Yaml};
use super::{Paper, Room, unreadable, unsupported};

/// A project with 10,000 packages has about 110,000.
const MOST_MARKS: usize = 600_000;
/// Conditions for the system that are looked at. Real ones have about 50 letters.
const LONGEST_CONDITION: usize = 1000;
/// Yarn 2 began with 4, and Yarn 4 writes 8. The newest ones look the same.
const NEWEST_FORMAT: u32 = 10;

struct Yarn {
    locked: Vec<Locked>,
    /// The parts of the project, as far as the file names them.
    parts: Option<HashSet<String>>,
}

impl Locks for Yarn {
    fn parts(&self) -> Option<HashSet<String>> {
        self.parts.clone()
    }

    fn list(self: Box<Self>, manifests: &[Manifest]) -> List {
        list(&self.locked, manifests)
    }
}

pub(super) fn read_lock(paper: &Paper, room: &mut Room) -> ReadLock {
    let text = room.text_of(paper, MARKS, MOST_MARKS)?;
    if text.trim_start().starts_with('{') {
        return Err(unsupported(&paper.path, "Yarn 6"));
    }
    // Both formats begin with a remark, and only the old one has a number there.
    let mut remarks = text.lines().take_while(|line| line.starts_with('#'));
    let is_old = remarks.any(|line| line.contains("yarn lockfile v1"));
    let yarn = if is_old || !text.contains("__metadata") {
        let locked = classic(text).map_err(|line| unreadable(&paper.path, line))?;
        Yarn {
            locked,
            parts: None,
        }
    } else {
        berry(paper, text)?
    };
    Ok(Box::new(yarn))
}

fn berry(paper: &Paper, text: &str) -> Result<Yarn, Trouble> {
    let documents = yaml::read(paper, text, MOST_MARKS)?;
    let [file] = &documents[..] else {
        return Err(unreadable(&paper.path, 1));
    };
    let format = file.get("__metadata").get("version").text();
    let format = format.and_then(|number| number.parse::<u32>().ok());
    let format = format.ok_or_else(|| unreadable(&paper.path, 1))?;
    if format > NEWEST_FORMAT {
        let written_by = format!("Yarn, version {format}");
        return Err(unsupported(&paper.path, &written_by));
    }
    let entries = file.entries().iter();
    let entries = entries.filter(|(key, _)| key != "__metadata");
    let locked: Vec<Locked> = entries
        .map(|(key, entry)| berry_entry(key, entry))
        .collect();
    let parts = locked.iter().filter_map(|one| one.folder.clone());
    Ok(Yarn {
        parts: Some(parts.collect()),
        locked,
    })
}

/// The wishes are in the name of the entry, and `resolution` says what it is,
/// such as `react@npm:19.2.0` or `@shop/till@workspace:packages/till`.
fn berry_entry(key: &str, entry: &Yaml) -> Locked {
    let wishes = key.split(',').map(|wish| wish.trim().to_owned());
    let resolution = entry.get("resolution").text().unwrap_or(key);
    let (name, place) = split(resolution);
    let folder = place.strip_prefix("workspace:");
    // Archives also count as files, but no folder does.
    let is_archive = |place: &str| {
        let file = place.split("::").next().unwrap_or_default();
        file.ends_with(".tgz") || file.ends_with(".tar.gz")
    };
    let own = folder.is_some()
        || place.starts_with("link:")
        || place.starts_with("portal:")
        || (place.starts_with("file:") && !is_archive(place));
    let needs = entry.get("dependencies").entries().iter();
    let needs = needs.filter_map(|(name, wanted)| Some((name.clone(), wanted.text()?.to_owned())));
    Locked {
        wishes: wishes.collect(),
        name: name.to_owned(),
        version: entry.get("version").text().map(str::to_owned),
        origin: origin_of(place),
        systems: systems_of(entry.get("conditions").text().unwrap_or_default()),
        own,
        folder: folder.map(|path| follow("", path).unwrap_or_else(|| path.to_owned())),
        needs: needs.collect(),
    }
}

fn origin_of(place: &str) -> Option<Origin> {
    // `patch:` is a package from somewhere else with a small change. Signs in
    // the inner address are written in another way there.
    let inner = place.strip_prefix("patch:").map(|inner| split(inner).1);
    let place = inner.unwrap_or(place);
    if place.starts_with("npm:") || place.starts_with("npm%3A") {
        return Some(Origin::Registry);
    }
    if place.contains("#commit=") {
        return Some(Origin::Git);
    }
    origin(place)
}

/// `os=darwin & cpu=arm64` or `(os=linux | os=darwin) & !cpu=x64`.
fn systems_of(conditions: &str) -> Systems {
    if conditions.len() > LONGEST_CONDITION {
        return Systems::default();
    }
    let words = conditions.split(['&', '|', '(', ')', ' ']);
    let names = words.filter_map(|word| match word.strip_prefix("!os=") {
        Some(name) => Some(format!("!{name}")),
        None => word.strip_prefix("os=").map(str::to_owned),
    });
    Systems::of_npm(&names.collect::<Vec<_>>())
}

/// The format of Yarn 1, or the line that cannot be read:
///
/// ```text
/// chalk@^4.1.0, "chalk@npm:chalk@^4.1.2":
///   version "4.1.2"
///   dependencies:
///     ansi-styles "^4.1.0"
/// ```
fn classic(text: &str) -> Result<Vec<Locked>, usize> {
    let mut locked: Vec<Locked> = Vec::new();
    let mut in_needs = false;
    for (at, line) in text.lines().enumerate() {
        let number = at + 1;
        let rest = line.trim_start_matches(' ');
        if rest.trim_end().is_empty() || rest.starts_with('#') {
            continue;
        }
        let words = words(rest.trim_end()).ok_or(number)?;
        match (line.len() - rest.len(), locked.last_mut()) {
            (0, _) if rest.trim_end().ends_with(':') => {
                let first = words.first().ok_or(number)?;
                locked.push(Locked {
                    name: real_name(first).to_owned(),
                    // For a folder or an archive there is no address below.
                    own: is_folder(first),
                    wishes: words,
                    ..Locked::default()
                });
                in_needs = false;
            }
            (2, Some(one)) => match &words[..] {
                [field] => in_needs = field == "dependencies" || field == "optionalDependencies",
                [field, value] => {
                    in_needs = false;
                    match field.as_str() {
                        "version" => one.version = Some(value.clone()),
                        "resolved" => {
                            one.origin = origin(value);
                            one.own = false;
                        }
                        _ => {}
                    }
                }
                _ => return Err(number),
            },
            (4, Some(one)) => match &words[..] {
                [name, wanted] if in_needs => one.needs.push((name.clone(), wanted.clone())),
                [_, _] => {}
                _ => return Err(number),
            },
            _ => return Err(number),
        }
    }
    Ok(locked)
}

fn is_folder(wish: &str) -> bool {
    let (_, wanted) = split(wish);
    ["file:", "link:", "./", "../", "/"]
        .iter()
        .any(|start| wanted.starts_with(start))
}

/// The words of a line, with and without quotes. A colon at the end belongs to
/// none of them. `None` if a quote never ends, or if there are more words than
/// commas could part: a name and its value need no comma.
fn words(line: &str) -> Option<Vec<String>> {
    let most = line.matches(',').count() + 2;
    let mut words = Vec::new();
    let mut rest = line;
    loop {
        rest = rest.trim_start_matches([' ', ',']);
        if rest.is_empty() || rest == ":" {
            return Some(words);
        }
        if words.len() == most {
            return None;
        }
        if let Some(quoted) = rest.strip_prefix('"') {
            let (word, after) = quoted.split_once('"')?;
            words.push(word.to_owned());
            rest = after;
        } else {
            let end = rest.find([' ', ',']).unwrap_or(rest.len());
            let word = &rest[..end];
            rest = &rest[end..];
            let word = if rest.is_empty() {
                word.strip_suffix(':').unwrap_or(word)
            } else {
                word
            };
            words.push(word.to_owned());
        }
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;

    #[test]
    fn takes_the_lines_of_yarn_1_apart() {
        for (line, expected) in [
            ("chalk@^4.1.0:", vec!["chalk@^4.1.0"]),
            (
                r#""@a/b@^1", "@a/b@>=1 <3", c@2:"#,
                vec!["@a/b@^1", "@a/b@>=1 <3", "c@2"],
            ),
            (r#""@a/b@^1":"#, vec!["@a/b@^1"]),
            (r#"version "4.1.2""#, vec!["version", "4.1.2"]),
            (r#""@a/b" "^1.0.0""#, vec!["@a/b", "^1.0.0"]),
            (
                "integrity sha512-a+b/c==",
                vec!["integrity", "sha512-a+b/c=="],
            ),
            ("dependencies:", vec!["dependencies"]),
        ] {
            assert_eq!(words(line).unwrap(), expected, "{line}");
        }
        assert_eq!(words(r#"version "4.1"#), None);
        // Only commas are counted before a file is taken apart.
        assert_eq!(words("a b c"), None);
        assert_eq!(words(&"a ".repeat(100_000)), None);
    }

    #[test]
    fn names_the_line_of_yarn_1_that_it_cannot_read() {
        let start = "a@^1:\n  version \"1.0.0\"\n";
        for (rest, line) in [
            ("<<<<<<< HEAD\n", 3),
            ("  one two three\n", 3),
            ("   odd \"1\"\n", 3),
            ("  dependencies:\n    b\n", 4),
        ] {
            assert_eq!(classic(&format!("{start}{rest}")), Err(line), "{rest}");
        }
        assert_eq!(classic("  version \"1.0.0\"\n"), Err(1));
        assert_eq!(classic("# yarn lockfile v1\n\n\n"), Ok(Vec::new()));
    }

    #[test]
    fn reads_the_systems_of_a_package() {
        let only = |text: &str| -> Vec<String> { systems_of(text).only.into_iter().collect() };
        assert_eq!(only("os=darwin & cpu=arm64"), ["macos"]);
        assert_eq!(
            only("(os=linux | os=win32) & cpu=x64"),
            ["linux", "windows"]
        );
        assert!(only("cpu=x64").is_empty());
        assert!(only(&"os=linux | ".repeat(1000)).is_empty());
        let except = systems_of("!os=win32").except;
        assert_eq!(except.iter().collect::<Vec<_>>(), ["windows"]);
    }

    #[test]
    fn knows_where_a_package_is_from() {
        for (place, origin) in [
            ("npm:19.2.0", Some(Origin::Registry)),
            (
                "npm:1.0.0::__archiveUrl=https%3A%2F%2Fa.b",
                Some(Origin::Registry),
            ),
            (
                "patch:typescript@npm%3A^5.9.0#optional!builtin<compat/typescript>",
                Some(Origin::Registry),
            ),
            ("https://github.com/a/b.git#commit=1f", Some(Origin::Git)),
            ("file:./a.tgz::hash=1f&locator=shop", Some(Origin::File)),
            ("https://a.b/c.tgz", None),
        ] {
            assert_eq!(origin_of(place), origin, "{place}");
        }
    }
}
