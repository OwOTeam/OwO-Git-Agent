//! Every error the program can report: the single source for codes.
//!
//! The first digit says where the problem lies, so a caller can react without
//! knowing each code: 0 this program or computer, 1 access, 2 the request,
//! 3 the state of a project, 4 another service. Numbers never change their
//! meaning; a removed code leaves a gap.

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Code {
    pub number: u32,
    pub name: &'static str,
    /// For logs and other programs. The interface has its own translations.
    pub message: &'static str,
}

impl Code {
    /// The form used in answers, such as `30103_git_dirty`.
    pub fn full(&self) -> String {
        format!("{:05}_{}", self.number, self.name)
    }

    pub fn area(&self) -> Area {
        match self.number / 10_000 {
            0 => Area::Program,
            1 => Area::Access,
            2 => Area::Request,
            3 => Area::Project,
            _ => Area::Service,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Area {
    Program,
    Access,
    Request,
    Project,
    Service,
}

const UNEXPECTED: Code = code(1, "unexpected", "Something unexpected happened");

/// Finds a code by its name. A name that is missing here is a mistake in the
/// program; it is reported as `unexpected`, and a test keeps it from happening.
pub fn find(name: &str) -> &'static Code {
    CODES
        .iter()
        .find(|code| code.name == name)
        .unwrap_or(&UNEXPECTED)
}

const fn code(number: u32, name: &'static str, message: &'static str) -> Code {
    Code {
        number,
        name,
        message,
    }
}

pub const CODES: &[Code] = &[
    UNEXPECTED,
    code(2, "io_failed", "A file could not be read or written"),
    code(
        3,
        "bad_file",
        "A data file is damaged and was left unchanged",
    ),
    code(
        4,
        "newer_file",
        "A data file was written by a newer version",
    ),
    code(5, "no_home_folder", "The home folder was not found"),
    code(6, "keyring_failed", "The system keyring did not answer"),
    code(7, "no_random", "The system gave no random numbers"),
    code(8, "port_in_use", "Another program uses the port"),
    code(9, "already_running", "The service is already running"),
    code(10, "not_running", "The service is not running"),
    code(
        11,
        "request_failed",
        "The running service gave an unexpected answer",
    ),
    code(12, "start_failed", "The service did not start in time"),
    code(13, "install_failed", "The program could not be installed"),
    code(
        101,
        "git_not_found",
        "Git is not installed or not in the PATH",
    ),
    code(102, "git_timeout", "Git took too long and was stopped"),
    // 1: access
    code(10_001, "signed_out", "The request carries no valid token"),
    code(
        10_002,
        "foreign_address",
        "The request came from or for another address",
    ),
    // 2: the request
    code(
        20_001,
        "bad_request",
        "The request is incomplete or malformed",
    ),
    code(20_002, "bad_path", "The path is outside the project"),
    code(
        20_003,
        "key_reused",
        "The idempotency key belongs to another request",
    ),
    code(20_004, "empty_message", "The commit message is empty"),
    code(20_005, "git_bad_name", "This is not a valid branch name"),
    code(20_006, "ai_bad_url", "This is not a valid address"),
    code(
        20_007,
        "ai_insecure_url",
        "An unencrypted address is only allowed in a private network",
    ),
    code(
        20_401,
        "unknown_address",
        "There is nothing at this address",
    ),
    code(20_402, "unknown_project", "The project is not on the list"),
    code(20_403, "unknown_provider", "The provider is unknown"),
    code(20_404, "folder_missing", "The folder was not found"),
    code(
        20_405,
        "git_unknown_revision",
        "The branch or commit does not exist",
    ),
    code(20_406, "backup_missing", "The backup no longer exists"),
    // 3: the state of a project
    code(30_001, "cancelled", "The request was cancelled"),
    code(
        30_002,
        "cursor_expired",
        "The history changed since the previous page",
    ),
    code(
        30_003,
        "no_sublime_merge",
        "No project list from Sublime Merge was found",
    ),
    code(
        30_004,
        "bad_sublime_session",
        "The project list of Sublime Merge could not be read",
    ),
    code(30_101, "git_failed", "Git reported a problem"),
    code(
        30_102,
        "git_locked",
        "Another Git program is working in this repository",
    ),
    code(30_103, "git_dirty", "There are uncommitted changes"),
    code(
        30_104,
        "git_would_overwrite",
        "Uncommitted changes would be overwritten",
    ),
    code(30_105, "git_diverged", "Both sides have new commits"),
    code(
        30_106,
        "git_no_upstream",
        "The branch does not follow a remote branch",
    ),
    code(30_107, "git_no_remote", "The repository has no remote"),
    code(30_108, "git_detached", "HEAD is not on a branch"),
    code(
        30_109,
        "git_no_identity",
        "Git does not know the name of the user",
    ),
    code(30_110, "git_signing", "The commit could not be signed"),
    code(
        30_111,
        "git_nothing_to_commit",
        "There is nothing to commit or put aside",
    ),
    code(
        30_112,
        "git_branch_unmerged",
        "The branch has commits that exist nowhere else",
    ),
    code(30_113, "git_exists", "The name already exists"),
    code(
        30_114,
        "git_used_by_worktree",
        "The branch is open in another worktree",
    ),
    code(
        30_115,
        "git_unsafe_owner",
        "The folder belongs to another user",
    ),
    code(
        30_116,
        "git_not_a_repository",
        "The folder is not a Git repository",
    ),
    code(
        30_117,
        "git_outdated_view",
        "The file changed since it was shown",
    ),
    code(30_118, "git_hook_failed", "A hook stopped the command"),
    code(
        30_201,
        "operation_running",
        "A merge or rebase is still in progress",
    ),
    code(30_202, "no_operation", "There is nothing to continue"),
    code(30_203, "conflicts_left", "Some conflicts are still open"),
    code(30_204, "empty_commit", "The commit has no changes left"),
    code(
        30_205,
        "not_conflicted",
        "The file has no conflict any more",
    ),
    code(30_206, "not_text", "The file cannot be edited as text"),
    code(30_207, "file_changed", "The file changed in the meantime"),
    code(
        30_208,
        "markers_left",
        "The result still contains conflict markers",
    ),
    code(
        30_209,
        "markers_broken",
        "The conflict markers are incomplete",
    ),
    code(
        30_210,
        "backup_other_branch",
        "The backup belongs to another branch",
    ),
    code(30_301, "nothing_staged", "No file is staged"),
    code(30_302, "ai_not_configured", "No model is set up"),
    code(30_303, "ai_no_model", "No model is selected"),
    code(30_304, "ai_key_missing", "The API key is missing"),
    code(
        30_305,
        "ai_consent_needed",
        "The project does not allow cloud models yet",
    ),
    code(
        30_306,
        "ai_local_only",
        "The project allows only local models",
    ),
    code(
        30_307,
        "ai_sensitive_file",
        "The file may contain secrets and is not sent",
    ),
    // 4: another service
    code(40_101, "git_auth_failed", "The server refused the sign-in"),
    code(40_102, "git_host_key", "The key of the server is not known"),
    code(40_103, "git_network", "The server cannot be reached"),
    code(
        40_104,
        "git_remote_missing",
        "The remote repository was not found",
    ),
    code(
        40_105,
        "git_lease_stale",
        "Someone else pushed in the meantime",
    ),
    code(
        40_106,
        "git_push_rejected",
        "The remote has commits that are missing here",
    ),
    code(
        40_107,
        "git_push_refused",
        "The server does not allow this push",
    ),
    code(
        40_201,
        "ai_key_rejected",
        "The provider does not accept the key",
    ),
    code(40_202, "ai_no_credit", "The account has no credit left"),
    code(
        40_203,
        "ai_not_found",
        "The provider does not know the model or address",
    ),
    code(
        40_204,
        "ai_too_long",
        "The request is too long for the model",
    ),
    code(40_205, "ai_rate_limited", "Too many requests"),
    code(40_206, "ai_unavailable", "The provider has a problem"),
    code(40_207, "ai_unreachable", "The model cannot be reached"),
    code(40_208, "ai_timeout", "The model did not answer in time"),
    code(
        40_209,
        "ai_interrupted",
        "The answer stopped before it was complete",
    ),
    code(
        40_210,
        "ai_reply_cut",
        "The answer was too long and was cut off",
    ),
    code(40_211, "ai_refused", "The model declined the request"),
    code(40_212, "ai_empty_reply", "The model gave an empty answer"),
    code(
        40_213,
        "ai_bad_reply",
        "The answer of the model could not be read",
    ),
    code(
        40_214,
        "ai_bad_request",
        "The provider did not accept the request",
    ),
];

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn numbers_and_names_are_unique() {
        for (index, code) in CODES.iter().enumerate() {
            for other in &CODES[index + 1..] {
                assert_ne!(
                    code.number, other.number,
                    "{} and {}",
                    code.name, other.name
                );
                assert_ne!(code.name, other.name);
            }
        }
    }

    #[test]
    fn the_first_digit_is_the_area() {
        assert_eq!(find("git_dirty").full(), "30103_git_dirty");
        assert_eq!(find("io_failed").full(), "00002_io_failed");
        assert_eq!(find("ai_timeout").area(), Area::Service);
        assert_eq!(find("made up").name, "unexpected");
    }

    #[test]
    fn everything_git_can_say_is_registered() {
        for code in crate::failure::codes() {
            assert_eq!(find(code).name, code);
        }
    }
}
