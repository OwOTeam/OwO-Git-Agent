//! Several pieces of work that are handed over together.

use super::{Code, code};

pub(super) const CODES: &[Code] = &[
    code(30_315, "batch_circle", "An item would wait for itself"),
    code(
        30_316,
        "batch_item_begun",
        "The item has a task already and stays as it is",
    ),
    code(
        30_317,
        "batch_check_unseen",
        "The user has not seen the suggested command yet",
    ),
    code(
        30_318,
        "batch_start_unknown",
        "The program was closed while the item was beginning",
    ),
    code(
        30_319,
        "batch_quota_unknown",
        "Nobody can tell what is left of the subscription",
    ),
    code(30_320, "batches_full", "The project has too many lists"),
];
