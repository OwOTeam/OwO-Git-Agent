//! Why a conversation cannot go to the trash or to the archive: numbers from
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
];
