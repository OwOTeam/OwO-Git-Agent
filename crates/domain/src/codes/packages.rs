//! The packages a project uses: numbers from 30960.

use super::{Code, code};

pub(super) const CODES: &[Code] = &[
    code(
        30_960,
        "packages_unreadable",
        "A file of a package manager cannot be understood",
    ),
    code(
        30_967,
        "packages_incomplete",
        "This file does not name every package that is used",
    ),
    code(
        30_968,
        "packages_unsupported",
        "The program cannot read this kind of lock file yet",
    ),
    code(
        30_969,
        "packages_no_lock",
        "There is no lock file, so nobody knows the exact versions",
    ),
];
