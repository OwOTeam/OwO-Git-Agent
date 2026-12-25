//! Turns Git's error text into a stable code the interface can explain.

// MATCHED: Git and SSH messages. Never translate these.
const RULES: &[(&str, &str)] = &[
    // Before the lock: Git names the lock file here too. The colon keeps this
    // apart from a server that refuses a key.
    ("': Permission denied", "git_no_permission"),
    ("Read-only file system", "git_no_permission"),
    ("insufficient permission for adding", "git_no_permission"),
    ("index.lock", "git_locked"),
    ("Unable to create", "git_locked"),
    ("Authentication failed", "git_auth_failed"),
    ("Permission denied (publickey", "git_auth_failed"),
    ("could not read Username", "git_auth_failed"),
    ("could not read Password", "git_auth_failed"),
    ("terminal prompts disabled", "git_auth_failed"),
    ("Host key verification failed", "git_host_key"),
    ("Could not resolve host", "git_network"),
    ("Could not resolve hostname", "git_network"),
    ("Connection timed out", "git_network"),
    ("Connection refused", "git_network"),
    ("Failed to connect", "git_network"),
    ("unable to access", "git_network"),
    ("Repository not found", "git_remote_missing"),
    ("fatal: repository '", "git_remote_missing"),
    (
        "does not appear to be a git repository",
        "git_remote_missing",
    ),
    ("stale info", "git_lease_stale"),
    ("(already exists)", "git_tag_on_remote"),
    ("[rejected]", "git_push_rejected"),
    ("[remote rejected]", "git_push_refused"),
    ("protected branch", "git_push_refused"),
    ("no upstream branch", "git_no_upstream"),
    ("no tracking information", "git_no_upstream"),
    ("Not possible to fast-forward", "git_diverged"),
    ("would be overwritten by", "git_would_overwrite"),
    (
        "Please commit your changes or stash them",
        "git_would_overwrite",
    ),
    ("You have unstaged changes", "git_dirty"),
    ("Your index contains uncommitted changes", "git_dirty"),
    ("not uptodate. Cannot merge", "git_would_overwrite"),
    ("Please tell me who you are", "git_no_identity"),
    ("empty ident name", "git_no_identity"),
    ("gpg failed to sign", "git_signing"),
    ("nothing to commit", "git_nothing_to_commit"),
    ("nothing added to commit", "git_nothing_to_commit"),
    ("is not fully merged", "git_branch_unmerged"),
    ("because you have unmerged files", "conflicts_left"),
    ("resolve your current index first", "conflicts_left"),
    (": needs merge", "conflicts_left"),
    ("already exists", "git_exists"),
    ("is not a valid branch name", "git_bad_name"),
    ("already used by worktree", "git_used_by_worktree"),
    ("already checked out at", "git_used_by_worktree"),
    ("detected dubious ownership", "git_unsafe_owner"),
    ("not a git repository", "git_not_a_repository"),
    ("patch does not apply", "git_outdated_view"),
    ("patch failed", "git_outdated_view"),
    ("hook", "git_hook_failed"),
];

/// Finds the code for an error text. Git runs with an English locale, so the
/// text is always English. The first match wins.
pub fn classify(stderr: &str) -> &'static str {
    RULES
        .iter()
        .find(|(text, _)| stderr.contains(text))
        .map_or("git_failed", |(_, code)| code)
}

/// All codes `classify` can return.
pub fn codes() -> impl Iterator<Item = &'static str> {
    RULES.iter().map(|(_, code)| *code).chain(["git_failed"])
}

#[cfg(test)]
mod tests {
    use super::classify;

    #[test]
    fn known_messages_get_their_own_code() {
        let cases = [
            (
                "fatal: Unable to create '/x/.git/index.lock': File exists.",
                "git_locked",
            ),
            (
                "fatal: Unable to create '/x/.git/index.lock': Permission denied",
                "git_no_permission",
            ),
            (
                "fatal: Unable to create '/x/.git/index.lock': Read-only file system",
                "git_no_permission",
            ),
            (
                "error: insufficient permission for adding an object to repository database .git/objects",
                "git_no_permission",
            ),
            (
                "git@github.com: Permission denied (publickey).",
                "git_auth_failed",
            ),
            (
                " ! [rejected]        main -> main (fetch first)",
                "git_push_rejected",
            ),
            (
                " ! [rejected]        v1 -> v1 (already exists)",
                "git_tag_on_remote",
            ),
            (
                " ! [rejected]        main -> main (stale info)",
                "git_lease_stale",
            ),
            (
                " ! [remote rejected] main -> main (protected branch hook declined)",
                "git_push_refused",
            ),
            (
                "error: Your local changes to the following files would be overwritten by merge:",
                "git_would_overwrite",
            ),
            (
                "error: the branch 'x' is not fully merged",
                "git_branch_unmerged",
            ),
            (
                "error: Committing is not possible because you have unmerged files.",
                "conflicts_left",
            ),
            (
                "a.txt: needs merge\nerror: you need to resolve your current index first",
                "conflicts_left",
            ),
            ("something new", "git_failed"),
        ];
        for (text, code) in cases {
            assert_eq!(classify(text), code, "{text}");
        }
    }
}
