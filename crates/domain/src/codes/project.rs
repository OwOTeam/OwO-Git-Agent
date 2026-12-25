//! The state of a project: numbers from 30000.

use super::{Code, code};

pub(super) const CODES: &[Code] = &[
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
    code(
        30_147,
        "git_state_changed",
        "The project changed since the preview was made",
    ),
    code(30_118, "git_hook_failed", "A hook stopped the command"),
    code(30_119, "tag_unsigned", "The tag carries no signature"),
    code(30_120, "gpg_failed", "GnuPG reported a problem"),
    code(30_121, "key_unusable", "The key has expired or cannot sign"),
    code(30_122, "not_on_github", "The remote is not on github.com"),
    code(
        30_123,
        "github_signed_out",
        "No GitHub account is connected",
    ),
    code(
        30_124,
        "github_name_taken",
        "The account already has a repository with this name",
    ),
    code(
        30_125,
        "release_tag_missing",
        "The tag is not on GitHub yet",
    ),
    code(
        30_126,
        "github_outdated",
        "Something changed on GitHub in the meantime",
    ),
    code(
        30_127,
        "github_not_mergeable",
        "GitHub does not allow this merge at the moment",
    ),
    code(
        30_128,
        "branch_not_pushed",
        "The branch has commits that are not on GitHub",
    ),
    code(
        30_129,
        "git_remote_exists",
        "The project already has a remote",
    ),
    code(
        30_140,
        "git_nothing_to_tidy",
        "There are no commits that only exist here",
    ),
    code(
        30_141,
        "git_history_changed",
        "The commits changed since they were shown",
    ),
    code(
        30_142,
        "git_already_tracked",
        "Git already keeps this file, so it cannot be ignored",
    ),
    code(
        30_143,
        "archive_unreadable",
        "The archive is damaged or of an unknown kind",
    ),
    code(
        30_144,
        "archive_password_needed",
        "The archive has a password",
    ),
    code(
        30_145,
        "archive_password_wrong",
        "The password does not fit the archive",
    ),
    code(
        30_146,
        "archive_too_large",
        "The archive unpacks to more than can be read",
    ),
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
    code(30_211, "too_large", "The file is too large to be shown"),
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
        30_931,
        "agent_consent_needed",
        "The project does not allow agents yet",
    ),
    code(
        30_932,
        "task_cut_off",
        "The program was closed while the agent worked",
    ),
    code(
        30_933,
        "file_not_written",
        "The file could not be written and is unchanged",
    ),
    code(
        30_934,
        "task_holds_ignored",
        "The folder of the task holds files that Git ignores",
    ),
    code(
        30_935,
        "git_would_replace_ignored",
        "Files that Git ignores would be replaced, and no backup has them",
    ),
    code(
        30_936,
        "git_would_delete_ignored",
        "Files that Git ignores would be deleted, and no backup has them",
    ),
    code(
        30_307,
        "ai_sensitive_file",
        "The file may contain secrets and is not sent",
    ),
    code(
        30_401,
        "skill_unreadable",
        "The folder has no readable SKILL.md",
    ),
    code(
        30_402,
        "skill_settings_unreadable",
        "The settings of the agent could not be read and were left unchanged",
    ),
    code(
        30_403,
        "skill_no_switch",
        "The agent has no switch for this",
    ),
    code(
        30_404,
        "skill_exists",
        "A skill with this name is already installed",
    ),
    code(
        30_405,
        "skill_changed",
        "The skill changed since it was shown",
    ),
    code(
        30_501,
        "no_conversations",
        "There are no conversations about this project",
    ),
    code(30_502, "too_many_terminals", "Too many terminals are open"),
    code(
        30_801,
        "secrets_found",
        "There may be secrets in it that nobody has agreed to",
    ),
    code(
        30_802,
        "secrets_unchecked",
        "It was not possible to look for secrets",
    ),
    code(
        30_820,
        "list_full",
        "The list has too many boxes for another card",
    ),
    code(30_821, "task_known", "The list already has this task"),
    code(30_803, "hook_taken", "There is another hook in its place"),
    code(
        30_804,
        "leak_not_found",
        "This finding is not in the list any more",
    ),
    code(
        30_601,
        "wiki_missing",
        "The repository has no wiki on GitHub yet",
    ),
    code(
        30_602,
        "wiki_conflict",
        "The wiki was changed in the same place on GitHub",
    ),
    code(
        30_701,
        "task_other_branch",
        "Another branch is checked out than when the task began",
    ),
    code(
        30_702,
        "task_running",
        "A task is already running in this folder",
    ),
    code(
        30_703,
        "task_closed",
        "The task was accepted or thrown away",
    ),
    code(
        30_704,
        "task_open",
        "The task has to be accepted or thrown away first",
    ),
    code(
        30_840,
        "takeover_known",
        "The folder is a Git repository already",
    ),
    code(
        30_841,
        "takeover_inside",
        "The folder belongs to another repository",
    ),
    code(
        30_842,
        "takeover_contains",
        "There are other repositories in the folder",
    ),
    code(
        30_843,
        "takeover_git_folder",
        "The folder is a part of Git's own storage",
    ),
    code(
        30_844,
        "takeover_broken",
        "There is a .git in the folder that Git cannot read",
    ),
    code(
        30_845,
        "takeover_too_wide",
        "The folder is a whole disk or holds everything of the user",
    ),
    code(
        30_846,
        "takeover_read_only",
        "Nothing can be written into the folder",
    ),
    code(
        30_847,
        "tree_folder_taken",
        "There is something in the folder already",
    ),
    code(
        30_848,
        "tree_inside",
        "The folder is in a repository that would want to commit it",
    ),
    code(
        30_849,
        "tree_main",
        "The folder in which the repository was made has to stay",
    ),
    code(30_850, "tree_unknown", "The repository has no such folder"),
    code(
        30_851,
        "tree_of_task",
        "The folder belongs to a task that is not finished",
    ),
    code(30_852, "tree_locked", "The folder is locked"),
    code(
        30_853,
        "tree_listed",
        "The folder is in the list of projects by itself",
    ),
    code(
        30_854,
        "tree_busy",
        "A terminal is still open in the folder",
    ),
    code(
        30_855,
        "tree_holds_tree",
        "Another folder of the repository is inside this one",
    ),
    code(
        30_856,
        "task_holds_repositories",
        "The folder of the task holds other Git repositories",
    ),
    code(
        30_857,
        "submodule_has_changes",
        "Files in the submodule have changes that are not committed",
    ),
    code(
        30_858,
        "submodule_commit_missing",
        "The server does not have the commit that the project notes",
    ),
    code(
        30_859,
        "submodule_goes_back",
        "The commit would take a submodule away from newer commits",
    ),
];
