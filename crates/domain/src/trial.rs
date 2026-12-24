//! Which commands may be tried out before the user has agreed to them.
//!
//! An agent has written the command. Git can start programs in many ways, such
//! as `--upload-pack`, `-x` and `-s`, it understands shortened options, and
//! `--no-dry-run` takes back a `--dry-run`. So this is a list of what is known
//! to start nothing and to stay inside of the project. Everything else is not
//! tried out, also what a later version of Git adds.

/// Several names or options stand in one text, with spaces between them.
struct Known {
    names: &'static str,
    /// Letters after a single `-`, which can stand together.
    letters: &'static str,
    /// Letters that take the rest of the word, or the next one.
    with_value: &'static str,
    plain: &'static str,
    /// They take what follows `=`, or the next word.
    valued: &'static str,
    /// They take a value only after `=`.
    optional: &'static str,
}

/// Any other name after `-s` is a program called `git-merge-<name>`.
const STRATEGIES: [&str; 6] = ["octopus", "ort", "ours", "recursive", "resolve", "subtree"];
const MOST_WORDS: usize = 2_000;

fn lists(all: &str, wanted: &str) -> bool {
    all.split(' ').any(|one| one == wanted)
}

/// The words of a command that are no options. `None` if there is anything in
/// it that is not on the list.
pub fn words<'a>(name: &str, rest: &'a [String]) -> Option<Vec<&'a str>> {
    let known = KNOWN.iter().find(|known| lists(known.names, name))?;
    if rest.len() > MOST_WORDS {
        return None;
    }
    let by_strategy = matches!(name, "merge" | "rebase");
    let mut others = Vec::new();
    let mut words = rest.iter().map(String::as_str);
    while let Some(word) = words.next() {
        if word == "--" {
            others.extend(words);
            break;
        }
        if word == "-" || !word.starts_with('-') {
            others.push(word);
            continue;
        }
        if word.starts_with("--") {
            let (option, value) = match word.split_once('=') {
                Some((option, value)) => (option, Some(value)),
                None => (word, None),
            };
            let value = match value {
                None if lists(known.plain, option) => continue,
                None if lists(known.valued, option) => words.next()?,
                Some(value) if lists(known.valued, option) || lists(known.optional, option) => {
                    value
                }
                _ => return None,
            };
            if option == "--strategy" && !STRATEGIES.contains(&value) {
                return None;
            }
            continue;
        }
        for (at, letter) in word.char_indices().skip(1) {
            if known.letters.contains(letter) {
                continue;
            }
            if !known.with_value.contains(letter) {
                return None;
            }
            let value = match &word[at + letter.len_utf8()..] {
                "" => words.next()?,
                value => value,
            };
            if letter == 's' && by_strategy && !STRATEGIES.contains(&value) {
                return None;
            }
            break;
        }
    }
    Some(others)
}

/// Whether what Git wrote down about an unfinished rebase starts something as
/// soon as it goes on. `todo` is the list of steps, `strategy` a name.
pub fn goes_on_quietly(todo: &str, strategy: &str) -> bool {
    let starts = |line: &str| matches!(line.split_whitespace().next(), Some("exec" | "x"));
    let strategy = strategy.trim();
    !todo.lines().any(starts) && (strategy.is_empty() || STRATEGIES.contains(&strategy))
}

