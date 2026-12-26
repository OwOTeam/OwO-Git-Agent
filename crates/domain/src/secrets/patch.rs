//! Finds the secrets in the lines that a change adds. Reads what `git diff` and
//! `git log --patch` print, in pieces, because a history can be very long.

use std::fmt;

use super::{Care, Hit, Kind, Level, Scanner, Service, care_for, is_private};

/// Enough for a person to look at.
pub(super) const MOST: usize = 500;
/// Longer lines are data and not text.
pub(super) const LONGEST_LINE: usize = 1 << 20;
/// Enough for every kind of private key.
const LONGEST_KEY: usize = 20_000;

/// A secret and where it is. It stays in the program: only `hint` is shown.
#[derive(Clone, PartialEq, Eq)]
pub struct Found {
    /// None before it is committed.
    pub commit: Option<String>,
    pub path: String,
    /// Counted from one. Zero stands for the whole file.
    pub line: usize,
    pub level: Level,
    pub kind: Kind,
    pub service: Service,
    /// Empty if the file itself is the finding. A private key has all of its
    /// lines, because the first one is the same in many keys.
    pub secret: String,
}

/// Without the secret, so that it cannot get into a log by mistake.
impl fmt::Debug for Found {
    fn fmt(&self, out: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(out, "{:?} {}:{}", self.kind, self.path, self.line)
    }
}

#[derive(Debug, Default)]
pub struct Report {
    pub found: Vec<Found>,
    /// Found after the list was full.
    pub more: usize,
    /// Files with settings that could not be read as text.
    pub unread: Vec<String>,
}

impl Report {
    /// With what was found somewhere else.
    pub fn join(&mut self, other: Report) {
        self.more += other.more;
        self.unread.extend(other.unread);
        for found in other.found {
            self.add(found);
        }
    }

    fn add(&mut self, found: Found) {
        if self.found.len() < MOST {
            self.found.push(found);
        } else {
            self.more += 1;
        }
    }

    fn cannot_read(&mut self, path: &str) {
        if !self.unread.iter().any(|known| known == path) {
            self.unread.push(path.to_owned());
        }
    }
}

pub struct PatchReader {
    report: Report,
    /// A private key whose further lines are still to come.
    key: Option<Found>,
    /// The start of a line whose end has not come yet.
    rest: Vec<u8>,
    too_long: bool,
    commit: Option<String>,
    path: String,
    care: Care,
    scanner: Scanner,
    /// How many lines of the hunk are still to come, before and after.
    old_left: usize,
    new_left: usize,
    number: usize,
}

impl Default for PatchReader {
    fn default() -> Self {
        PatchReader {
            report: Report::default(),
            key: None,
            rest: Vec::new(),
            too_long: false,
            commit: None,
            path: String::new(),
            care: Care::Nothing,
            scanner: Scanner::new(Care::Nothing),
            old_left: 0,
            new_left: 0,
            number: 0,
        }
    }
}

impl PatchReader {
    /// Takes the next piece. It may end in the middle of a line.
    pub fn read(&mut self, mut piece: &[u8]) {
        while let Some(end) = piece.iter().position(|byte| *byte == b'\n') {
            if self.rest.is_empty() && !self.too_long {
                self.line(&piece[..end]);
            } else {
                self.keep(&piece[..end]);
                let line = std::mem::take(&mut self.rest);
                self.line(&line);
                self.too_long = false;
            }
            piece = &piece[end + 1..];
        }
        self.keep(piece);
    }

    pub fn finish(mut self) -> Report {
        let line = std::mem::take(&mut self.rest);
        if !line.is_empty() {
            self.line(&line);
        }
        self.end_key();
        self.report
    }

    /// What was found up to now, for somebody who does not want to wait until
    /// the end. It is not part of the report any more.
    pub fn take(&mut self) -> Vec<Found> {
        std::mem::take(&mut self.report.found)
    }

    /// A file that Git does not know yet: all of its lines are new.
    pub fn new_file(&mut self, path: &str, content: &[u8]) {
        self.start(path);
        self.is_new();
        if content.contains(&0) {
            self.binary();
            return;
        }
        for (index, line) in content.split(|byte| *byte == b'\n').enumerate() {
            self.number = index + 1;
            self.added(line);
        }
    }

    fn keep(&mut self, piece: &[u8]) {
        if self.rest.len() + piece.len() > LONGEST_LINE {
            // The first letters say what kind of line it is.
            self.rest.truncate(1);
            if self.rest.is_empty() {
                self.rest.extend(piece.first());
            }
            self.too_long = true;
        } else if !self.too_long {
            self.rest.extend_from_slice(piece);
        }
    }

    fn line(&mut self, line: &[u8]) {
        if self.old_left == 0 && self.new_left == 0 {
            self.outside(line);
            return;
        }
        let (sign, text) = line.split_first().unwrap_or((&b' ', &[]));
        match sign {
            b'+' => {
                self.added(text);
                self.number += 1;
                self.new_left = self.new_left.saturating_sub(1);
            }
            b'-' => {
                self.end_key();
                self.old_left = self.old_left.saturating_sub(1);
            }
            // "\ No newline at end of file"
            b'\\' => {}
            _ => {
                self.end_key();
                // It was there before. But the name of a value can be in it.
                if self.care != Care::Nothing {
                    self.scanner.line(&String::from_utf8_lossy(text));
                }
                self.number += 1;
                self.old_left = self.old_left.saturating_sub(1);
                self.new_left = self.new_left.saturating_sub(1);
            }
        }
    }

