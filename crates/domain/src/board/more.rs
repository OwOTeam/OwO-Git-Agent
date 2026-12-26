//! What the board knows beyond version 0.1.0. It is saved in the second file,
//! see ADR-0033.

use std::collections::BTreeSet;

use serde::{Deserialize, Serialize};

use super::Entry;
use super::away::Away;
use super::claim::{Claim, Known};
use super::labels::LabelEdit;
use super::lines::SeenLine;
use super::numbering::Numbering;
use super::order::{Rule, Suggestion};
use super::trash::Trashed;

/// About one card.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct CardMore {
    /// When it was put into the archive. Later news is worth a hint.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub archived_at: Option<String>,
    /// Something happened since then.
    #[serde(skip_serializing_if = "is_default")]
    pub news: bool,
    /// The board saw it open before it was ticked, so it keeps its own card.
    #[serde(skip_serializing_if = "is_default")]
    pub watched: bool,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub finished: Vec<Entry>,
    /// How important the marks say it is, apart from the labels.
    #[serde(skip_serializing_if = "is_default")]
    pub marked: u8,
    /// Its line at the last scan.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub seen: Option<SeenLine>,
    /// How important the user says it is.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub weight: Option<u8>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub labels: Option<LabelEdit>,
    /// Its words by the rules, once the user or a model changed something.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub given: Option<Entry>,
    /// The branch on which this program wrote it into its file.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub branch: Option<String>,
    /// Conversations it was given to.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub claims: Vec<Claim>,
}

/// About the board as a whole.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct BoardMore {
    /// The rules the last scan went by, see [`super::merge::RULES`].
    pub rules: u32,
    /// How the cards are sorted.
    #[serde(skip_serializing_if = "is_default")]
    pub order: Rule,
    /// Ids in the order of the user. New cards are missing until they are moved.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub mine: Vec<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub suggested: Option<Suggestion>,
    /// Conversations that came to nothing, as the last scan saw them.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub trash: Vec<Trashed>,
    /// Conversations the user took out of the trash. They stay out.
    #[serde(skip_serializing_if = "BTreeSet::is_empty")]
    pub put_back: BTreeSet<String>,
    /// Tasks that this program wrote into files of other branches.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub away: Vec<Away>,
    /// The branch of the last scan. `None` if no branch was checked out.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub branch: Option<String>,
    /// The conversations of the last scan, the latest first.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub talks: Vec<Known>,
    /// How often cards got other ids, and which ones the last time.
    #[serde(skip_serializing_if = "is_default")]
    pub numbering: Numbering,
}

/// Keeps empty things out of the file.
pub(super) fn is_default<T: Default + PartialEq>(value: &T) -> bool {
    *value == T::default()
}
