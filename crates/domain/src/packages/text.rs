//! Text from a file of a project. One text can belong to thousands of entries,
//! so it is cut to what can matter, and copies share it. And it can be an
//! address with a password, which nobody may ever see.

use std::borrow::{Borrow, Cow};
use std::fmt;
use std::ops::Deref;
use std::sync::Arc;

use serde::{Serialize, Serializer};

/// Longer names, versions and licences are cut. No real one is that long.
pub(super) const LONGEST: usize = 300;

/// A copy is only a pointer, as with a string in Go. Every copy of a `String`
/// takes memory of its own.
#[derive(Clone, Default, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Text(Arc<str>);

impl Text {
    /// For what is shown. Ends with `…` if something is missing, and has no
    /// password: this is the one place where it is taken out for all files.
    pub fn cut(from: &str) -> Text {
        let from = &*without_user(from);
        match from.char_indices().nth(LONGEST) {
            Some((end, _)) => Text(format!("{}…", &from[..end]).into()),
            None => Text::whole(from),
        }
    }

    /// For what has to be compared letter by letter, such as the name of an
    /// entry in a lock file. It is never shown.
    pub fn whole(from: &str) -> Text {
        Text(from.into())
    }

    pub fn as_str(&self) -> &str {
        &self.0
    }

    /// Whether both are the same piece of memory.
    pub fn is_shared_with(&self, other: &Text) -> bool {
        Arc::ptr_eq(&self.0, &other.0)
    }
}

/// Letters of a text that are looked at. An address is shown to its first 300.
const FAR_ENOUGH: usize = 3000;

/// `https://name:password@a.b/c` without what stands in front of the `@`.
fn without_user(text: &str) -> Cow<'_, str> {
    let end = text.char_indices().nth(FAR_ENOUGH);
    let mut rest = end.map_or(text, |(end, _)| &text[..end]);
    if !rest.contains("//") {
        return Cow::Borrowed(text);
    }
    let mut shown = String::new();
    while let Some(at) = rest.find("//") {
        let (before, after) = rest.split_at(at + 2);
        shown.push_str(before);
        let length = after.find(['/', '?', '#', ' ']);
        let server = &after[..length.unwrap_or(after.len())];
        rest = match server.rfind('@') {
            Some(at) => &after[at + 1..],
            // The `@` could be in the part that nobody looked at.
            None if length.is_none() && end.is_some() => "…",
            None => after,
        };
    }
    shown.push_str(rest);
    Cow::Owned(shown)
}

// What follows lets it be used like a `&str`.

impl Deref for Text {
    type Target = str;

    fn deref(&self) -> &str {
        &self.0
    }
}

/// Finds it in a `HashMap` by a `&str`.
impl Borrow<str> for Text {
    fn borrow(&self) -> &str {
        &self.0
    }
}

impl From<&str> for Text {
    fn from(from: &str) -> Text {
        Text::cut(from)
    }
}

impl PartialEq<str> for Text {
    fn eq(&self, other: &str) -> bool {
        self.as_str() == other
    }
}

impl PartialEq<&str> for Text {
    fn eq(&self, other: &&str) -> bool {
        self.as_str() == *other
    }
}

impl fmt::Debug for Text {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        fmt::Debug::fmt(self.as_str(), formatter)
    }
}

impl fmt::Display for Text {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(self)
    }
}

impl Serialize for Text {
    fn serialize<S: Serializer>(&self, to: S) -> Result<S::Ok, S::Error> {
        // Also for a text that was never cut.
        to.serialize_str(&without_user(self))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn nobody_sees_the_password_of_an_address() {
        let long = format!("https://me:{}@a.b/c", "x".repeat(5000));
        for (from, shown) in [
            ("https://me:secret@a.b/c", "https://a.b/c"),
            ("git+ssh://git:se@cret@a.b", "git+ssh://a.b"),
            ("//secret@a.b/c d//secret@e", "//a.b/c d//e"),
            ("https://a.b/@c/d", "https://a.b/@c/d"),
            (&long, "https://…"),
            ("@a/b", "@a/b"),
            ("", ""),
        ] {
            assert_eq!(Text::cut(from), shown, "{from}");
        }
    }

    #[test]
    fn a_long_text_is_cut_and_a_copy_is_shared() {
        let long = Text::cut(&"名".repeat(5000));
        assert_eq!(long, format!("{}…", "名".repeat(LONGEST)).as_str());
        // Cutting it again changes nothing.
        assert_eq!(Text::cut(&long), long);
        assert_eq!(Text::cut(&"名".repeat(LONGEST)).chars().count(), LONGEST);
        assert!(long.clone().is_shared_with(&long));
        assert!(!Text::cut(&long).is_shared_with(&long));
    }
}
