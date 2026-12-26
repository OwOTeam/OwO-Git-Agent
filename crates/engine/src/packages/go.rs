//! `go.mod`, `go.sum` and `go.work`. There is no lock file: `go.mod` has the
//! versions itself. See <https://go.dev/ref/mod>.

use std::collections::{HashMap, HashSet};

use owo_git_domain::packages::files::{GO_WORK, follow, name_of};
use owo_git_domain::packages::go::{Module, Replace, Require, With, is_partial, list, release};
use owo_git_domain::packages::{Kind, List, Trouble, cut};

use super::{Draft, Found, Lock, Paper, Room, text_of, trouble, unreadable};
use crate::error::EngineError;

/// Ends of lines. The largest real files have a few thousand.
const MARKS: &[u8] = b"\n";
const MOST_MARKS: usize = 200_000;

/// What a `go.mod` or a `go.work` says.
#[derive(Debug, Default, PartialEq, Eq)]
struct File {
    module: Module,
    /// The folders of the modules that work together.
    uses: Vec<String>,
}

/// One `go.mod`, or a `go.work`.
pub(super) struct Part {
    folder: String,
    path: String,
    file: Result<File, Trouble>,
    /// The `go.sum` beside it, but only if something may be missing without it.
    sum: Option<(String, Result<HashSet<String>, Trouble>)>,
}

/// The modules of a `go.work` are one group, as they are built together and
/// share the versions. Every other module stands alone.
pub(super) fn drafts(parts: Vec<Part>) -> Vec<Draft> {
    let (mut works, modules): (Vec<Part>, Vec<Part>) = parts
        .into_iter()
        .partition(|one| name_of(&one.path) == GO_WORK);
    let all: HashSet<String> = modules.iter().map(|one| one.folder.clone()).collect();
    let modules = modules.into_iter();
    let mut modules: HashMap<String, Part> =
        modules.map(|part| (part.folder.clone(), part)).collect();
    let mut drafts = Vec::new();
    // Go takes the nearest one, so the ones further down choose first.
    works.sort_by_key(|work| std::cmp::Reverse(work.folder.len()));
    for work in works {
        let files = vec![work.path.clone()];
        match work.file {
            Ok(file) => {
                let mut parts = Vec::new();
                let mut missing = None;
                for used in &file.uses {
                    match follow(&work.folder, used).filter(|folder| all.contains(folder)) {
                        // Another `go.work` can already have it.
                        Some(folder) => parts.extend(modules.remove(&folder)),
                        None => missing = missing.or(Some(used)),
                    }
                }
                let mut draft = draft(work.folder, files, parts, &file.module.replaces);
                if let Some(missing) = missing {
                    let error = EngineError::new("packages_part_missing", cut(missing));
                    draft.troubles.push(trouble(&work.path, error));
                }
                drafts.push(draft);
            }
            Err(trouble) => {
                let mut draft = draft(work.folder, files, Vec::new(), &[]);
                draft.troubles.push(trouble);
                drafts.push(draft);
            }
        }
    }
    let alone = modules.into_values();
    drafts.extend(alone.map(|part| draft(part.folder.clone(), Vec::new(), vec![part], &[])));
    drafts
}

pub(super) fn read(found: Found, room: &mut Room) -> Part {
    let file = read_file(&found.manifest);
    // Only older files leave something out, and only then `go.sum` matters.
    let is_partial = file
        .as_ref()
        .is_ok_and(|file| is_partial(&file.module, None));
    let sum = match found.locks.into_iter().next() {
        Some(Lock::Paper(_, paper)) if is_partial => {
            let summed = read_sum(&paper, room);
            Some((paper.path, summed))
        }
        _ => None,
    };
    Part {
        folder: found.folder,
        path: found.manifest.path,
        file,
        sum,
    }
}

