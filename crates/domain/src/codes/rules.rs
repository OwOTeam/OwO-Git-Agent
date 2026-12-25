//! 309xx: rules for branches on GitHub, and what is under way with a remote.

use super::{Code, code};

pub(super) const CODES: &[Code] = &[
    code(
        30_900,
        "branch_rules_changed",
        "Somebody has changed the ruleset on GitHub in the meantime",
    ),
    code(
        30_901,
        "branch_rules_incomplete",
        "GitHub does not show all of the ruleset, so saving could delete a part",
    ),
    code(
        30_902,
        "branch_rules_elsewhere",
        "The ruleset belongs to an organization or enterprise",
    ),
    code(
        30_903,
        "branch_rules_name",
        "There is a ruleset with this name already",
    ),
    code(
        30_990,
        "transfer_stopped",
        "The user has stopped it before anything changed",
    ),
    code(
        30_991,
        "transfer_settled",
        "It has ended already, or it can no longer be stopped",
    ),
];