    /// Lines that say which file and which place comes next.
    fn outside(&mut self, line: &[u8]) {
        self.end_key();
        let line = String::from_utf8_lossy(line);
        if let Some(commit) = line.strip_prefix('\0') {
            self.commit = Some(commit.to_owned());
        } else if let Some(names) = line.strip_prefix("diff --git ") {
            self.start(&same_name(names));
        } else if line.starts_with("new file mode") {
            self.is_new();
        } else if let Some(name) = line
            .strip_prefix("rename to ")
            .or_else(|| line.strip_prefix("copy to "))
        {
            self.start(&unquote(name));
            self.is_new();
        } else if line.starts_with("Binary files ") && !line.ends_with(" and /dev/null differ") {
            self.binary();
        } else if let Some(place) = line.strip_prefix("@@ -") {
            let mut parts = place.split(' ');
            let (_, old) = range(parts.next().unwrap_or_default());
            let new = parts.next().unwrap_or_default();
            let (start, new) = range(new.trim_start_matches('+'));
            (self.old_left, self.new_left, self.number) = (old, new, start);
            self.scanner.gap();
        }
    }

    fn start(&mut self, path: &str) {
        self.end_key();
        path.clone_into(&mut self.path);
        self.care = care_for(path);
        self.scanner = Scanner::new(self.care);
    }

    fn is_new(&mut self) {
        if is_private(&self.path) {
            // Tests and examples need such files too.
            let level = match self.care {
                Care::Text => Level::Ask,
                _ => Level::Stop,
            };
            let whole = Hit {
                level,
                kind: Kind::File,
                service: None,
                start: 0,
                end: 0,
            };
            self.found(&whole, 0, "");
        }
    }

    fn binary(&mut self) {
        // Pictures and programs are no surprise. Settings are.
        if self.care == Care::Settings {
            self.report.cannot_read(&self.path);
        }
    }

    fn added(&mut self, text: &[u8]) {
        if self.care == Care::Nothing {
            return;
        }
        if self.too_long {
            self.report.cannot_read(&self.path);
            return;
        }
        let text = String::from_utf8_lossy(text);
        let text = text.trim_end_matches('\r');
        if let Some(key) = &mut self.key {
            if !text.contains("-----") && key.secret.len() < LONGEST_KEY {
                key.secret.push_str(text.trim());
                return;
            }
            self.end_key();
        }
        for hit in self.scanner.line(text) {
            self.found(&hit, self.number, &text[hit.start..hit.end]);
        }
    }

    fn found(&mut self, hit: &Hit, line: usize, secret: &str) {
        let found = Found {
            commit: self.commit.clone(),
            path: self.path.clone(),
            line,
            level: hit.level,
            kind: hit.kind,
            service: hit.service,
            secret: secret.trim().to_owned(),
        };
        if hit.kind == Kind::PrivateKey && !secret.contains("-----END ") {
            self.key = Some(found);
        } else {
            self.report.add(found);
        }
    }

    fn end_key(&mut self) {
        if let Some(key) = self.key.take() {
            self.report.add(key);
        }
    }
}

/// `12,3` is three lines from line 12, and `12` is one.
fn range(text: &str) -> (usize, usize) {
    let (start, count) = text.split_once(',').unwrap_or((text, "1"));
    (start.parse().unwrap_or(1), count.parse().unwrap_or(0))
}

/// The name in `a/name b/name`. It can have spaces in it, but both halves are
/// the same: a file with a new name has a line of its own for that.
fn same_name(names: &str) -> String {
    let half = names.len() / 2;
    let second = names.get(half + 1..).unwrap_or_default();
    let name = unquote(second);
    name.strip_prefix("b/").unwrap_or(&name).to_owned()
}

/// Git writes names with quotes, tabs or line breaks as `"a\tb"`.
fn unquote(name: &str) -> String {
    let Some(inner) = name
        .strip_prefix('"')
        .and_then(|rest| rest.strip_suffix('"'))
    else {
        return name.to_owned();
    };
    let mut bytes = Vec::with_capacity(inner.len());
    let mut rest = inner.bytes();
    while let Some(byte) = rest.next() {
        if byte != b'\\' {
            bytes.push(byte);
            continue;
        }
        match rest.next() {
            Some(b'n') => bytes.push(b'\n'),
            Some(b't') => bytes.push(b'\t'),
            Some(b'r') => bytes.push(b'\r'),
            Some(first @ b'0'..=b'3') => {
                let mut value = first - b'0';
                for digit in rest.by_ref().take(2) {
                    value = value.wrapping_mul(8).wrapping_add(digit.wrapping_sub(b'0'));
                }
                bytes.push(value);
            }
            Some(other) => bytes.push(other),
            None => {}
        }
    }
    String::from_utf8_lossy(&bytes).into_owned()
}
