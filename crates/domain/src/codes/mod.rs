//! Every error the program can report: the single source for codes.
//!
//! The first digit says where the problem lies, so a caller can react without
//! knowing each code: 0 this program or computer, 1 access, 2 the request,
//! 3 the state of a project, 4 another service. Numbers never change their
//! meaning; a removed code leaves a gap.

mod batches;
mod kept;
mod local;
mod market;
mod packages;
mod project;
mod rules;
mod service;
mod talks;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Code {
    pub number: u32,
    pub name: &'static str,
    /// For logs and other programs. The interface has its own translations.
    pub message: &'static str,
}

impl Code {
    /// The form used in answers, such as `30103_git_dirty`.
    pub fn full(&self) -> String {
        format!("{:05}_{}", self.number, self.name)
    }

    pub fn area(&self) -> Area {
        match self.number / 10_000 {
            0 => Area::Program,
            1 => Area::Access,
            2 => Area::Request,
            3 => Area::Project,
            _ => Area::Service,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Area {
    Program,
    Access,
    Request,
    Project,
    Service,
}

const UNEXPECTED: Code = code(1, "unexpected", "Something unexpected happened");

/// Finds a code by its name. A name that is missing here is a mistake in the
/// program; it is reported as `unexpected`, and a test keeps it from happening.
pub fn find(name: &str) -> &'static Code {
    all().find(|code| code.name == name).unwrap_or(&UNEXPECTED)
}

const fn code(number: u32, name: &'static str, message: &'static str) -> Code {
    Code {
        number,
        name,
        message,
    }
}

/// All codes, in files by the first digit.
pub fn all() -> impl Iterator<Item = &'static Code> {
    let parts = [
        local::CODES,
        project::CODES,
        kept::CODES,
        batches::CODES,
        market::CODES,
        rules::CODES,
        packages::CODES,
        service::CODES,
        talks::CODES,
    ];
    parts.into_iter().flatten()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn numbers_and_names_are_unique() {
        for (index, code) in all().enumerate() {
            for other in all().skip(index + 1) {
                assert_ne!(
                    code.number, other.number,
                    "{} and {}",
                    code.name, other.name
                );
                assert_ne!(code.name, other.name);
            }
        }
    }

    #[test]
    fn the_first_digit_is_the_area() {
        assert_eq!(find("git_dirty").full(), "30103_git_dirty");
        assert_eq!(find("io_failed").full(), "00002_io_failed");
        assert_eq!(find("ai_timeout").area(), Area::Service);
        assert_eq!(find("made up").name, "unexpected");
    }

    #[test]
    fn everything_git_can_say_is_registered() {
        for code in crate::failure::codes() {
            assert_eq!(find(code).name, code);
        }
    }
}
