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
];
