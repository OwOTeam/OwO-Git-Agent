//! What a project sets for all its parts since Yarn 2: `resolutions` in the
//! `package.json` beside the lock file, and the catalogs in `.yarnrc.yml`. The
//! lock file has the words that come out of it, and not the ones of a manifest.
//! See <https://yarnpkg.com/configuration/manifest#resolutions> and
//! <https://yarnpkg.com/features/catalogs>.

use std::collections::HashMap;

use super::super::package_json::sign;
use super::super::{Ask, Budget, Text};
use super::Locked;

/// No `Debug` here and below: an address could hold a password.
#[derive(Default)]
pub struct Rules {
    resolutions: HashMap<Text, Vec<Resolution>>,
    /// By the name of the catalog and the one of the package.
    catalogs: HashMap<(Text, Text), Text>,
}

/// `"react": "19.2.0"`, or `"parent@npm:1.0.0/react@npm:^18": "19.2.0"`.
pub struct Resolution {
    /// Only what this package needs, and only in this version if there is one.
    by: Option<(Text, Option<Text>)>,
    name: Text,
    /// Only for these words.
    wanted: Option<Text>,
    instead: Text,
}

impl Resolution {
    /// `None` for what Yarn does not understand either, such as `**/react`.
    pub fn parse(pattern: &str, instead: &str) -> Option<Resolution> {
        let (first, rest) = specifier(pattern)?;
        let (by, (name, wanted)) = match rest {
            "" => (None, first),
            rest => {
                let (second, "") = specifier(rest)? else {
                    return None;
                };
                (Some(first), second)
            }
        };
        Some(Resolution {
            by: by.map(|(name, version)| (name.into(), version.map(Text::from))),
            name: name.into(),
            wanted: wanted.map(Text::from),
            instead: Text::whole(instead),
        })
    }
}

type Specifier<'a> = (&'a str, Option<&'a str>);

/// The name at the beginning, what follows its `@`, and the rest after a `/`.
fn specifier(text: &str) -> Option<(Specifier<'_>, &str)> {
    let scope = match text.starts_with('@') {
        true => text.find('/')? + 1,
        false => 0,
    };
    let length = text[scope..].find(['/', '@']);
    let (name, rest) = text.split_at(length.map_or(text.len(), |length| scope + length));
    if name.len() == scope || name.contains('*') {
        return None;
    }
    let (wanted, rest) = match rest.strip_prefix('@') {
        Some(rest) => {
            let (wanted, rest) = rest.split_at(rest.find('/').unwrap_or(rest.len()));
            (Some(wanted), rest)
        }
        None => (None, rest),
    };
    Some(((name, wanted), rest.strip_prefix('/').unwrap_or(rest)))
}

/// Without what Yarn puts in front of a version.
fn plain(wanted: &str) -> &str {
    wanted.strip_prefix("npm:").unwrap_or(wanted)
}

impl Rules {
    /// The catalogs with their name, the one of the package and what is wanted.
    /// The one that `catalog:` stands for has an empty name.
    pub fn new<'a>(
        resolutions: Vec<Resolution>,
        catalogs: impl IntoIterator<Item = (&'a str, &'a str, &'a str)>,
    ) -> Rules {
        let mut rules = Rules::default();
        for one in resolutions {
            let known = rules.resolutions.entry(one.name.clone());
            known.or_default().push(one);
        }
        for (catalog, name, wanted) in catalogs {
            let key = (Text::from(catalog), Text::from(name));
            rules.catalogs.insert(key, Text::whole(wanted));
        }
        rules
    }

