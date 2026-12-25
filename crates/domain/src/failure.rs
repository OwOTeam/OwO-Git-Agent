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
    ("used by worktree", "git_used_by_worktree"),
    ("already checked out at", "git_used_by_worktree"),
    ("detected dubious ownership", "git_unsafe_owner"),
    ("not a git repository", "git_not_a_repository"),
    // A file `.git` that leads nowhere. Older versions say the line above.
    ("gitfile does not point to", "git_not_a_repository"),
    ("invalid gitfile format", "git_not_a_repository"),
    ("patch does not apply", "git_outdated_view"),
    ("patch failed", "git_outdated_view"),
    ("hook", "git_hook_failed"),
    // Last, because Git says these after the actual reason, too.
    // Somebody in between has given up waiting for the server.
    ("RPC failed; HTTP 502", "git_network"),
    ("RPC failed; HTTP 504", "git_network"),
    // An answer, such as 413 for too much at once. Trying again does not help.
    ("RPC failed; HTTP", "git_failed"),
    ("hung up unexpectedly", "git_network"),
    ("unexpected disconnect", "git_network"),
    ("RPC failed", "git_network"),
    ("Broken pipe", "git_network"),
    ("early EOF", "git_network"),
];

/// Finds the code for an error text. Git runs with an English locale, so the
/// text is always English. The first match wins.
pub fn classify(stderr: &str) -> &'static str {
    if let Some(refusal) = refused_by_github(stderr) {
        return refusal.code;
    }
    RULES
        .iter()
        .find(|(text, _)| stderr.contains(text))
        .map_or("git_failed", |(_, code)| code)
}

/// Whether the server has decided about a push. Then the line has not broken,
/// whatever else is written there, for example by a hook on the server.
pub fn was_answered(told: &str) -> bool {
    // MATCHED: " ! [remote rejected] main -> main (pre-receive hook declined)".
    // Over HTTP, a broken line has a table, too: " ! [remote failure]      main
    // -> main (remote failed to report status)".
    let has = |word: &str| told.contains(word);
    !has("[remote failure]") && (has("[remote rejected]") || has("[rejected]"))
}

/// All codes `classify` can return.
pub fn codes() -> impl Iterator<Item = &'static str> {
    let others = ["git_failed", BY_RULES, FOR_SECRETS];
    RULES.iter().map(|(_, code)| *code).chain(others)
}

const BY_RULES: &str = "git_push_rules";
const FOR_SECRETS: &str = "git_push_secrets";

/// Why GitHub itself did not take a push.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Refusal {
    pub code: &'static str,
    /// What GitHub says about it, without everything around it.
    pub words: String,
}

/// GitHub answers with `GH006` for the older branch protection and with `GH013`
/// for rulesets. It uses the second one for secrets in a push, too, and those
/// have nothing to do with the branch.
pub fn refused_by_github(stderr: &str) -> Option<Refusal> {
    // MATCHED: "remote: error: GH013: Repository rule violations found for refs/heads/main."
    let number = ["error: GH006:", "error: GH013:"];
    if !number.iter().any(|number| stderr.contains(number)) {
        return None;
    }
    let told = stderr
        .lines()
        .filter_map(|line| line.strip_prefix("remote:"));
    let told: Vec<&str> = told
        .map(str::trim)
        .filter(|line| !line.is_empty())
        .collect();
    let points = told.iter().filter_map(|line| line.strip_prefix("- "));
    // MATCHED: "- GITHUB PUSH PROTECTION" and "- Push cannot contain secrets"
    let secret = points
        .clone()
        .any(|point| point.contains("PUSH PROTECTION") || point.contains("contain secrets"));
    if secret {
        // Says where they are and how to go on, but not what they are.
        let words = told.join("\n");
        return Some(Refusal {
            code: FOR_SECRETS,
            words,
        });
    }
    // The older protection gives a reason as "error: ...", or as a list, too.
    let errors = told.iter().filter_map(|line| line.strip_prefix("error: "));
    let errors = errors.filter(|line| !line.starts_with("GH0"));
    let reasons: Vec<&str> = points.chain(errors).collect();
    let words = match reasons.is_empty() {
        true => told.join("\n"),
        false => reasons.join("\n"),
    };
    Some(Refusal {
        code: BY_RULES,
        words,
    })
}

#[cfg(test)]
mod tests {
    use super::{classify, refused_by_github, was_answered};

