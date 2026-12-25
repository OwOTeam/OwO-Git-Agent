//! Reasons to stop before something of the user is lost or given away.

use super::{Code, code};

pub(super) const CODES: &[Code] = &[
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
        30_937,
        "git_would_lose_work",
        "Work that is in no commit and no backup would be lost",
    ),
];
