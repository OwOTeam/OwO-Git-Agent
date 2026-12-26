//! `go.mod`, `go.sum` and `go.work`. There is no lock file: `go.mod` has the
//! versions itself. See <https://go.dev/ref/mod>.

use std::collections::{HashMap, HashSet};

use owo_git_domain::packages::files::{GO_WORK, follow, name_of};
use owo_git_domain::packages::go::{Module, Replace, Require, With, is_partial, list, release};
use owo_git_domain::packages::{Budget, Kind, Text, Trouble};

use super::allowance::Allowance;
use super::{
    Draft, Found, Lock, MOST_IN_MANIFEST, Paper, Room, not_over, text_of, trouble, unreadable,
};
use crate::error::EngineError;

/// Ends of lines. The largest real files have a few thousand.
const MARKS: &[u8] = b"\n";
const MOST_MARKS: usize = 200_000;

/// Modules of a `go.work` that are looked for. More are never read.
const MOST_USED: usize = 500;

/// What a `go.mod` or a `go.work` says.
#[derive(Debug, Default, PartialEq, Eq)]
struct File {
    module: Module,
    /// The folders of the modules that work together.
    uses: Vec<Text>,
}

/// One `go.mod`, or a `go.work`.
pub(super) struct Part {
    folder: String,
    path: String,
    file: Result<File, Trouble>,
    /// The `go.sum` beside it, but only if something may be missing without it.
    sum: Option<(String, Result<HashSet<Text>, Trouble>)>,
}

/// The modules of a `go.work` are one group, as they are built together and
/// share the versions. Every other module stands alone.
pub(super) fn drafts(parts: Vec<Part>, work: &mut Allowance) -> Vec<Draft> {
    let (mut works, modules): (Vec<Part>, Vec<Part>) = parts
        .into_iter()
        .partition(|one| name_of(&one.path) == GO_WORK);
    let all: HashSet<String> = modules.iter().map(|one| one.folder.clone()).collect();
    let modules = modules.into_iter();
    let mut modules: HashMap<String, Part> =
        modules.map(|part| (part.folder.clone(), part)).collect();
    let mut drafts = Vec::new();
    // Go takes the nearest one, so the ones further down choose first.
    works.sort_by_key(|one| std::cmp::Reverse(one.folder.len()));
    for one in works {
        let mut found = Draft::new(Kind::Go, one.folder, vec![one.path]);
        let file = match one.file {
            Ok(file) => file,
            Err(trouble) => {
                found.troubles.push(trouble);
                drafts.push(found);
                continue;
            }
        };
        let (folders, checked) = work.spend(|budget| {
            let folders = folders(&found.folder, &file.uses, budget);
            (folders, not_over(&found.files[0], budget))
        });
        found.troubles.extend(checked.err());
        let mut parts = Vec::new();
        let mut missing = file.uses.get(MOST_USED);
        for (used, folder) in file.uses.iter().zip(folders) {
            match folder.filter(|folder| all.contains(folder)) {
                // Another `go.work` can already have it.
                Some(folder) => parts.extend(modules.remove(&folder)),
                None => missing = missing.or(Some(used)),
            }
        }
        if let Some(missing) = missing {
            let error = EngineError::new("packages_part_missing", Text::cut(missing).as_str());
            found.troubles.push(trouble(&found.files[0], error));
        }
        drafts.push(draft(found, parts, &file.module.replaces, work));
    }
    for part in modules.into_values() {
        let alone = Draft::new(Kind::Go, part.folder.clone(), Vec::new());
        drafts.push(draft(alone, vec![part], &[], work));
    }
    drafts
}

/// Where the lines of a `go.work` lead. `None` for a folder outside of the
/// project.
fn folders(from: &str, uses: &[Text], budget: &Budget) -> Vec<Option<String>> {
    let uses = budget.each(uses).take(MOST_USED);
    let folders = uses.map(|used| {
        // Both paths are taken apart, name by name.
        budget.spend(from.len() + used.len());
        follow(from, used)
    });
    folders.collect()
}

