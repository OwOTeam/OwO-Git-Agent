//! Size and checksum of files that are too large to be shown.

use std::io::Write;

use md5::{Digest, Md5};
use serde::Serialize;

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Facts {
    /// In bytes.
    pub size: u64,
    /// The same as `md5sum` prints. `None` where nobody asked: the whole file
    /// has to be read for it.
    pub md5: Option<String>,
}

/// Counts and sums up what is written to it and keeps nothing. For Go readers:
/// an `io.Writer`, like the ones of `crypto/md5`.
#[derive(Default)]
pub struct Measure {
    size: u64,
    md5: Md5,
}

impl Write for Measure {
    fn write(&mut self, bytes: &[u8]) -> std::io::Result<usize> {
        self.size += bytes.len() as u64;
        self.md5.update(bytes);
        Ok(bytes.len())
    }

    fn flush(&mut self) -> std::io::Result<()> {
        Ok(())
    }
}

impl Measure {
    pub fn facts(self) -> Facts {
        let sum = self.md5.finalize();
        Facts {
            size: self.size,
            md5: Some(sum.iter().map(|byte| format!("{byte:02x}")).collect()),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn agrees_with_md5sum() {
        let sum = |parts: &[&str]| {
            let mut measure = Measure::default();
            for part in parts {
                measure.write_all(part.as_bytes()).unwrap();
            }
            measure.facts()
        };
        assert_eq!(sum(&[]).md5.unwrap(), "d41d8cd98f00b204e9800998ecf8427e");
        let hello = sum(&["hel", "lo\n"]);
        assert_eq!(hello.size, 6);
        assert_eq!(hello.md5.unwrap(), "b1946ac92492d2347c6235b4d2611184");
    }
}