fn draft(folder: String, files: Vec<String>, parts: Vec<Part>, replaces: &[Replace]) -> Draft {
    let mut files = files;
    let mut troubles = Vec::new();
    let mut modules = Vec::new();
    for part in parts {
        let module = match part.file {
            Ok(file) => file.module,
            Err(trouble) => {
                files.push(part.path);
                troubles.push(trouble);
                continue;
            }
        };
        let mut sum = None;
        if let Some((path, read)) = part.sum {
            files.push(path);
            match read {
                Ok(read) => sum = Some(read),
                Err(trouble) => troubles.push(trouble),
            }
        }
        if is_partial(&module, sum.as_ref()) {
            let error = EngineError::code("packages_incomplete");
            troubles.push(trouble(&part.path, error));
        }
        files.push(part.path);
        modules.push(module);
    }
    // The manifest comes first, and there is always one.
    files.sort_by_key(|path| (name_of(path) != GO_WORK, name_of(path) != "go.mod"));
    let list: List = list(&modules, replaces);
    Draft {
        kind: Kind::Go,
        folder,
        files,
        has_lock: !list.is_empty(),
        list,
        troubles,
    }
}

fn read_file(paper: &Paper) -> Result<File, Trouble> {
    let text = text_of(paper, MARKS, MOST_MARKS)?;
    parse(text).map_err(|line| unreadable(&paper.path, line))
}

/// Lines such as `golang.org/x/text v0.31.0/go.mod h1:…`. The ones without
/// `/go.mod` stand for code that is used, or was once.
fn read_sum(paper: &Paper, room: &mut Room) -> Result<HashSet<String>, Trouble> {
    let text = room.text_of(paper, MARKS, MOST_MARKS)?;
    let mut summed = HashSet::new();
    for (at, line) in text.lines().enumerate() {
        let mut words = line.split_whitespace();
        match (words.next(), words.next(), words.next()) {
            (None, _, _) => {}
            (Some(path), Some(version), Some(_)) => {
                if !version.ends_with("/go.mod") {
                    summed.insert(path.to_owned());
                }
            }
            _ => return Err(unreadable(&paper.path, at + 1)),
        }
    }
    Ok(summed)
}

/// The error is the line that cannot be read.
fn parse(text: &str) -> Result<File, usize> {
    let mut file = File::default();
    // The word before an open bracket, which counts for all lines in there.
    let mut open: Option<String> = None;
    let mut last = 1;
    for (at, line) in text.lines().enumerate() {
        last = at + 1;
        let (words, remark) = words(line).ok_or(last)?;
        let words: Vec<&str> = words.iter().map(String::as_str).collect();
        match (&open, &words[..]) {
            (_, []) => {}
            (Some(_), [")"]) => open = None,
            (Some(word), rest) => file.add(word, rest, remark).ok_or(last)?,
            (None, [word, "("]) => open = Some((*word).to_owned()),
            (None, [_, "(", ")"]) => {}
            (None, [word, rest @ ..]) => file.add(word, rest, remark).ok_or(last)?,
        }
    }
    match open {
        Some(_) => Err(last),
        None => Ok(file),
    }
}

impl File {
    /// `None` if the line is not what the word asks for. Other words say nothing
    /// about modules in use, but the mark of a conflict is no word.
    fn add(&mut self, word: &str, rest: &[&str], remark: &str) -> Option<()> {
        let module = &mut self.module;
        match (word, rest) {
            ("module", [path]) => module.path = Some((*path).to_owned()),
            ("go", [version]) => module.go = release(version),
            ("require", [path, version]) => module.requires.push(Require {
                path: (*path).to_owned(),
                version: (*version).to_owned(),
                indirect: is_indirect(remark),
            }),
            ("replace", [path, "=>", with @ ..]) => {
                module.replaces.push(replace(path, None, with)?);
            }
            ("replace", [path, version, "=>", with @ ..]) => {
                module.replaces.push(replace(path, Some(*version), with)?);
            }
            ("tool", [path]) => module.tools.push((*path).to_owned()),
            ("use", [folder]) => self.uses.push((*folder).to_owned()),
            ("module" | "go" | "require" | "replace" | "tool" | "use", _) => return None,
            _ => return word.chars().all(char::is_alphabetic).then_some(()),
        }
        Some(())
    }
}

