//! On which operating systems a package is used at all.

use std::collections::BTreeSet;
use std::sync::{Arc, LazyLock};

use serde::Serialize;

use super::Text;

/// Conditions inside of conditions. No real one goes that deep.
const DEEPEST: usize = 20;
/// Whoever names more systems than this says nothing any more.
const MOST: usize = 12;
/// Longer names are cut, as they are noted for every package. Real ones have
/// about ten letters.
const LONGEST: usize = 40;

/// The systems a package can be used on. Everywhere, if both are empty. At most
/// one of them has something in it.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize)]
pub struct Systems {
    pub only: BTreeSet<Text>,
    pub except: BTreeSet<Text>,
}

impl Systems {
    fn only(name: &str) -> Self {
        Systems {
            only: BTreeSet::from([cut(name)]),
            except: BTreeSet::new(),
        }
    }

    fn everywhere(&self) -> bool {
        self.only.is_empty() && self.except.is_empty()
    }

    fn limited(self) -> Self {
        if self.only.len().max(self.except.len()) > MOST {
            return Systems::default();
        }
        self
    }

    /// The other systems.
    fn turned(self) -> Self {
        Systems {
            only: self.except,
            except: self.only,
        }
    }

    /// The field `os` in npm: `["darwin", "linux"]` or `["!win32"]`.
    pub fn of_npm<'a>(names: impl IntoIterator<Item = &'a str>) -> Self {
        let mut systems = Systems::default();
        let names: Vec<&str> = names.into_iter().take(MOST + 1).collect();
        if names.len() > MOST {
            return systems;
        }
        for name in names {
            match name.strip_prefix('!') {
                Some(name) => systems.except.insert(plain_name(name)),
                None => systems.only.insert(plain_name(name)),
            };
        }
        if !systems.only.is_empty() {
            systems.except.clear();
        }
        systems.limited()
    }

    /// The condition in `[target.'cfg(windows)'.dependencies]` of Cargo, or
    /// the name of a target such as `x86_64-pc-windows-msvc`. A condition that
    /// is about something else, such as the processor, says nothing here.
    pub fn of_cargo(condition: &str) -> Self {
        let inner = condition.trim().strip_prefix("cfg(");
        if let Some(inner) = inner.and_then(|text| text.strip_suffix(')')) {
            return Cfg::read(inner, 0).systems;
        }
        let known = [
            ("windows", "windows"),
            ("linux-android", "android"),
            ("linux", "linux"),
            ("darwin", "macos"),
            ("freebsd", "freebsd"),
        ];
        let found = known.iter().find(|(part, _)| condition.contains(part));
        found.map_or(Systems::default(), |(_, name)| Systems::only(name))
    }

    /// Most packages are for all systems, so these share a single one.
    pub fn shared(self) -> Arc<Systems> {
        static EVERYWHERE: LazyLock<Arc<Systems>> = LazyLock::new(Arc::default);
        if self.everywhere() {
            Arc::clone(&EVERYWHERE)
        } else {
            Arc::new(self)
        }
    }

    /// Used on the systems of either. If one of them already says it, it is
    /// shared: thousands of packages can have the same ones.
    pub fn either(a: &Arc<Systems>, b: &Arc<Systems>) -> Arc<Systems> {
        if a == b || a.everywhere() {
            Arc::clone(a)
        } else if b.everywhere() {
            Arc::clone(b)
        } else {
            Arc::new(a.or(b))
        }
    }

    /// Used only on the systems of both, and shared in the same way.
    pub fn both(a: &Arc<Systems>, b: &Arc<Systems>) -> Arc<Systems> {
        if a == b || b.everywhere() {
            Arc::clone(a)
        } else if a.everywhere() {
            Arc::clone(b)
        } else {
            Arc::new(a.and(b))
        }
    }

    /// Used on the systems of either.
    pub fn or(&self, other: &Systems) -> Systems {
        if self.everywhere() || other.everywhere() {
            return Systems::default();
        }
        let either = match (self.only.is_empty(), other.only.is_empty()) {
            (false, false) => Systems {
                only: &self.only | &other.only,
                except: BTreeSet::new(),
            },
            (true, true) => Systems {
                only: BTreeSet::new(),
                except: &self.except & &other.except,
            },
            (false, true) => Systems {
                only: BTreeSet::new(),
                except: &other.except - &self.only,
            },
            (true, false) => return other.or(self),
        };
        either.limited()
    }

    /// Used only on the systems of both. If there is none, the files contradict
    /// each other, and the first one counts.
    pub fn and(&self, other: &Systems) -> Systems {
        if self.everywhere() {
            return other.clone();
        }
        if other.everywhere() {
            return self.clone();
        }
        let both = match (self.only.is_empty(), other.only.is_empty()) {
            (false, false) => Systems {
                only: &self.only & &other.only,
                except: BTreeSet::new(),
            },
            (true, true) => Systems {
                only: BTreeSet::new(),
                except: &self.except | &other.except,
            },
            (false, true) => Systems {
                only: &self.only - &other.except,
                except: BTreeSet::new(),
            },
            (true, false) => return other.and(self),
        };
        if both.everywhere() {
            self.clone()
        } else {
            both.limited()
        }
    }
}

