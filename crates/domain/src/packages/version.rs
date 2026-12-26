//! Which version is newer, and whether one fits what Cargo or npm was asked for.
//! See <https://semver.org>, the chapter "Specifying Dependencies" of Cargo, and
//! <https://github.com/npm/node-semver#ranges>.

use std::cmp::Ordering;

use super::{Ask, Budget};

/// Parts of what follows the `-` that are looked at. Real versions have five.
const MOST_PARTS: usize = 10;

/// A part of what follows the `-`, as in `1.0.0-beta.2`. Numbers come first,
/// so their order here matters.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
enum Part {
    Number(u64),
    Word(String),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Version {
    numbers: [u64; 3],
    /// Empty for a finished version.
    before: Vec<Part>,
}

impl Version {
    /// `None` for anything but three numbers with an optional ending.
    pub fn parse(text: &str) -> Option<Version> {
        let (text, _) = text.split_once('+').unwrap_or((text, ""));
        let (numbers, before) = match text.split_once('-') {
            Some((numbers, before)) => (numbers, parts(before)),
            None => (text, Vec::new()),
        };
        let mut parts = numbers.split('.').map(|number| number.parse().ok());
        let mut next = || parts.next().flatten();
        let numbers = [next()?, next()?, next()?];
        match parts.next() {
            Some(_) => None,
            None => Some(Version { numbers, before }),
        }
    }

