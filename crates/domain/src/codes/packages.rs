//! The packages a project uses: numbers from 30960. 961 to 966 are taken by the
//! next steps of `docs/plans/2026-12-25-packages.md`.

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
    code(
        30_970,
        "packages_lock_unused",
        "There are several lock files, and another one was used",
    ),
    code(
        30_971,
        "packages_part_missing",
        "A part of the project that this file names was not read",
    ),
    code(
        30_972,
        "packages_too_many",
        "The lock files of this project are too large together",
    ),
    code(
        30_973,
        "packages_tangled",
        "Reading this file takes too much work",
    ),
    code(
        30_974,
        "packages_lock_beside",
        "This lock file was not used, as another one counts",
    ),
    code(
        30_975,
        "packages_lock_missing",
        "The package manager that package.json asks for has no lock file here",
    ),
];