    #[test]
    fn a_table_of_the_server_is_an_answer() {
        for (told, answered) in [
            (
                "remote: Connection refused by the check\n ! [remote rejected] main -> main (pre-receive hook declined)",
                true,
            ),
            (" ! [rejected]        main -> main (fetch first)", true),
            // With `--porcelain`.
            (
                "!\trefs/heads/main:refs/heads/main\t[remote rejected] (declined)",
                true,
            ),
            (
                " ! [remote failure]  main -> main (remote failed to report status)",
                false,
            ),
            (
                "send-pack: unexpected disconnect while reading sideband packet\nfatal: the remote end hung up unexpectedly",
                false,
            ),
        ] {
            assert_eq!(was_answered(told), answered, "{told}");
        }
    }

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
            // Only a name.
            (
                " ! [rejected]        GH013 -> GH013 (fetch first)",
                "git_push_rejected",
            ),
            // The line broke while a push was under way.
            (
                "send-pack: unexpected disconnect while reading sideband packet\nfatal: the remote end hung up unexpectedly",
                "git_network",
            ),
            (
                "error: RPC failed; curl 55 Send failure: Broken pipe",
                "git_network",
            ),
            // Too much at once, and it stays that way.
            (
                "error: RPC failed; HTTP 413 curl 22 The requested URL returned error: 413\nfatal: the remote end hung up unexpectedly",
                "git_failed",
            ),
            (
                "error: RPC failed; HTTP 504 curl 22 The requested URL returned error: 504\nfatal: the remote end hung up unexpectedly",
                "git_network",
            ),
            // The same words, but the server has said why.
            (
                "git@github.com: Permission denied (publickey).\nfatal: the remote end hung up unexpectedly",
                "git_auth_failed",
            ),
        ];
        for (text, code) in cases {
            assert_eq!(classify(text), code, "{text}");
        }
    }

    fn told(text: &str) -> (&'static str, String) {
        let refusal = refused_by_github(text).unwrap();
        assert_eq!(classify(text), refusal.code);
        (refusal.code, refusal.words)
    }

    #[test]
    fn a_rule_of_the_branch_is_named_in_the_words_of_github() {
        let rulesets = "remote: error: GH013: Repository rule violations found for refs/heads/main.\n\
            remote: Review all repository rules at https://github.com/ann/shop/rules?ref=refs%2Fheads%2Fmain\n\
            remote: \n\
            remote: - Changes must be made through a pull request.\n\
            remote: \n\
            remote: - Cannot force-push to this branch\n\
            remote: \n\
            remote: - Commits must have verified signatures.\n\
            remote:   Found 1 violation:\n\
            remote: \n\
            remote:   c0ffee\n\
            remote: \n\
            To github.com:ann/shop.git\n \
            ! [remote rejected] main -> main (push declined due to repository rule violations)\n\
            error: failed to push some refs to 'github.com:ann/shop.git'";
        let reasons = "Changes must be made through a pull request.\n\
            Cannot force-push to this branch\nCommits must have verified signatures.";
        assert_eq!(told(rulesets), ("git_push_rules", reasons.to_owned()));

        let older = "remote: error: GH006: Protected branch update failed for refs/heads/secrets.\n\
            remote: error: Changes have been requested.\n \
            ! [remote rejected] secrets -> secrets (protected branch hook declined)";
        let reason = "Changes have been requested.".to_owned();
        assert_eq!(told(older), ("git_push_rules", reason));

        let list = "remote: error: GH006: Protected branch update failed for refs/heads/main.\n\
            remote: \n\
            remote: - 2 of 2 required status checks are expected.";
        let reason = "2 of 2 required status checks are expected.".to_owned();
        assert_eq!(told(list), ("git_push_rules", reason));

        let short = "remote: error: GH006: Protected branch update failed for refs/heads/main.";
        assert!(told(short).1.contains("refs/heads/main"));
        assert_eq!(refused_by_github("remote: error: something else"), None);
    }

    #[test]
    fn a_secret_is_not_a_rule_of_the_branch() {
        let text = "remote: error: GH013: Repository rule violations found for refs/heads/main.\n\
            remote: \n\
            remote: - GITHUB PUSH PROTECTION\n\
            remote:   —————————————————————————————————————————\n\
            remote:     Resolve the following violations before pushing again\n\
            remote: \n\
            remote:     - Push cannot contain secrets\n\
            remote: \n\
            remote:       —— GitHub Personal Access Token ——————————————\n\
            remote:        locations:\n\
            remote:          - commit: 0123456789\n\
            remote:            path: config.ini:3\n \
            ! [remote rejected] main -> main (push declined due to repository rule violations)";
        let (code, words) = told(text);
        assert_eq!(code, "git_push_secrets");
        assert!(words.contains("path: config.ini:3") && !words.contains("remote:"));
    }
}