    fn of(numbers: [u64; 3]) -> Version {
        Version {
            numbers,
            before: Vec::new(),
        }
    }
}

fn parts(text: &str) -> Vec<Part> {
    text.split('.').take(MOST_PARTS).map(part).collect()
}

fn part(text: &str) -> Part {
    match text.parse() {
        Ok(number) => Part::Number(number),
        Err(_) => Part::Word(text.to_owned()),
    }
}

impl Ord for Version {
    fn cmp(&self, other: &Self) -> Ordering {
        let before = match (self.before.is_empty(), other.before.is_empty()) {
            (true, false) => Ordering::Greater,
            (false, true) => Ordering::Less,
            _ => self.before.cmp(&other.before),
        };
        self.numbers.cmp(&other.numbers).then(before)
    }
}

impl PartialOrd for Version {
    fn partial_cmp(&self, other: &Self) -> Option<Ordering> {
        Some(self.cmp(other))
    }
}

/// Conditions of one requirement that are looked at. Real ones have two.
const MOST_CONDITIONS: usize = 10;

/// Whether Cargo could take this version for a requirement such as `1.2`,
/// `~0.4` or `>=1, <3`. `None` for what cannot be understood.
pub fn fits(wanted: &str, version: &Version) -> Option<bool> {
    if wanted.split(',').nth(MOST_CONDITIONS).is_some() {
        return None;
    }
    let mut answers = wanted.split(',').map(|one| fits_one(one.trim(), version));
    answers.try_fold(true, |all, one| Some(all && one?))
}

/// The same for npm, as in `^1.2 || >=3 <4`. `None` also for a name such as
/// `latest`, which says nothing about the version.
pub fn fits_npm(wanted: &str, version: &Version) -> Option<bool> {
    if wanted.split("||").nth(MOST_CONDITIONS).is_some() {
        return None;
    }
    let mut answers = wanted.split("||").map(|one| fits_all(one, version));
    answers.try_fold(false, |any, one| Some(any || one?))
}

/// Conditions with spaces between them, also after a sign: `>= 1.2 <2`.
fn fits_all(wanted: &str, version: &Version) -> Option<bool> {
    let mut all = true;
    let mut sign = "";
    for (at, word) in wanted.split_whitespace().enumerate() {
        if at > MOST_CONDITIONS {
            return None;
        }
        if word.chars().all(|letter| "<>=^~".contains(letter)) {
            sign = word;
            continue;
        }
        let word = format!("{sign}{word}").replace('v', "");
        sign = "";
        // `1.2.3` is exactly this one, and `1.2` every one that begins so.
        let numbers = word.split(['-', '+']).next().unwrap_or_default();
        let is_bare = word.starts_with(|first: char| first.is_ascii_digit());
        let sign = match numbers.split('.').count() {
            _ if !is_bare || numbers.contains(['x', 'X', '*']) => "",
            3 => "=",
            _ => "~",
        };
        all &= fits_one(&format!("{sign}{word}"), version)?;
    }
    sign.is_empty().then_some(all)
}

/// Whether nothing that the project asks for fits to the version in use. Then
/// the lock file is older than the manifest, or a setting nobody reads here
/// changes it. `false` as long as one of the asks could mean it.
pub(super) fn none_fits(
    asks: &[&Ask],
    version: Option<&Version>,
    fits: fn(&str, &Version) -> Option<bool>,
    budget: &Budget,
) -> bool {
    let Some(version) = version else {
        return false;
    };
    // What others have to bring does not decide which one it is.
    let mut asks = budget.each(asks).filter(|ask| !ask.peer).peekable();
    let is_asked = asks.peek().is_some();
    is_asked
        && asks.all(|ask| {
            let wanted = ask.wanted.as_deref().filter(|_| !ask.replaced);
            budget.spend(wanted.map_or(0, str::len));
            wanted.is_some_and(|wanted| fits(wanted, version) == Some(false))
        })
}

fn fits_one(wanted: &str, version: &Version) -> Option<bool> {
    let signs = wanted.len() - wanted.trim_start_matches(['=', '<', '>', '~', '^']).len();
    let (sign, rest) = wanted.split_at(signs);
    let (rest, _) = rest.split_once('+').unwrap_or((rest, ""));
    let (numbers, before) = rest.split_once('-').unwrap_or((rest, ""));
    let mut given = Vec::new();
    let mut open = false;
    for number in numbers.split('.') {
        match number.trim() {
            "*" | "x" | "X" => open = true,
            number => given.push(number.parse::<u64>().ok()?),
        }
    }
    if given.is_empty() {
        return open.then_some(true);
    }
    if given.len() > 3 {
        return None;
    }
    let at = |place: usize| given.get(place).copied().unwrap_or(0);
    let mut lowest = Version::of([at(0), at(1), at(2)]);
    if !before.is_empty() {
        lowest.before = parts(before);
    }
    // The first version after all that begin with the given numbers.
    let after = Version::of(raise(&given, given.len() - 1));
    let exact = given.len() == 3;
    Some(match sign {
        ">=" => *version >= lowest,
        "<" => *version < lowest,
        ">" if exact => *version > lowest,
        ">" => *version >= after,
        "<=" if exact => *version <= lowest,
        "<=" => *version < after,
        "=" if exact => *version == lowest,
        "=" => *version >= lowest && *version < after,
        "~" => *version >= lowest && *version < Version::of(raise(&given, given.len().min(2) - 1)),
        "" if open => *version >= lowest && *version < after,
        "" | "^" => {
            // The first number that is not zero must stay the same.
            let place = given.iter().position(|number| *number > 0);
            let place = place.unwrap_or(given.len() - 1);
            *version >= lowest && *version < Version::of(raise(&given, place))
        }
        _ => return None,
    })
}

/// The given numbers with one of them raised, and zeros after it.
fn raise(given: &[u64], place: usize) -> [u64; 3] {
    let mut numbers = [0; 3];
    numbers[..place].copy_from_slice(&given[..place]);
    numbers[place] = given[place].saturating_add(1);
    numbers
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;

    #[test]
    fn puts_versions_in_the_order_of_the_standard() {
        // The example of semver.org, and what plain text would get wrong.
        let order = [
            "0.9.0",
            "0.10.0",
            "1.0.0-alpha",
            "1.0.0-alpha.1",
            "1.0.0-alpha.beta",
            "1.0.0-beta",
            "1.0.0-beta.2",
            "1.0.0-beta.11",
            "1.0.0-rc.1",
            "1.0.0",
            "2.0.0",
            "2.1.0",
            "2.1.1",
            "10.0.0",
        ];
        for (at, older) in order.iter().enumerate() {
            for newer in &order[at + 1..] {
                let [older, newer] = [older, newer].map(|text| Version::parse(text).unwrap());
                assert!(older < newer, "{older:?} {newer:?}");
            }
        }
        // What was added to the version says nothing about its age.
        assert_eq!(Version::parse("1.0.0+one"), Version::parse("1.0.0+two"));
    }

    #[test]
    fn takes_apart_only_real_versions() {
        for wrong in [
            "",
            "1",
            "1.2",
            "1.2.3.4",
            "a.b.c",
            "1.2.99999999999999999999",
        ] {
            assert_eq!(Version::parse(wrong), None, "{wrong}");
        }
        assert!(Version::parse("1.1.3+spec-1.1.0").is_some());
    }

    #[test]
    fn knows_what_cargo_would_take() {
        // From the chapter "Specifying Dependencies".
        let cases = [
            ("1.2.3", "1.9.0", true),
            ("1.2.3", "1.2.2", false),
            ("1.2.3", "2.0.0", false),
            ("1", "1.0.0", true),
            ("0.2.3", "0.2.9", true),
            ("0.2.3", "0.3.0", false),
            ("0.0.3", "0.0.4", false),
            ("0.0", "0.0.9", true),
            ("0.0", "0.1.0", false),
            ("0", "0.9.0", true),
            ("^1.2", "1.3.0", true),
            ("~1.2.3", "1.2.9", true),
            ("~1.2.3", "1.3.0", false),
            ("~1", "1.9.0", true),
            ("*", "7.0.0", true),
            ("1.*", "1.7.0", true),
            ("1.2.*", "1.3.0", false),
            ("=1.2.3", "1.2.3", true),
            ("=1.2.3", "1.2.4", false),
            ("=1.2", "1.2.4", true),
            (">1.2", "1.2.9", false),
            (">1.2", "1.3.0", true),
            ("<=1.2", "1.2.9", true),
            (">=1.2, <1.5", "1.4.0", true),
            (">=1.2, <1.5", "1.5.0", false),
            ("1.0.0-beta.1", "1.0.0-beta.2", true),
            ("0.25.22", "0.25.22+spec-1.1.0", true),
            ("one", "1.0.0", false),
            ("1.2.3.4", "1.2.3", false),
            ("=>1", "1.0.0", false),
            ("18446744073709551615", "1.0.0", false),
        ];
        for (wanted, version, answer) in cases {
            let parsed = Version::parse(version).unwrap();
            let fits = fits(wanted, &parsed) == Some(true);
            assert_eq!(fits, answer, "{wanted} {version}");
        }
        let one = Version::parse("1.0.0").unwrap();
        assert_eq!((fits("one", &one), fits("2", &one)), (None, Some(false)));
        assert_eq!(Version::parse("no version"), None);
        // What comes after the tenth part makes no difference.
        let long = |end: &str| Version::parse(&format!("1.0.0-{}{end}", "a.".repeat(5000)));
        assert_eq!(long("b"), long("c"));
    }

    #[test]
    fn knows_what_npm_would_take() {
        for (wanted, version, answer) in [
            ("^19.0.0", "19.2.0", Some(true)),
            ("^18", "19.2.0", Some(false)),
            ("^17 || ^18 || ^19", "19.2.0", Some(true)),
            ("1.2.3", "1.2.3", Some(true)),
            ("1.2.3", "1.2.4", Some(false)),
            ("v1.2.3", "1.2.3", Some(true)),
            ("1.2", "1.2.9", Some(true)),
            ("1.2", "1.3.0", Some(false)),
            ("1", "1.9.0", Some(true)),
            ("1.x", "1.9.0", Some(true)),
            ("1.2.x", "1.3.0", Some(false)),
            (">=1.2.0 <2.0.0", "1.9.0", Some(true)),
            (">= 1.2 <1.5", "1.5.0", Some(false)),
            ("*", "7.0.0", Some(true)),
            ("", "7.0.0", Some(true)),
            ("latest", "7.0.0", None),
            ("1.0.0 - 2.0.0", "7.0.0", None),
            (">=", "7.0.0", None),
        ] {
            let parsed = Version::parse(version).unwrap();
            assert_eq!(fits_npm(wanted, &parsed), answer, "{wanted} {version}");
        }
    }
}
