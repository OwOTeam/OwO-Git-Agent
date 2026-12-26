//! Versions of this program and the files of a release.

/// What a version is called besides its number. Only for people: nothing
/// compares it. `web/package.json` has the same, see `check_versions.py`.
pub const CODE_NAME: &str = "Big Bang";

/// Major, minor and patch. A preview such as `0.2.0-beta` is not one, so it is
/// never offered.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub struct Version(u64, u64, u64);

impl Version {
    /// With or without the `v` of a tag.
    pub fn parse(text: &str) -> Option<Self> {
        let mut parts = text.strip_prefix('v').unwrap_or(text).split('.');
        let mut number = || {
            let part = parts.next()?;
            let digits = part.bytes().all(|byte| byte.is_ascii_digit());
            digits.then(|| part.parse().ok()).flatten()
        };
        let version = Version(number()?, number()?, number()?);
        parts.next().is_none().then_some(version)
    }
}

/// Whether `found` should replace `own`. Never offers an older version.
pub fn is_newer(found: &str, own: &str) -> bool {
    match (Version::parse(found), Version::parse(own)) {
        (Some(found), Some(own)) => found > own,
        _ => false,
    }
}

/// Whether this Git lacks what rehearsals need (ADR-0002). Its version can have
/// more than three parts, such as `2.45.1.windows.1`. One that nobody can read
/// is not called old.
pub fn is_too_old(git: &str) -> bool {
    let mut parts = git.split('.').map(str::parse::<u64>);
    match (parts.next(), parts.next()) {
        (Some(Ok(major)), Some(Ok(minor))) => (major, minor) < (2, 45),
        _ => false,
    }
}

/// The name the release process gives an archive, without its ending.
/// `None` where it builds nothing.
pub fn package(tag: &str, system: &str, processor: &str) -> Option<String> {
    let target = match (system, processor) {
        ("linux", "x86_64") => "x86_64-unknown-linux-gnu",
        ("windows", "x86_64") => "x86_64-pc-windows-msvc",
        ("macos", "aarch64") => "aarch64-apple-darwin",
        ("macos", "x86_64") => "x86_64-apple-darwin",
        _ => return None,
    };
    Some(format!("owo-git-agent-{tag}-{target}"))
}

/// Whether the signed comment is about this file. Otherwise the signature of an
/// old version would also fit under a new name. `minisign` writes the name.
pub fn is_about(comment: &str, archive: &str) -> bool {
    comment
        .split('\t')
        .any(|part| part.strip_prefix("file:") == Some(archive))
}

/// In one piece in the finished program, so that the test of the update can
/// turn a copy of it into a later version.
static MARK: &str = concat!("owo-git-agent-version:", env!("CARGO_PKG_VERSION"));

/// The version of the program that is running.
pub fn own() -> &'static str {
    let mark = std::hint::black_box(MARK);
    mark.rsplit(':').next().unwrap_or(mark)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_a_complete_and_higher_version_is_newer() {
        assert!(is_newer("v0.2.0", "0.1.9"));
        assert!(is_newer("0.10.0", "0.9.9"));
        for found in [
            "0.1.0",
            "v0.0.9",
            "0.2",
            "0.2.0-beta",
            "0.2.0.1",
            "+1.0.0",
            "",
            "v",
        ] {
            assert!(!is_newer(found, "0.1.0"), "{found}");
        }
    }

    #[test]
    fn knows_a_git_that_is_too_old() {
        for old in ["2.44.9", "2.39.5", "1.99.0", "2.44.0.windows.1"] {
            assert!(is_too_old(old), "{old}");
        }
        for fine in ["2.45.0", "2.45.1.windows.1", "2.56.1", "3.0.0", "", "next"] {
            assert!(!is_too_old(fine), "{fine}");
        }
    }

    #[test]
    fn a_signature_belongs_to_one_file() {
        let comment = "timestamp:1766534400\tfile:one.tar.gz\thashed";
        assert!(is_about(comment, "one.tar.gz"));
        assert!(!is_about(comment, "one.tar") && !is_about(comment, "two.tar.gz"));
        assert_eq!(own(), env!("CARGO_PKG_VERSION"));
    }

    #[test]
    fn archives_are_named_as_in_the_release_process() {
        let name = package("v0.2.0", "linux", "x86_64");
        assert_eq!(
            name.as_deref(),
            Some("owo-git-agent-v0.2.0-x86_64-unknown-linux-gnu")
        );
        assert_eq!(package("v0.2.0", "freebsd", "x86_64"), None);
        let process = include_str!("../../../.github/workflows/release.yml");
        assert!(process.contains("name=\"owo-git-agent-$GITHUB_REF_NAME-${{ matrix.target }}\""));
        for (system, processor) in [
            ("linux", "x86_64"),
            ("windows", "x86_64"),
            ("macos", "aarch64"),
            ("macos", "x86_64"),
        ] {
            let name = package("", system, processor).unwrap();
            let target = name.trim_start_matches("owo-git-agent--");
            assert!(
                process.contains(&format!("target: {target} }}")),
                "{target}"
            );
        }
    }
}
