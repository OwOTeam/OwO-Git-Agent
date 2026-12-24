//! Splits a file with conflict markers into blocks and puts it back together.
//!
//! Every text keeps its line endings, so joining the parts gives the original
//! file byte for byte.

use std::collections::BTreeMap;

use serde::Serialize;

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum Segment {
    Common { text: String },
    Conflict(ConflictBlock),
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct ConflictBlock {
    pub index: usize,
    pub ours: String,
    /// Text both sides started from, when it is known.
    pub base: Option<String>,
    pub theirs: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ConflictError {
    /// A marker is missing or out of order.
    Malformed { line: usize },
    /// No text was given for this block.
    Unresolved { index: usize },
}

enum Part {
    Common,
    Ours,
    Base,
    Theirs,
}

pub fn parse_conflicts(text: &str) -> Result<Vec<Segment>, ConflictError> {
    let mut segments = Vec::new();
    let mut part = Part::Common;
    let mut common = String::new();
    let mut block = new_block(0);
    let mut count = 0;

    for (number, line) in text.split_inclusive('\n').enumerate() {
        let malformed = Err(ConflictError::Malformed { line: number + 1 });
        match part {
            Part::Common => {
                if is_marker(line, '<') {
                    if !common.is_empty() {
                        segments.push(Segment::Common {
                            text: std::mem::take(&mut common),
                        });
                    }
                    block = new_block(count);
                    part = Part::Ours;
                } else {
                    common.push_str(line);
                }
            }
            Part::Ours => {
                if is_marker(line, '|') {
                    block.base = Some(String::new());
                    part = Part::Base;
                } else if is_marker(line, '=') {
                    part = Part::Theirs;
                } else if is_marker(line, '<') || is_marker(line, '>') {
                    return malformed;
                } else {
                    block.ours.push_str(line);
                }
            }
            Part::Base => {
                if is_marker(line, '=') {
                    part = Part::Theirs;
                } else if is_marker(line, '<') || is_marker(line, '>') {
                    return malformed;
                } else if let Some(base) = &mut block.base {
                    base.push_str(line);
                }
            }
            Part::Theirs => {
                if is_marker(line, '>') {
                    segments.push(Segment::Conflict(std::mem::replace(
                        &mut block,
                        new_block(0),
                    )));
                    count += 1;
                    part = Part::Common;
                } else if is_marker(line, '<') {
                    return malformed;
                } else {
                    block.theirs.push_str(line);
                }
            }
        }
    }
    if !matches!(part, Part::Common) {
        return Err(ConflictError::Malformed {
            line: text.lines().count(),
        });
    }
    if !common.is_empty() {
        segments.push(Segment::Common { text: common });
    }
    Ok(segments)
}

/// Fills in the common ancestor from a second rendering of the same conflict.
/// A block whose sides differ between the two renderings keeps `None`.
pub fn attach_bases(segments: &mut [Segment], with_bases: &[Segment]) {
    let mut candidates = blocks(with_bases);
    for segment in segments {
        let Segment::Conflict(block) = segment else {
            continue;
        };
        let mut rest = candidates.clone();
        if let Some(found) =
            rest.find(|other| other.ours == block.ours && other.theirs == block.theirs)
        {
            block.base = found.base.clone();
            candidates = rest;
        }
    }
}

pub fn blocks(segments: &[Segment]) -> impl Iterator<Item = &ConflictBlock> + Clone {
    segments.iter().filter_map(|segment| match segment {
        Segment::Conflict(block) => Some(block),
        Segment::Common { .. } => None,
    })
}

/// Joins the file again, with the given text in place of each block.
pub fn assemble(
    segments: &[Segment],
    resolutions: &BTreeMap<usize, String>,
) -> Result<String, ConflictError> {
    let mut text = String::new();
    for segment in segments {
        match segment {
            Segment::Common { text: common } => text.push_str(common),
            Segment::Conflict(block) => match resolutions.get(&block.index) {
                Some(resolution) => text.push_str(resolution),
                None => return Err(ConflictError::Unresolved { index: block.index }),
            },
        }
    }
    Ok(text)
}

/// True when a conflict marker is left. `=======` alone does not count: it is
/// also an underlined heading in some text formats.
pub fn has_markers(text: &str) -> bool {
    text.split_inclusive('\n')
        .any(|line| is_marker(line, '<') || is_marker(line, '>') || is_marker(line, '|'))
}

/// Gives a suggested text the line endings of the block it replaces.
pub fn match_line_endings(suggestion: &str, block: &ConflictBlock) -> String {
    let sample = if block.ours.is_empty() {
        &block.theirs
    } else {
        &block.ours
    };
    let mut text = suggestion.replace("\r\n", "\n");
    if sample.ends_with('\n') && !text.is_empty() && !text.ends_with('\n') {
        text.push('\n');
    }
    if sample.contains("\r\n") {
        text = text.replace('\n', "\r\n");
    }
    text
}

fn new_block(index: usize) -> ConflictBlock {
    ConflictBlock {
        index,
        ours: String::new(),
        base: None,
        theirs: String::new(),
    }
}

/// Seven marker characters, then a space or the end of the line.
fn is_marker(line: &str, character: char) -> bool {
    let line = line.trim_end_matches(['\n', '\r']);
    let rest = line.trim_start_matches(character);
    line.len() - rest.len() == 7 && (rest.is_empty() || rest.starts_with(' '))
}

#[cfg(test)]
mod tests {
    use super::*;

    const FILE: &str = "a\n<<<<<<< HEAD\nours\n=======\ntheirs\n>>>>>>> topic\nb\n\
                        <<<<<<< HEAD\n||||||| base\nold\n=======\nnew\n>>>>>>> topic\n";

    fn parsed(text: &str) -> Vec<Segment> {
        parse_conflicts(text).unwrap_or_default()
    }

    #[test]
    fn finds_blocks_with_and_without_a_base() {
        let segments = parsed(FILE);
        let found: Vec<_> = blocks(&segments).collect();
        assert_eq!(found.len(), 2);
        assert_eq!(
            (found[0].ours.as_str(), found[0].theirs.as_str()),
            ("ours\n", "theirs\n")
        );
        assert_eq!(found[0].base, None);
        assert_eq!(found[1].base.as_deref(), Some("old\n"));
        assert_eq!((found[1].index, found[1].ours.as_str()), (1, ""));
    }

    #[test]
    fn assembles_only_when_every_block_has_a_text() {
        let segments = parsed(FILE);
        let mut texts = BTreeMap::from([(0, "one\n".to_owned())]);
        assert_eq!(
            assemble(&segments, &texts),
            Err(ConflictError::Unresolved { index: 1 })
        );
        texts.insert(1, String::new());
        assert_eq!(assemble(&segments, &texts), Ok("a\none\nb\n".to_owned()));
    }

    #[test]
    fn refuses_broken_markers() {
        for text in [
            "<<<<<<< a\nx\n",
            "<<<<<<< a\n>>>>>>> b\n",
            "<<<<<<< a\n=======\n<<<<<<< b\n",
        ] {
            assert!(matches!(
                parse_conflicts(text),
                Err(ConflictError::Malformed { .. })
            ));
        }
    }

    #[test]
    fn a_heading_underline_is_not_a_conflict() {
        let text = "Title\n=======\ntext\n";
        assert!(!has_markers(text));
        assert_eq!(
            parsed(text),
            [Segment::Common {
                text: text.to_owned()
            }]
        );
        assert!(has_markers("x\n<<<<<<< HEAD\n"));
        assert!(!has_markers("<<<<<<<<<< ten characters\n"));
    }

    #[test]
    fn takes_the_base_from_a_second_rendering() {
        let mut segments = parsed("<<<<<<< a\nx\n=======\ny\n>>>>>>> b\n");
        let with_base = parsed("<<<<<<< a\nx\n||||||| c\nz\n=======\ny\n>>>>>>> b\n");
        attach_bases(&mut segments, &with_base);
        assert_eq!(
            blocks(&segments)
                .next()
                .and_then(|b| b.base.clone())
                .as_deref(),
            Some("z\n")
        );
    }

    #[test]
    fn suggestions_take_over_line_endings() {
        let segments = parsed("<<<<<<< a\r\nx\r\n=======\r\ny\r\n>>>>>>> b\r\n");
        let block = blocks(&segments)
            .next()
            .cloned()
            .unwrap_or_else(|| new_block(0));
        assert_eq!(match_line_endings("x\ny", &block), "x\r\ny\r\n");
        assert_eq!(match_line_endings("", &block), "");
    }
}