fn replace(path: &str, version: Option<&str>, with: &[&str]) -> Option<Replace> {
    let with = match with {
        [path, version] => With::Module {
            path: (*path).to_owned(),
            version: (*version).to_owned(),
        },
        [_] => With::Folder,
        _ => return None,
    };
    Some(Replace {
        path: path.to_owned(),
        version: version.map(str::to_owned),
        with,
    })
}

/// `// indirect`, also with more after a semicolon, as Go reads it.
fn is_indirect(remark: &str) -> bool {
    let first = remark.split_whitespace().next();
    first == Some("indirect;") || remark.trim() == "indirect"
}

/// The words of a line and its remark. `None` if a quote never ends.
fn words(line: &str) -> Option<(Vec<String>, &str)> {
    let mut words = Vec::new();
    let mut rest = line.trim();
    while let Some(first) = rest.chars().next() {
        if let Some(remark) = rest.strip_prefix("//") {
            return Some((words, remark));
        }
        let end = match first {
            '(' | ')' | ',' => 1,
            '"' | '`' => {
                let end = rest[1..].find(first)? + 2;
                words.push(rest[1..end - 1].to_owned());
                rest = rest[end..].trim_start();
                continue;
            }
            _ => end_of_word(rest),
        };
        words.push(rest[..end].to_owned());
        rest = rest[end..].trim_start();
    }
    Some((words, ""))
}

fn end_of_word(text: &str) -> usize {
    let is_end = |letter: char| letter.is_whitespace() || matches!(letter, '(' | ')' | ',');
    let end = text.find(is_end).unwrap_or(text.len());
    // A remark needs no space in front of it.
    text[..end].find("//").unwrap_or(end)
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;

    #[test]
    fn reads_every_form_of_a_line() {
        let file = parse(
            r#"// Deprecated: use another one.
module "example.com/shop"

go 1.26.0
toolchain go1.26.2

require github.com/spf13/cobra v1.10.2
require (
	golang.org/x/text v0.31.0 // indirect
	golang.org/x/net v0.47.0 // indirect; for the tests
	golang.org/x/sys v0.38.0 // not indirect
	`example.com/odd` v1.0.0//indirect
)
exclude golang.org/x/net v0.1.0
retract [v1.0.0, v1.0.5] // broken
tool golang.org/x/tools/cmd/stringer
godebug (
	default=go1.21
)
replace example.com/odd => ../odd
replace(
	golang.org/x/net v0.47.0 => example.com/net v0.48.0
)
ignore ()
"#,
        )
        .unwrap();
        let module = file.module;
        assert_eq!(module.path.as_deref(), Some("example.com/shop"));
        assert_eq!(module.go, Some((1, 26)));
        let requires = module.requires.iter();
        let requires: Vec<_> = requires
            .map(|one| (one.path.as_str(), one.indirect))
            .collect();
        assert_eq!(
            requires,
            [
                ("github.com/spf13/cobra", false),
                ("golang.org/x/text", true),
                ("golang.org/x/net", true),
                ("golang.org/x/sys", false),
                ("example.com/odd", true),
            ]
        );
        assert_eq!(module.tools, ["golang.org/x/tools/cmd/stringer"]);
        assert_eq!(module.replaces.len(), 2);
        assert_eq!(module.replaces[0].with, With::Folder);
        assert_eq!(module.replaces[1].version.as_deref(), Some("v0.47.0"));
        let work = parse("go 1.26\nuse ./a\nuse (\n\t.\n\t\"../b\"\n)\n").unwrap();
        assert_eq!(work.uses, ["./a", ".", "../b"]);
    }

    #[test]
    fn names_the_line_that_it_cannot_read() {
        for (text, line) in [
            ("module a.b/c\nrequire a.b/d\n", 2),
            ("require (\n\ta.b/c v1.0.0\n", 2),
            ("require (\n\ta.b/c\n)\n", 2),
            ("module \"a.b\n", 1),
            ("replace a.b/c ../c\n", 1),
            ("replace a.b/c => \n", 1),
            ("require a.b/c v1.0.0\n<<<<<<< HEAD\n", 2),
        ] {
            assert_eq!(parse(text), Err(line), "{text}");
        }
        assert_eq!(parse(""), Ok(File::default()));
    }
}
