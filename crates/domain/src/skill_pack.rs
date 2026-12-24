//! The skill that comes with this program, and what became of a copy of it.
//!
//! A copy carries its own checksum. So the files alone tell its state, also in
//! a project that somebody else prepared on another computer.

use serde::Serialize;

use crate::diff::fingerprint;
use crate::release::is_newer;
use crate::skill::read_skill;

const MAIN: &str = "SKILL.md";
const CHECKSUM: &str = "checksum:";
const VERSION: &str = "version:";

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct PackFile {
    /// Inside the folder of the skill, with `/`.
    pub path: String,
    pub text: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum CopyState {
    Missing,
    /// The same as in this program, whatever version it came from.
    Current,
    /// From an older version, and nobody has changed it.
    Older,
    /// From a newer version, for example of somebody else in the project.
    Newer,
    /// Changed by hand, or something else with the same name.
    Edited,
}

/// The files as they are written to the disk, with the checksum in its place.
pub fn seal(own: &[PackFile]) -> Vec<PackFile> {
    let sum = checksum(own);
    own.iter()
        .map(|file| {
            let mut head = Head::of(file);
            let lines = file.text.lines().map(|line| match head.reads(line) {
                Some((CHECKSUM, _)) => {
                    let indent = &line[..line.len() - line.trim_start().len()];
                    format!("{indent}{CHECKSUM} {sum}\n")
                }
                _ => format!("{line}\n"),
            });
            PackFile {
                path: file.path.clone(),
                text: lines.collect(),
            }
        })
        .collect()
}

/// What a copy is, compared with the files of this program.
pub fn judge(found: &[PackFile], own: &[PackFile]) -> CopyState {
    if found.is_empty() {
        return CopyState::Missing;
    }
    let sum = checksum(found);
    if sum == checksum(own) {
        return CopyState::Current;
    }
    if stamp(found, CHECKSUM) != Some(&sum) {
        return CopyState::Edited;
    }
    match (version(found), version(own)) {
        (Some(found), Some(own)) if is_newer(&found, &own) => CopyState::Newer,
        _ => CopyState::Older,
    }
}

pub fn version(files: &[PackFile]) -> Option<String> {
    let main = files.iter().find(|file| file.path == MAIN)?;
    read_skill(&main.text, "").version
}

/// Of the whole content. Ends of lines do not count, because Git may change
/// them, and neither does the version: a new one alone changes nothing.
fn checksum(files: &[PackFile]) -> String {
    let mut files: Vec<&PackFile> = files.iter().collect();
    files.sort_by(|one, two| one.path.cmp(&two.path));
    let mut all = String::new();
    for file in files {
        all.push_str(&file.path);
        let mut head = Head::of(file);
        for line in file.text.lines().filter(|line| head.reads(line).is_none()) {
            all.push('\n');
            all.push_str(line);
        }
        all.push('\0');
    }
    fingerprint(all.as_bytes())
}

fn stamp<'a>(files: &'a [PackFile], name: &str) -> Option<&'a str> {
    let main = files.iter().find(|file| file.path == MAIN)?;
    let mut head = Head::of(main);
    let mut found = main.text.lines().filter_map(|line| head.reads(line));
    found.find(|(own, _)| *own == name).map(|(_, value)| value)
}

/// Finds the two lines about the copy itself in the head of the main file.
struct Head {
    inside: bool,
    /// Lines with `---` that are still to come.
    marks: u8,
}

impl Head {
    fn of(file: &PackFile) -> Self {
        Head {
            inside: false,
            marks: if file.path == MAIN { 2 } else { 0 },
        }
    }

    fn reads<'a>(&mut self, line: &'a str) -> Option<(&'static str, &'a str)> {
        if self.marks > 0 && line.trim_end() == "---" {
            self.marks -= 1;
            self.inside = self.marks == 1;
        }
        let line = line.trim();
        let names = [VERSION, CHECKSUM].into_iter();
        names
            .filter(|_| self.inside)
            .find_map(|name| Some((name, line.strip_prefix(name)?.trim())))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn pack(version: &str, body: &str) -> Vec<PackFile> {
        let head =
            format!("---\nname: x\nmetadata:\n  version: \"{version}\"\n  checksum: none\n---\n");
        vec![
            PackFile {
                path: MAIN.into(),
                text: format!("{head}{body}\n"),
            },
            PackFile {
                path: "references/a.md".into(),
                text: "version: 1\n".into(),
            },
        ]
    }

    #[test]
    fn a_copy_tells_what_became_of_it() {
        let own = pack("0.2.0", "New");
        let copy = seal(&own);
        assert!(!copy[0].text.contains("none"), "{}", copy[0].text);
        assert_eq!(judge(&copy, &own), CopyState::Current);
        assert_eq!(judge(&[], &own), CopyState::Missing);
        assert_eq!(version(&copy).as_deref(), Some("0.2.0"));

        assert_eq!(judge(&seal(&pack("0.1.0", "Old")), &own), CopyState::Older);
        assert_eq!(judge(&seal(&pack("0.3.0", "Next")), &own), CopyState::Newer);
        // Only the number is different, so there is nothing to update.
        assert_eq!(
            judge(&seal(&pack("0.1.0", "New")), &own),
            CopyState::Current
        );
    }

    #[test]
    fn a_change_by_hand_is_noticed_but_not_other_ends_of_lines() {
        let own = pack("0.2.0", "New");
        let old = seal(&pack("0.1.0", "Old"));
        let changed = |change: &dyn Fn(&mut Vec<PackFile>)| {
            let mut copy = old.clone();
            change(&mut copy);
            judge(&copy, &own)
        };
        let windows = |copy: &mut Vec<PackFile>| {
            for file in copy {
                file.text = file.text.replace('\n', "\r\n");
            }
        };
        assert_eq!(changed(&windows), CopyState::Older);
        assert_eq!(
            changed(&|copy| copy[0].text.push_str("Mine\n")),
            CopyState::Edited
        );
        // Outside of the head, such a line is content like any other.
        assert_eq!(
            changed(&|copy| copy[1].text = "version: 2\n".into()),
            CopyState::Edited
        );
        assert_eq!(changed(&|copy| copy.truncate(1)), CopyState::Edited);
        assert_eq!(changed(&|copy| copy.remove(0).path.clear()), {
            CopyState::Edited
        });
    }
}