const KNOWN: &[Known] = &[
    Known {
        names: "add stage",
        letters: "AufNv",
        with_value: "",
        plain: "--all --no-all --update --force --intent-to-add --verbose --renormalize \
            --refresh --ignore-errors --ignore-removal --no-ignore-removal --sparse",
        valued: "--chmod --pathspec-from-file",
        optional: "",
    },
    Known {
        names: "update-index",
        letters: "qz",
        with_value: "",
        plain: "--add --remove --force-remove --refresh --really-refresh --again --stdin \
            --index-info --info-only --cacheinfo --verbose --assume-unchanged \
            --no-assume-unchanged --skip-worktree --no-skip-worktree",
        valued: "--chmod",
        optional: "",
    },
    Known {
        names: "mv",
        letters: "fkv",
        with_value: "",
        plain: "--force --verbose --sparse",
        valued: "",
        optional: "",
    },
    Known {
        names: "rm",
        letters: "frq",
        with_value: "",
        plain: "--force --cached --ignore-unmatch --quiet --sparse",
        valued: "--pathspec-from-file",
        optional: "",
    },
    Known {
        names: "commit",
        letters: "aiqvnos",
        with_value: "mFC",
        plain: "--all --amend --no-edit --allow-empty --allow-empty-message --no-verify \
            --signoff --no-signoff --quiet --verbose --only --include --reset-author \
            --no-gpg-sign --no-post-rewrite --no-status",
        valued: "--message --file --reuse-message --author --date --fixup --squash \
            --trailer --cleanup --pathspec-from-file",
        optional: "",
    },
    Known {
        names: "merge",
        letters: "nqv",
        with_value: "mXFs",
        plain: "--ff --no-ff --ff-only --squash --no-squash --commit --no-commit --no-edit \
            --no-verify --stat --no-stat --quiet --verbose --allow-unrelated-histories \
            --abort --continue --quit --no-gpg-sign --signoff --autostash \
            --no-autostash",
        valued: "--message --strategy --strategy-option --file --into-name --cleanup",
        optional: "",
    },
    Known {
        names: "rebase",
        letters: "fmnqrv",
        with_value: "XCs",
        plain: "--continue --abort --quit --skip --keep-empty --no-keep-empty --autostash \
            --no-autostash --autosquash --no-autosquash --force-rebase --no-ff --root \
            --keep-base --fork-point --no-fork-point --rebase-merges \
            --no-rebase-merges --update-refs --no-update-refs --reset-author-date \
            --ignore-date --committer-date-is-author-date --ignore-whitespace \
            --no-verify --no-gpg-sign --signoff --merge --apply --quiet --verbose \
            --stat --no-stat --reapply-cherry-picks --no-reapply-cherry-picks",
        valued: "--onto --strategy --strategy-option --empty",
        optional: "--rebase-merges",
    },
    Known {
        names: "am",
        letters: "3ckmqsu",
        with_value: "pC",
        plain: "--3way --keep --keep-cr --no-keep-cr --scissors --no-scissors --signoff \
            --quiet --no-verify --message-id --ignore-whitespace --reject --continue \
            --resolved --skip --abort --quit --no-gpg-sign",
        valued: "--patch-format --exclude --include --directory --whitespace",
        optional: "",
    },
    Known {
        names: "cherry-pick revert",
        letters: "nsxr",
        with_value: "mX",
        plain: "--no-commit --no-edit --continue --abort --quit --skip --ff --allow-empty \
            --allow-empty-message --keep-redundant-commits --signoff --no-gpg-sign \
            --reference",
        valued: "--mainline --strategy --strategy-option --cleanup --empty",
        optional: "",
    },
    Known {
        names: "reset",
        letters: "qN",
        with_value: "",
        plain: "--soft --mixed --hard --merge --keep --quiet --intent-to-add --refresh \
            --no-refresh",
        valued: "--pathspec-from-file",
        optional: "",
    },
    Known {
        names: "restore",
        letters: "SWqm",
        with_value: "s",
        plain: "--staged --worktree --quiet --ours --theirs --merge --ignore-unmerged \
            --overlay --no-overlay --no-progress",
        valued: "--source --conflict --pathspec-from-file",
        optional: "",
    },
    Known {
        names: "checkout switch",
        letters: "dfqtlm",
        with_value: "bBcC",
        plain: "--detach --force --discard-changes --quiet --track --no-track --ours \
            --theirs --merge --guess --no-guess --no-progress --ignore-other-worktrees \
            --overlay --no-overlay",
        valued: "--create --force-create --orphan --conflict --pathspec-from-file",
        optional: "--track",
    },
    Known {
        names: "branch",
        letters: "adDmMcCflqrtv",
        with_value: "u",
        plain: "--delete --move --copy --force --track --no-track --unset-upstream --quiet \
            --remotes --create-reflog",
        valued: "--set-upstream-to",
        optional: "--track",
    },
    Known {
        names: "tag",
        letters: "adf",
        with_value: "mF",
        plain: "--annotate --delete --force --no-sign --create-reflog",
        valued: "--message --file --cleanup --trailer",
        optional: "",
    },
    Known {
        names: "stash",
        letters: "ukqaS",
        with_value: "m",
        plain: "--include-untracked --keep-index --no-keep-index --quiet --all --staged \
            --index",
        valued: "--message --pathspec-from-file",
        optional: "",
    },
    Known {
        names: "clean",
        letters: "fdxXq",
        with_value: "e",
        plain: "--force --quiet",
        valued: "--exclude",
        optional: "",
    },
    Known {
        names: "apply",
        letters: "3Rqvz",
        with_value: "pC",
        // Not `--unsafe-paths`, which writes outside of the project.
        plain: "--index --cached --3way --reverse --recount --unidiff-zero \
            --inaccurate-eof --verbose --quiet --reject --allow-empty \
            --ignore-whitespace --ignore-space-change --ours --theirs --union",
        valued: "--whitespace --directory --exclude --include",
        optional: "",
    },
    Known {
        names: "notes reflog remote replace symbolic-ref update-ref",
        letters: "dfnqvz",
        with_value: "mF",
        plain: "--force --quiet --delete --no-deref --stdin --create-reflog --all \
            --updateref --rewrite --stale-fix --add --push --allow-empty \
            --ignore-missing",
        valued: "--message --file --ref --expire --expire-unreachable",
        optional: "",
    },
    Known {
        names: "fetch",
        letters: "apfntquvkP46",
        with_value: "j",
        plain: "--all --no-all --append --atomic --force --ipv4 --ipv6 --keep \
            --no-progress --no-recurse-submodules --no-tags --prune --prune-tags \
            --quiet --tags --unshallow --update-head-ok --verbose",
        valued: "--deepen --depth --jobs --shallow-since",
        optional: "",
    },
    Known {
        names: "pull",
        letters: "nqrv46",
        with_value: "",
        plain: "--ff --no-ff --ff-only --rebase --no-rebase --no-edit --quiet --verbose \
            --stat --no-stat --tags --no-tags --prune --autostash --no-autostash \
            --no-recurse-submodules",
        valued: "",
        optional: "",
    },
    Known {
        names: "push",
        letters: "dfnquv46",
        with_value: "o",
        plain: "--all --atomic --branches --delete --follow-tags --force \
            --force-if-includes --force-with-lease --ipv4 --ipv6 --mirror \
            --no-force-with-lease --no-progress --no-recurse-submodules --no-signed \
            --no-verify --prune --quiet --set-upstream --tags --verbose",
        valued: "--push-option",
        optional: "--force-with-lease",
    },
];