/// Every package manager has names of its own for the same systems.
fn plain_name(name: &str) -> Text {
    match name {
        "win32" => "windows",
        "darwin" => "macos",
        name => return cut(name),
    }
    .into()
}

fn cut(name: &str) -> Text {
    let end = name.char_indices().nth(LONGEST);
    end.map_or(name, |(end, _)| &name[..end]).into()
}

/// What a condition says about systems.
struct Cfg {
    systems: Systems,
    /// It says nothing else, so it can also be turned around.
    exact: bool,
}

impl Cfg {
    fn unknown() -> Self {
        Cfg {
            systems: Systems::default(),
            exact: false,
        }
    }

    fn read(text: &str, depth: usize) -> Self {
        let text = text.trim();
        if depth > DEEPEST {
            return Cfg::unknown();
        }
        if let Some((name, inner)) = text.split_once('(')
            && let Some(inner) = inner.strip_suffix(')')
        {
            let parts = split(inner).into_iter();
            let mut parts = parts.map(|part| Cfg::read(part, depth + 1));
            return match name.trim() {
                "not" => parts.next().map_or(Cfg::unknown(), Cfg::turned),
                "any" => parts.reduce(Cfg::or).unwrap_or(Cfg::unknown()),
                "all" => parts.reduce(Cfg::and).unwrap_or(Cfg::unknown()),
                _ => Cfg::unknown(),
            };
        }
        let systems = match text.split_once('=') {
            Some((name, value)) if name.trim() == "target_os" => {
                Systems::only(value.trim().trim_matches('"'))
            }
            Some((name, value)) if name.trim() == "target_family" => {
                match value.trim().trim_matches('"') {
                    "windows" => Systems::only("windows"),
                    "unix" => Systems::only("windows").turned(),
                    _ => return Cfg::unknown(),
                }
            }
            None if text == "windows" => Systems::only("windows"),
            None if text == "unix" => Systems::only("windows").turned(),
            _ => return Cfg::unknown(),
        };
        Cfg {
            systems,
            exact: true,
        }
    }

    fn turned(self) -> Self {
        if !self.exact || self.systems.everywhere() {
            return Cfg::unknown();
        }
        Cfg {
            systems: self.systems.turned(),
            exact: true,
        }
    }

    fn or(self, other: Self) -> Self {
        Cfg {
            systems: self.systems.or(&other.systems),
            exact: self.exact && other.exact,
        }
    }

    fn and(self, other: Self) -> Self {
        Cfg {
            systems: self.systems.and(&other.systems),
            exact: self.exact && other.exact,
        }
    }
}

/// Splits at the commas that are not inside of further brackets.
fn split(text: &str) -> Vec<&str> {
    let mut parts = Vec::new();
    let (mut start, mut depth) = (0, 0_usize);
    for (at, letter) in text.char_indices() {
        match letter {
            '(' => depth += 1,
            ')' => depth = depth.saturating_sub(1),
            ',' if depth == 0 => {
                parts.push(&text[start..at]);
                start = at + 1;
            }
            _ => {}
        }
    }
    parts.push(&text[start..]);
    // A comma may follow the last one.
    parts.retain(|part| !part.trim().is_empty());
    parts
}

