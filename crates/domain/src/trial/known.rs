//! What each command may be given. Before an option is added here, make sure
//! that it starts nothing, writes nothing outside of the project, contacts no
//! other address, and, for `fetch` and `push`, changes nothing with `--dry-run`.

/// Several names or options stand in one text, with spaces between them.
pub(super) struct Known {
    pub(super) names: &'static str,
    /// Letters after a single `-`, which can stand together.
    pub(super) letters: &'static str,
    /// Letters that take the rest of the word, or the next one.
    pub(super) with_value: &'static str,
    pub(super) plain: &'static str,
    /// They take what follows `=`, or the next word.
    pub(super) valued: &'static str,
    /// They take a value only after `=`.
    pub(super) optional: &'static str,
}

pub(super) const KNOWN: &[Known] = &[
    Known {
        names: "add stage",
        letters: "nAufNv",
        with_value: "",
        plain: "--dry-run --all --no-all --update --force --intent-to-add --verbose --renormalize \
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
        letters: "nfkv",
        with_value: "",
        plain: "--dry-run --force --verbose --sparse",
        valued: "",
        optional: "",
    },
    Known {
        names: "rm",
        letters: "nfrq",
        with_value: "",
        plain: "--dry-run --force --cached --ignore-unmatch --quiet --sparse",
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
        letters: "nfdxXq",
        with_value: "e",
        plain: "--dry-run --force --quiet",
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
        letters: "apfntquvP46",
        with_value: "j",
        plain: "--dry-run --all --no-all --append --atomic --force --ipv4 --ipv6 \
            --no-progress --no-recurse-submodules --no-tags --prune --prune-tags \
            --quiet --tags --update-head-ok --verbose",
        valued: "--jobs",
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
        plain: "--dry-run --all --atomic --branches --delete --follow-tags --force \
            --force-if-includes --force-with-lease --ipv4 --ipv6 --mirror \
            --no-force-with-lease --no-progress --no-recurse-submodules --no-signed \
            --no-verify --prune --quiet --set-upstream --tags --verbose",
        valued: "--push-option",
        optional: "--force-with-lease",
    },
];
