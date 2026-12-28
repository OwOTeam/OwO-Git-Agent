//! Reading, sharing, archiving and moving conversations to the trash: numbers from
//! 30870.

use super::{Code, code};

pub(super) const CODES: &[Code] = &[
    code(
        30_870,
        "talk_running",
        "The conversation is open, or somebody worked in it within the last hour",
    ),
    code(
        30_871,
        "talk_archived",
        "The conversation is in the archive and has to be taken out first",
    ),
    code(
        30_872,
        "talk_of_task",
        "The conversation belongs to a task of this program",
    ),
    code(
        30_873,
        "talk_in_trash",
        "The conversation is in the trash and has to be put back first",
    ),
    code(
        30_874,
        "talk_read_off",
        "The user has not enabled reading conversations",
    ),
    code(
        30_875,
        "talk_consent_needed",
        "The user did not consent to sharing this conversation. Do not ask again.",
    ),
    code(
        30_876,
        "ask_itself",
        "A task cannot ask its own conversation. Use the context you already have.",
    ),
    code(
        30_877,
        "ask_quota_kept",
        "The following agent reached the reserved quota. Wait for the reset.",
    ),
    code(
        30_878,
        "ask_too_many",
        "Ten questions have started in this project in the last hour. Wait until",
    ),
    code(
        30_879,
        "ask_too_slow",
        "Time ran out for this question. Tell the user and do not retry.",
    ),
    code(
        30_880,
        "ask_used_tool",
        "The copy tried to use a tool. No answer was shared. Use talk instead.",
    ),
    code(
        30_881,
        "ask_failed",
        "The copy could not answer safely. Check the agent version and sign-in.",
    ),
    code(
        30_882,
        "ask_folder",
        "The conversation folder is missing. Restore it before asking.",
    ),
    code(
        30_883,
        "ask_nested",
        "A copy cannot call tools. Answer only from the conversation.",
    ),
    code(
        30_884,
        "ask_busy",
        "This conversation is busy or two questions are running. Wait for an answer.",
    ),
    code(
        30_885,
        "ask_denied",
        "Permission to ask is missing or the payer changed. Stop and tell the user.",
    ),
    code(
        30_886,
        "ask_stopped",
        "The question was stopped. Do not ask again.",
    ),
    code(
        30_887,
        "which_project",
        "Choose a project by name or id with the project argument. Available projects",
    ),
    code(
        30_888,
        "ask_version",
        "This agent version does not recognize the required isolation settings. Check the installed version before asking again.",
    ),
];