#[cfg(test)]
mod tests {
    use super::*;

    fn read(line: &str) -> Option<Vec<String>> {
        let mut words = line.split_whitespace().map(str::to_owned);
        let name = words.next()?;
        let rest: Vec<String> = words.collect();
        let others = super::words(&name, &rest)?;
        Some(others.into_iter().map(str::to_owned).collect())
    }

    #[test]
    fn knows_what_agents_usually_write() {
        for line in [
            "add -A",
            "commit -am message",
            "commit --amend --no-edit",
            "commit -F -",
            "merge --no-ff -s ours topic",
            "rebase --onto main topic~3 topic",
            "rebase --continue",
            "cherry-pick -x abc",
            "revert --no-edit HEAD",
            "restore --staged -s HEAD~1 a.txt",
            "checkout -b topic origin/main",
            "switch -",
            "branch -Df topic",
            "tag -a v1 -m x",
            "stash push -um note",
            "fetch -p origin",
            "push -u origin HEAD",
            "push --force-with-lease=main:abc origin main",
            "apply -p1 a.patch",
        ] {
            assert!(read(line).is_some(), "{line}");
        }
        assert_eq!(read("push -u origin main").unwrap(), ["origin", "main"]);
        assert_eq!(read("push -- elsewhere").unwrap(), ["elsewhere"]);
    }

    #[test]
    fn does_not_try_what_starts_a_program_or_counts_for_real() {
        for line in [
            // Git carries these out, although only a rehearsal was asked for.
            "push --no-dry-run origin main",
            "fetch --no-dry-run",
            "fetch --upload-pack=evil origin",
            "fetch --upload-p evil origin",
            "push --receive-pack=evil origin",
            "push --exec=evil origin",
            "push --repo=evil",
            "rebase -xevil main",
            "rebase -qxevil main",
            "rebase --exe=evil main",
            "rebase -i main",
            "rebase -s evil main",
            "merge -sevil main",
            "merge --strategy=evil main",
            "cherry-pick --strategy evil abc",
            "commit -e",
            "commit -aS",
            "commit --template=x",
            "add -p",
            "tag -s v1",
            "apply --unsafe-paths a.patch",
            "checkout --recurse-submodules main",
            // These have no place on the list at all.
            "send-pack x",
            "config core.editor evil",
            "bundle create /tmp/x HEAD",
            "checkout-index --prefix=/tmp/ -a",
            "submodule update",
            "worktree add /tmp/x",
        ] {
            assert_eq!(read(line), None, "{line}");
        }
    }

    #[test]
    fn a_rebase_with_a_program_in_its_list_is_not_continued() {
        assert!(goes_on_quietly("pick abc x\nfixup def y\n", ""));
        assert!(goes_on_quietly("", "ort\n"));
        assert!(!goes_on_quietly("pick abc\n exec evil\n", ""));
        assert!(!goes_on_quietly("x evil", "") && !goes_on_quietly("", "evil"));
    }
}