#[cfg(test)]
mod tests {
    use super::*;

    fn words(systems: &Systems) -> String {
        let only = systems.only.iter().map(Text::to_string);
        let except = systems.except.iter().map(|name| format!("!{name}"));
        only.chain(except).collect::<Vec<_>>().join(" ")
    }

    #[test]
    fn understands_the_conditions_of_cargo() {
        let cases = [
            ("cfg(windows)", "windows"),
            ("cfg(unix)", "!windows"),
            ("cfg(not(windows))", "!windows"),
            ("cfg(target_os = \"macos\")", "macos"),
            ("cfg(any(windows, target_os = \"macos\"))", "macos windows"),
            (
                "cfg(not(any(windows, target_os = \"macos\")))",
                "!macos !windows",
            ),
            ("cfg(any(windows, target_os = \"macos\",))", "macos windows"),
            (
                "cfg(all(unix, not(target_os = \"macos\")))",
                "!macos !windows",
            ),
            ("cfg(target_family = \"windows\")", "windows"),
            // The processor is not a system, but the rest still counts.
            ("cfg(all(windows, target_arch = \"x86\"))", "windows"),
            ("cfg(any(windows, target_arch = \"x86\"))", ""),
            ("cfg(not(all(windows, target_arch = \"x86\")))", ""),
            ("cfg(target_arch = \"wasm32\")", ""),
            ("cfg(any())", ""),
            ("cfg(", ""),
            ("x86_64-pc-windows-msvc", "windows"),
            ("aarch64-apple-darwin", "macos"),
            ("aarch64-linux-android", "android"),
        ];
        for (condition, expected) in cases {
            assert_eq!(
                words(&Systems::of_cargo(condition)),
                expected,
                "{condition}"
            );
        }
        let deep = format!("cfg({}windows{})", "not(".repeat(9000), ")".repeat(9000));
        assert_eq!(words(&Systems::of_cargo(&deep)), "");
    }

    #[test]
    fn understands_the_names_of_npm() {
        let of = |names: &[&str]| words(&Systems::of_npm(names.iter().copied()));
        assert_eq!(of(&["darwin", "linux"]), "linux macos");
        assert_eq!(of(&["!win32"]), "!windows");
        assert_eq!(of(&["freebsd", "!win32"]), "freebsd");
        assert_eq!(of(&[]), "");
        let many: Vec<String> = (0..50_000).map(|at| format!("system{at}")).collect();
        assert_eq!(words(&Systems::of_npm(many.iter().map(String::as_str))), "");
        // One after the other, this would take minutes without a limit.
        let any = many.iter().map(|name| format!("target_os = \"{name}\""));
        let any = any.collect::<Vec<_>>().join(", ");
        assert_eq!(words(&Systems::of_cargo(&format!("cfg(any({any}))"))), "");
        // One long name could stand in front of thousands of packages.
        let long = "x".repeat(5000);
        assert_eq!(of(&[&long]).len(), LONGEST);
        let condition = format!("cfg(target_os = \"{long}\")");
        assert_eq!(words(&Systems::of_cargo(&condition)).len(), LONGEST);
    }

    #[test]
    fn adds_up_what_several_places_say() {
        let of = Systems::of_cargo;
        let two = of("cfg(any(windows, target_os = \"macos\"))");
        // Asked for on both sides of a condition: used everywhere.
        assert_eq!(words(&two.or(&two.clone().turned())), "");
        assert_eq!(words(&two.or(&of("cfg(unix)"))), "");
        assert_eq!(words(&of("cfg(windows)").or(&two)), "macos windows");
        assert_eq!(words(&two.or(&Systems::default())), "");
        assert_eq!(words(&two.and(&of("cfg(unix)"))), "macos");
        assert_eq!(words(&two.and(&Systems::default())), "macos windows");
        // Cannot be, so the first one counts.
        assert_eq!(words(&of("cfg(windows)").and(&of("cfg(unix)"))), "windows");
    }
}