    /// The words for what a manifest asks for, if they are others.
    pub(super) fn for_ask(&self, ask: &Ask, budget: &Budget) -> Option<&str> {
        let fits = |wanted: &str| {
            budget.spend(ask.key.len() + wanted.len());
            let mut words = [wanted, plain(wanted)].into_iter();
            words.any(|wanted| ask.sign == sign(&ask.key, wanted))
        };
        let known = self.resolutions.get(ask.key.as_str());
        let mut known = budget.each(known.into_iter().flatten());
        let set = known.find(|one| one.by.is_none() && one.wanted.as_deref().is_none_or(fits));
        match set {
            Some(set) => Some(self.instead(set)),
            None => self.in_catalog(&ask.key, ask.catalog.as_deref()?),
        }
    }

    /// The same for what a package in the lock file needs.
    pub(super) fn for_need(
        &self,
        by: &Locked,
        name: &str,
        wanted: &str,
        budget: &Budget,
    ) -> Option<&str> {
        let same = |one: &str, other: &str| plain(one) == plain(other);
        let mut known = budget.each(self.resolutions.get(name).into_iter().flatten());
        let set = known.find(|one| {
            let for_all = one.by.as_ref().is_none_or(|(name, version)| {
                let real = version.as_deref().zip(by.version.as_deref());
                *name == by.name && (version.is_none() || real.is_some_and(|(a, b)| same(a, b)))
            });
            for_all && one.wanted.as_deref().is_none_or(|one| same(one, wanted))
        })?;
        Some(self.instead(set))
    }

    /// Even here, `catalog:` can lead to the version.
    fn instead<'a>(&'a self, set: &'a Resolution) -> &'a str {
        let catalog = set.instead.strip_prefix("catalog:");
        let shared = catalog.and_then(|catalog| self.in_catalog(&set.name, catalog));
        shared.unwrap_or(&set.instead)
    }

    fn in_catalog(&self, name: &str, catalog: &str) -> Option<&str> {
        let key = (Text::from(catalog), Text::from(name));
        self.catalogs.get(&key).map(Text::as_str)
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;

    #[test]
    fn takes_patterns_apart() {
        let parts = |pattern: &str| {
            let one = Resolution::parse(pattern, "1")?;
            let part = |name: &str, more: Option<&Text>| match more {
                Some(more) => format!("{name} {more}"),
                None => name.to_owned(),
            };
            let by = one.by.as_ref();
            let by = by.map(|(name, version)| part(name, version.as_ref()));
            Some((by.unwrap_or_default(), part(&one.name, one.wanted.as_ref())))
        };
        for (pattern, by, name) in [
            ("react", "", "react"),
            ("@a/b", "", "@a/b"),
            ("react@npm:^18", "", "react npm:^18"),
            ("parent/react", "parent", "react"),
            ("@a/b/@c/d", "@a/b", "@c/d"),
            (
                "@a/b@npm:1.0.0/react@npm:^18",
                "@a/b npm:1.0.0",
                "react npm:^18",
            ),
        ] {
            let expected = Some((by.to_owned(), name.to_owned()));
            assert_eq!(parts(pattern), expected, "{pattern}");
        }
        for wrong in ["", "**/react", "a/b/c", "@a", "/a", "*"] {
            assert_eq!(parts(wrong), None, "{wrong}");
        }
    }

    #[test]
    fn a_pattern_can_be_for_some_words_only() {
        let set = |pattern| Resolution::parse(pattern, "catalog:").unwrap();
        let rules = Rules::new(vec![set("react@npm:^18")], [("", "react", "^19")]);
        let budget = Budget::default();
        let ask = |wanted| super::super::super::package_json::ask("react", wanted, false);
        assert_eq!(rules.for_ask(&ask("^18"), &budget), Some("^19"));
        assert_eq!(rules.for_ask(&ask("^17"), &budget), None);
        assert_eq!(rules.for_ask(&ask("catalog:"), &budget), Some("^19"));
        assert_eq!(rules.for_ask(&ask("catalog:other"), &budget), None);
        let by = Locked::default();
        let for_need = |wanted| rules.for_need(&by, "react", wanted, &budget);
        assert_eq!(for_need("npm:^18"), Some("^19"));
        assert_eq!(for_need("npm:^17"), None);
    }
}