pub(super) fn read(found: Found, room: &mut Room, budget: &Budget) -> Part {
    let file = read_file(&found.manifest, budget);
    // Only older files leave something out, and only then `go.sum` matters.
    let is_partial = file
        .as_ref()
        .is_ok_and(|file| is_partial(&file.module, None));
    let sum = match found.locks.into_iter().next() {
        Some(Lock::Paper(_, paper)) if is_partial => {
            let summed = read_sum(&paper, room, budget);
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

fn draft(mut draft: Draft, parts: Vec<Part>, replaces: &[Replace], work: &mut Allowance) -> Draft {
    let mut modules = Vec::new();
    for part in parts {
        let module = match part.file {
            Ok(file) => file.module,
            Err(trouble) => {
                draft.files.push(part.path);
                draft.troubles.push(trouble);
                continue;
            }
        };
        let mut sum = None;
        if let Some((path, read)) = part.sum {
            draft.files.push(path);
            match read {
                Ok(read) => sum = Some(read),
                Err(trouble) => draft.troubles.push(trouble),
            }
        }
        if is_partial(&module, sum.as_ref()) {
            let error = EngineError::code("packages_incomplete");
            draft.troubles.push(trouble(&part.path, error));
        }
        draft.files.push(part.path);
        modules.push(module);
    }
    // The manifest comes first, and there is always one.
    let order = |path: &String| (name_of(path) != GO_WORK, name_of(path) != "go.mod");
    draft.files.sort_by_key(order);
    draft.fill(work, |budget| list(&modules, replaces, budget));
    draft.has_lock = !draft.packages.is_empty();
    draft
}

fn read_file(paper: &Paper, budget: &Budget) -> Result<File, Trouble> {
    let text = text_of(paper, MARKS, MOST_IN_MANIFEST, budget)?;
    let file = parse(text, budget);
    not_over(&paper.path, budget)?;
    file.map_err(|line| unreadable(&paper.path, line))
}

/// Lines such as `golang.org/x/text v0.31.0/go.mod h1:…`. The ones without
/// `/go.mod` stand for code that is used, or was once.
fn read_sum(paper: &Paper, room: &mut Room, budget: &Budget) -> Result<HashSet<Text>, Trouble> {
    let text = room.text_of(paper, MARKS, MOST_MARKS, budget)?;
    let mut summed = HashSet::new();
    for (at, line) in budget.each(text.lines().enumerate()) {
        let mut words = line.split_whitespace();
        match (words.next(), words.next(), words.next()) {
            (None, _, _) => {}
            (Some(path), Some(version), Some(_)) => {
                if !version.ends_with("/go.mod") {
                    summed.insert(budget.text(path));
                }
            }
            _ => return Err(unreadable(&paper.path, at + 1)),
        }
    }
    not_over(&paper.path, budget)?;
    Ok(summed)
}

/// The error is the line that cannot be read.
fn parse(text: &str, budget: &Budget) -> Result<File, usize> {
    let mut file = File::default();
    // The word before an open bracket, which counts for all lines in there.
    let mut open: Option<&str> = None;
    let mut last = 1;
    for (at, line) in budget.each(text.lines().enumerate()) {
        last = at + 1;
        let (words, remark) = words(line).ok_or(last)?;
        let read = match (open, &words[..]) {
            (_, []) | (None, [_, "(", ")"]) => Some(()),
            (Some(_), [")"]) => {
                open = None;
                Some(())
            }
            // Looked at only once, as thousands of lines can follow.
            (None, [word, "("]) => {
                open = Some(word);
                is_word(word).then_some(())
            }
            (Some(word), rest) => file.add(word, rest, remark, budget),
            (None, [word, rest @ ..]) => {
                let read = file.add(word, rest, remark, budget);
                read.filter(|()| is_word(word))
            }
        };
        read.ok_or(last)?;
    }
    match open {
        Some(_) => Err(last),
        None => Ok(file),
    }
}

/// The mark of a conflict is none.
fn is_word(text: &str) -> bool {
    text.chars().all(char::is_alphabetic)
}

impl File {
    /// `None` if the line is not what the word asks for. Other words say nothing
    /// about modules in use.
    fn add(&mut self, word: &str, rest: &[&str], remark: &str, budget: &Budget) -> Option<()> {
        let module = &mut self.module;
        match (word, rest) {
            ("module", [path]) => module.path = Some(budget.text(path)),
            ("go", [version]) => module.go = release(version),
            ("require", [path, version]) => module.requires.push(Require {
                path: budget.text(path),
                version: budget.text(version),
                indirect: is_indirect(remark),
            }),
            ("replace", [path, "=>", with @ ..]) => {
                module.replaces.push(replace(path, None, with, budget)?);
            }
            ("replace", [path, version, "=>", with @ ..]) => {
                module
                    .replaces
                    .push(replace(path, Some(*version), with, budget)?);
            }
            ("tool", [path]) => module.tools.push(budget.text(path)),
            ("use", [folder]) => self.uses.push(budget.whole(folder)),
            ("module" | "go" | "require" | "replace" | "tool" | "use", _) => return None,
            _ => {}
        }
        Some(())
    }
}

fn replace(path: &str, version: Option<&str>, with: &[&str], budget: &Budget) -> Option<Replace> {
    let with = match with {
        [path, version] => With::Module {
            path: budget.text(path),
            version: budget.text(version),
        },
        [_] => With::Folder,
        _ => return None,
    };
    Some(Replace {
        path: budget.text(path),
        version: version.map(|version| budget.text(version)),
        with,
    })
}

/// `// indirect`, also with more after a semicolon, as Go reads it.
fn is_indirect(remark: &str) -> bool {
    let first = remark.split_whitespace().next();
    first == Some("indirect;") || remark.trim() == "indirect"
}

/// The words of a line and its remark. `None` if a quote never ends.
fn words(line: &str) -> Option<(Vec<&str>, &str)> {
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
                words.push(&rest[1..end - 1]);
                rest = rest[end..].trim_start();
                continue;
            }
            _ => end_of_word(rest),
        };
        words.push(&rest[..end]);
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

    fn parse(text: &str) -> Result<File, usize> {
        super::parse(text, &Budget::default())
    }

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
