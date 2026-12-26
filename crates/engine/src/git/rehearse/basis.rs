//! What a command depends on. The user agrees to a command and to what it does
//! at that moment. If anything of this is different afterwards, it is not the
//! same any more, even if the words are.

use base64::Engine;
use base64::engine::general_purpose::URL_SAFE_NO_PAD;
use owo_git_domain::git_command::{Operation, parts};
use owo_git_domain::trial;
use sha2::{Digest, Sha256};

use super::ignored::reaches_files;
use crate::error::Result;
use crate::git::Git;

/// A command with more names than this depends on every branch and tag.
const MOST_NAMES: usize = 40;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct Needs {
    /// Every branch and tag, and not only those that are named.
    all_refs: bool,
    stashes: bool,
    /// What is staged, with the content.
    index: bool,
    /// Which files are changed or new.
    names: bool,
    /// What is in the changed files.
    contents: bool,
}

fn needs(operation: Operation, args: &[String]) -> Needs {
    let nothing = Needs {
        all_refs: false,
        stashes: false,
        index: false,
        names: false,
        contents: false,
    };
    let files = Needs {
        index: true,
        names: true,
        contents: true,
        ..nothing
    };
    let rest = parts(args).map_or(&[][..], |parts| parts.rest);
    let name = parts(args).map_or("", |parts| parts.name);
    let has = |options: &[&str]| rest.iter().any(|word| options.contains(&word.as_str()));
    // It takes up something that is half done, and what is staged decides.
    if has(&["--continue", "--skip", "--abort", "--quit"]) {
        return files;
    }
    match operation {
        Operation::Fetch | Operation::Pull | Operation::Push => Needs {
            all_refs: true,
            ..nothing
        },
        Operation::Commit => {
            let read = trial::read(name, rest);
            let only_staged = read.is_some_and(|read| {
                let whole = ["--all", "--only", "--include", "--pathspec-from-file"];
                let more = read.letters.contains(['a', 'i', 'o'])
                    || read.options.iter().any(|option| whole.contains(option));
                read.words.is_empty() && !more
            });
            if only_staged {
                Needs {
                    index: true,
                    ..nothing
                }
            } else {
                files
            }
        }
        Operation::Stage | Operation::Files => Needs {
            index: true,
            names: true,
            ..nothing
        },
        Operation::Stash => Needs {
            stashes: true,
            names: true,
            ..nothing
        },
        // These throw something away.
        Operation::Reset if !has(&["--hard", "--merge", "--keep"]) => Needs {
            index: true,
            ..nothing
        },
        Operation::Switch if !throws_away(rest) => nothing,
        Operation::Reset | Operation::Switch | Operation::Restore | Operation::Clean => files,
        Operation::Merge | Operation::Rebase | Operation::Pick | Operation::Revert => nothing,
        Operation::Branch | Operation::Tag => nothing,
        Operation::Other => Needs {
            all_refs: true,
            stashes: true,
            ..files
        },
    }
}

fn throws_away(rest: &[String]) -> bool {
    let options = ["--force", "--discard-changes", "--merge", "--conflict"];
    rest.iter().any(|word| {
        options.iter().any(|option| word.starts_with(option))
            || (word.starts_with('-') && !word.starts_with("--") && word.contains(['f', 'm']))
    })
}

impl Git {
    pub async fn basis(&self, operation: Operation, args: &[String]) -> Result<String> {
        let needs = needs(operation, args);
        let mut digest = Sha256::new();
        let mut note = |bytes: &[u8]| {
            // With the length, so that nothing can move from one to the next.
            digest.update((bytes.len() as u64).to_le_bytes());
            digest.update(bytes);
        };
        let branch = self.run(&["symbolic-ref", "--quiet", "HEAD"]).await;
        note(&branch.unwrap_or_default());
        note(self.head().await.unwrap_or_default().as_bytes());

        let mut names: Vec<&str> = Vec::new();
        for word in parts(args).map_or(&[][..], |parts| parts.rest) {
            let word = word
                .split_once('=')
                .map_or(word.as_str(), |(_, value)| value);
            names.extend(word.split("..").map(|name| name.trim_matches(['.', '^'])));
        }
        names.push("@{upstream}");
        for name in names.iter().take(MOST_NAMES) {
            let known = !name.is_empty() && !name.starts_with('-');
            let found = match known {
                true => self.run(&["rev-parse", "--verify", "--quiet", name]).await,
                false => Ok(Vec::new()),
            };
            note(&found.unwrap_or_default());
        }
        let mut questions: Vec<&[&str]> = Vec::new();
        if needs.all_refs || names.len() > MOST_NAMES {
            let all = ["refs/heads", "refs/remotes", "refs/tags"];
            let format = "--format=%(objectname) %(refname)";
            note(
                &self
                    .run(&[&["for-each-ref", format], &all[..]].concat())
                    .await?,
            );
        }
        if needs.stashes {
            questions.push(&["stash", "list", "--format=%H"]);
        }
        if needs.index {
            questions.push(&["diff", "--no-ext-diff", "--cached", "--raw", "--no-abbrev"]);
        }
        if needs.names {
            questions.push(&["status", "--porcelain=v1", "-z"]);
        }
        if needs.contents {
            questions.push(&[
                "diff",
                "--no-ext-diff",
                "--no-textconv",
                "--full-index",
                "--unified=0",
            ]);
        }
        if reaches_files(operation) {
            // A new one can be in the way by now, and so can new work in a
            // submodule. No backup has any of it.
            note(self.only_here().await?.join("\0").as_bytes());
            note(self.repositories_apart().await?.join("\0").as_bytes());
            let submodules = self.noted_submodules().await?;
            let inside = self.lost_in(submodules.iter()).await?;
            note([inside.work, inside.ignored].concat().join("\0").as_bytes());
        }
        if operation == Operation::Pull {
            // What is there by now comes along, too.
            let before = self.moment().await?;
            let (now, _) = self.fetched(&[], None, &before).await?;
            for pointer in now.pointers {
                note(pointer.name.as_bytes());
                note(pointer.commit.as_bytes());
            }
        }
        for question in questions {
            note(&self.run(question).await?);
        }
        Ok(URL_SAFE_NO_PAD.encode(digest.finalize()))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn asks_only_for_what_the_command_depends_on() {
        let of = |operation, line: &str| {
            let args: Vec<String> = line.split(' ').map(str::to_owned).collect();
            needs(operation, &args)
        };
        // Others go on working in the same folder, and that does not matter.
        for (operation, line) in [
            (Operation::Merge, "merge topic"),
            (Operation::Commit, "commit -m x"),
            (Operation::Switch, "switch topic"),
            (Operation::Reset, "reset --soft HEAD~1"),
        ] {
            let needs = of(operation, line);
            assert!(!needs.contents && !needs.names, "{line}");
        }
        // Here it is committed, or lost.
        for (operation, line) in [
            (Operation::Commit, "commit -am x"),
            (Operation::Commit, "commit -m x a.txt"),
            (Operation::Commit, "commit --unknown"),
            (Operation::Switch, "switch -f topic"),
            (Operation::Switch, "switch --discard-changes topic"),
            (Operation::Reset, "reset --hard"),
            (Operation::Restore, "checkout -- a.txt"),
            (Operation::Clean, "clean -fd"),
            (Operation::Merge, "merge --abort"),
        ] {
            assert!(of(operation, line).contents, "{line}");
        }
        assert!(of(Operation::Stash, "stash drop").stashes);
        assert!(of(Operation::Push, "push").all_refs);
    }
}
