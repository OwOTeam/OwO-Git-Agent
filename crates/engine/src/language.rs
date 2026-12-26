//! The language of the computer, for words outside of the window: nobody may
//! have chosen one yet, or the settings cannot be read.

use owo_git_domain::model::Language;

/// Windows does not say it in this way, and it is English there. The starter
/// for Windows leaves the choice to PowerShell, which knows.
pub fn of_system() -> Language {
    let names = ["LC_ALL", "LC_MESSAGES", "LANG"];
    let set = names.iter().filter_map(|name| std::env::var(name).ok());
    let set = set.into_iter().find(|value| !value.is_empty());
    set.or_else(chosen)
        .map_or(Language::English, |tag| named(&tag))
}

/// From a tag such as `de-AT` or `zh_CN.UTF-8`.
fn named(tag: &str) -> Language {
    match tag.split(|sign: char| !sign.is_ascii_alphabetic()).next() {
        Some("zh") => Language::Chinese,
        Some("de") => Language::German,
        _ => Language::English,
    }
}

/// What the Finder starts has none of these variables.
#[cfg(target_os = "macos")]
fn chosen() -> Option<String> {
    let mut command = std::process::Command::new("/usr/bin/defaults");
    let output = crate::hidden::hide(&mut command)
        .args(["read", "-g", "AppleLanguages"])
        .output()
        .ok()?;
    first_of(&String::from_utf8_lossy(&output.stdout))
}

#[cfg(not(target_os = "macos"))]
fn chosen() -> Option<String> {
    None
}

/// macOS prints a list, in the order of the user: `(\n    "de-DE",\n    en\n)`.
#[cfg(any(test, target_os = "macos"))]
fn first_of(list: &str) -> Option<String> {
    let is_part = |sign: char| sign.is_ascii_alphanumeric() || "-_".contains(sign);
    let mut tags = list.split(|sign| !is_part(sign));
    tags.find(|tag| !tag.is_empty()).map(str::to_owned)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn knows_the_names_of_every_system() {
        for (tag, language) in [
            ("zh_CN.UTF-8", Language::Chinese),
            ("zh-Hans-CN", Language::Chinese),
            ("de", Language::German),
            ("de_AT@euro", Language::German),
            ("en_US.UTF-8", Language::English),
            ("fr_FR", Language::English),
            ("C.UTF-8", Language::English),
            ("", Language::English),
        ] {
            assert_eq!(named(tag), language, "{tag}");
        }
    }

    #[test]
    fn takes_the_first_of_the_list() {
        let list = "(\n    \"zh-Hans-DE\",\n    \"en-DE\",\n    de\n)\n";
        assert_eq!(first_of(list).as_deref(), Some("zh-Hans-DE"));
        assert_eq!(first_of("(\n    de,\n    en\n)\n").as_deref(), Some("de"));
        assert_eq!(first_of("(\n)\n"), None);
    }
}
