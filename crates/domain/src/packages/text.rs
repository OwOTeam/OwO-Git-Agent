//! Text from a file of a project. One text can belong to thousands of entries,
//! so it is cut to what can matter, and copies share it.

use std::borrow::Borrow;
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
    /// Ends with `…` if something is missing.
    pub fn cut(from: &str) -> Text {
        match from.char_indices().nth(LONGEST) {
            Some((end, _)) => Text(format!("{}…", &from[..end]).into()),
            None => Text::whole(from),
        }
    }

    /// For what has to be compared letter by letter, such as the name of an
    /// entry in a lock file.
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
        to.serialize_str(self)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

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
