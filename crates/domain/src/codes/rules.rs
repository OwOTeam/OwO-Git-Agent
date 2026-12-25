//! 309xx: rules for branches on GitHub.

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
];
