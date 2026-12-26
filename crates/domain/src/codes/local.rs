//! This program, access and the request: numbers below 30000.

use super::{Code, UNEXPECTED, code};

pub(super) const CODES: &[Code] = &[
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
        14,
        "update_not_possible",
        "This copy of the program cannot replace itself",
    ),
    code(
        15,
        "open_failed",
        "No program could be started for this file",
    ),
    code(
        16,
        "service_busy",
        "The program is running and in the middle of something",
    ),
    code(
        101,
        "git_not_found",
        "Git is not installed or not in the PATH",
    ),
    code(
        102,
        "git_timeout",
        "Git showed no sign of life for too long and was stopped",
    ),
    code(
        103,
        "gpg_not_found",
        "GnuPG is not installed or not in the PATH",
    ),
    code(
        104,
        "gh_not_found",
        "The GitHub command line tool is not installed",
    ),
    code(105, "claude_not_found", "The program claude was not found"),
    code(106, "terminal_failed", "The terminal could not be used"),
    code(
        107,
        "agent_not_found",
        "The agent is not installed or not in the PATH",
    ),
    code(
        108,
        "mcp_program_missing",
        "The program of the MCP server was not found",
    ),
    code(109, "git_too_old", "Git 2.45 or newer is needed"),
    code(
        930,
        "git_no_permission",
        "This user may not read or write the folder of the project",
    ),
    code(
        950,
        "queue_busy",
        "The queue is held by another program that does not answer",
    ),
    // 1: access
    code(10_001, "signed_out", "The request carries no valid token"),
    code(
        10_002,
        "foreign_address",
        "The request came from or for another address",
    ),
    code(
        10_003,
        "pictures_off",
        "Pictures from the internet are switched off",
    ),
    code(
        10_880,
        "agents_paused",
        "The user has paused the tools for agents in OwO! Git Agent",
    ),
    code(
        10_881,
        "agent_stopped",
        "The user does not want this agent to ask for Git commands in this project again",
    ),
    code(
        10_882,
        "too_many_requests",
        "Another request is still waiting for the user",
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
    code(20_008, "bad_page_name", "This is not a valid page name"),
    code(
        20_009,
        "mcp_bad_address",
        "This is neither an address nor a command",
    ),
    code(
        20_010,
        "mcp_bad_variables",
        "Each line has to look like NAME=value",
    ),
    code(
        20_011,
        "picture_refused",
        "This address does not lead to the internet",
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
    code(
        840,
        "submodule_old_git",
        "This version of Git is not safe for submodules",
    ),
    code(20_407, "unknown_logo", "The picture does not exist"),
    code(
        20_408,
        "unknown_key",
        "The signing key is not on this computer",
    ),
    code(20_409, "unknown_skill", "The skill does not exist"),
    code(20_410, "file_missing", "The file does not exist there"),
    code(20_411, "no_update", "There is no newer version"),
    code(20_450, "unknown_card", "The card is not on the board"),
    code(20_451, "unknown_talk", "The conversation no longer exists"),
    code(20_452, "unknown_terminal", "The terminal was closed"),
    code(20_453, "unknown_chat", "The conversation was deleted"),
    code(20_454, "unknown_task", "The task no longer exists"),
    code(
        20_455,
        "unknown_mcp_server",
        "The MCP server is not on the list",
    ),
    code(
        20_840,
        "submodule_refused",
        "The submodule cannot be brought to the commit that is noted",
    ),
    code(
        20_841,
        "task_holds_submodules",
        "Submodules in the folder of the task have commits or files that are nowhere else",
    ),
    code(
        20_842,
        "submodule_place_taken",
        "Something else is in the place of the new submodule",
    ),
    code(
        20_843,
        "submodule_place_ignored",
        "Git ignores the place of the new submodule",
    ),
    code(
        20_844,
        "submodule_branch_missing",
        "The server of the submodule does not have this branch",
    ),
    code(
        20_845,
        "submodule_empty",
        "The repository has no commits yet",
    ),
    code(
        20_846,
        "submodule_file_changed",
        ".gitmodules has changes that are not staged",
    ),
    code(
        20_847,
        "submodule_holds_repositories",
        "There is other work in the folder of the submodule",
    ),
    code(
        20_950,
        "queue_gone",
        "The command is not in the queue any more",
    ),
    code(
        20_951,
        "queue_not_yours",
        "The command belongs to another folder",
    ),
    code(
        20_993,
        "hooks_elsewhere",
        "The hooks of the agent are in another file already",
    ),
    code(
        20_994,
        "hooks_not_here",
        "This is not possible on this system yet",
    ),
    code(
        20_987,
        "agent_model_invalid",
        "This cannot be the name of a model or a level",
    ),
    code(
        20_988,
        "agent_model_changed",
        "Another model counts by now than the one that was shown",
    ),
    code(
        20_989,
        "agent_default_unknown",
        "Nobody knows which model the agent takes by itself",
    ),
    code(
        20_995,
        "hook_agent_too_old",
        "This version of the agent does not say everything that is needed",
    ),
    code(
        20_880,
        "request_over",
        "The agent does not wait for an answer any more",
    ),
    code(
        20_881,
        "request_agreed",
        "It was agreed to in another window already",
    ),
];
