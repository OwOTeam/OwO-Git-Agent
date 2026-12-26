//! The language of the computer, for words outside of the window: nobody may
//! have chosen one yet, or the settings cannot be read.

use owo_git_domain::model::Language;

/// Windows does not say it in this way, and it is English there. The starter
/// for Windows leaves the choice to PowerShell, which knows.
pub fn of_system() -> Language {
    said_by(|name| std::env::var(name).ok())
        .or_else(|| chosen().and_then(|tag| named(&tag)))
        .unwrap_or_default()
}

/// What the variables say, read as other programs do: `LANGUAGE` is a list of
/// wishes and comes first, but not where the locale is the plain `C`. `None` if
/// there is no locale.
fn said_by(read: impl Fn(&str) -> Option<String>) -> Option<Language> {
    let set = |name: &&str| read(name).filter(|value| !value.is_empty());
    let locale = ["LC_ALL", "LC_MESSAGES", "LANG"].iter().find_map(set)?;
    let is_plain = matches!(locale.split('.').next(), Some("C" | "POSIX"));
    let list = set(&"LANGUAGE").filter(|_| !is_plain);
    // Of several, the first one that there are words for.
    let known = list.unwrap_or(locale).split(':').find_map(named);
    Some(known.unwrap_or_default())
}

/// From a tag such as `de-AT` or `zh_CN.UTF-8`. `None` if there are no words for it.
fn named(tag: &str) -> Option<Language> {
    match tag.split(|sign: char| !sign.is_ascii_alphabetic()).next()? {
        "zh" => Some(Language::Chinese),
        "de" => Some(Language::German),
        "en" => Some(Language::English),
        _ => None,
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

    /// With `LANGUAGE`, `LC_ALL`, `LC_MESSAGES` and `LANG`. An empty one counts as not set.
    fn said(values: [&str; 4]) -> Option<Language> {
        let names = ["LANGUAGE", "LC_ALL", "LC_MESSAGES", "LANG"];
        said_by(|name| {
            let at = names.iter().position(|known| *known == name)?;
            Some(values[at].to_owned())
        })
    }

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
        ] {
            assert_eq!(said(["", "", "", tag]), Some(language), "{tag}");
        }
        assert_eq!(said_by(|_| None), None);
        assert_eq!(said(["", "", "", ""]), None);
    }

    #[test]
    fn reads_the_variables_in_the_order_of_other_programs() {
        let (german, chinese, english) = (Language::German, Language::Chinese, Language::English);
        for (values, language) in [
            (["de", "zh_CN", "en_US", "en_US"], german),
            (["", "zh_CN", "de_DE", "en_US"], chinese),
            (["", "", "de_DE", "zh_CN"], german),
            (["", "", "", "zh_CN"], chinese),
            // A list of wishes. There are no French words, so the next one counts.
            (["fr:de_AT:en", "", "", "en_US.UTF-8"], german),
            (["en_GB:en:de", "", "", "de_DE.UTF-8"], english),
            (["fr", "", "", "de_DE.UTF-8"], english),
            // Without a real locale, the list does not count.
            (["de", "C", "", "de_DE.UTF-8"], english),
            (["de", "", "", "C.UTF-8"], english),
            (["de", "POSIX", "", ""], english),
        ] {
            assert_eq!(said(values), Some(language), "{values:?}");
        }
        assert_eq!(said(["de", "", "", ""]), None);
    }

    #[test]
    fn takes_the_first_of_the_list() {
        let list = "(\n    \"zh-Hans-DE\",\n    \"en-DE\",\n    de\n)\n";
        assert_eq!(first_of(list).as_deref(), Some("zh-Hans-DE"));
        assert_eq!(first_of("(\n    de,\n    en\n)\n").as_deref(), Some("de"));
        assert_eq!(first_of("(\n)\n"), None);
    }
}
