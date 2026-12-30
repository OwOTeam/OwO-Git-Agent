//! Compact, paginated access to the project board for agents and "Ask AI".

use owo_git_domain::board::Stage;
use owo_git_domain::board::numbering::CardRef;
use owo_git_domain::redact::Masked;
use serde_json::Value;

use super::super::Workspace;
use super::super::board::BoardView;
use super::board_format::{format_card, format_list};
use super::{Input, Tool, number, text};
use crate::error::{EngineError, Result};

const VALID_STAGES: &str = "doing, review, planned, idea, done, archived, dropped, or open";

pub(super) const BOARD: Tool = Tool {
    name: "board",
    about: "Project board, one line per card (max 6000 chars). Defaults to open work (doing, review, planned, idea) in user order. Use stage, offset, numbering, or card for full note and steps.",
    arguments: &[
        text(
            "stage",
            "Column: doing, review, planned, idea, done, archived, dropped, or open",
            false,
        ),
        number("offset", "Cards to skip for the next page (default 0)"),
        text("card", "Card id for full note and all open steps", false),
        number(
            "numbering",
            "Board numbering from previous response, to catch changed ids",
        ),
    ],
};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Filter {
    Open,
    Only(Stage),
}

struct Query<'a> {
    filter: Filter,
    offset: usize,
    card: Option<&'a str>,
    numbering: Option<u64>,
}

impl Workspace {
    pub(super) fn read_board_tool(&self, project_id: &str, input: Input<'_>) -> Result<String> {
        let query = parse_query(input.0)?;
        let view = self.board(project_id)?;
        if let Some(card_id) = query.card {
            return self.one_card(project_id, &view, card_id, query.numbering);
        }
        if let Some(seen) = query.numbering
            && seen != view.numbering
            && query.offset > 0
        {
            return Err(EngineError::new(
                "bad_request",
                format!(
                    "board numbering changed from {seen} to {}. Card ids and order may have changed; call `board` again from offset=0 to re-read.",
                    view.numbering
                ),
            ));
        }
        Ok(format_list(&view, query.filter, query.offset))
    }

    fn one_card(
        &self,
        project_id: &str,
        view: &BoardView,
        card_id: &str,
        numbering: Option<u64>,
    ) -> Result<String> {
        let mut masked = Masked::default();
        if let Some(seen) = numbering
            && seen != view.numbering
        {
            let moved = self
                .load_board(project_id)
                .ok()
                .and_then(|board| board.id_now(&CardRef::new(card_id, Some(seen))))
                .filter(|new_id| {
                    new_id != card_id && view.cards.iter().any(|s| s.card.id == *new_id)
                });
            let safe_id = masked.mask(card_id);
            let hint = moved
                .map(|id| format!(" Card \"{safe_id}\" is now \"{}\".", masked.mask(&id)))
                .unwrap_or_default();
            return Err(bad(format!(
                "board numbering changed from {seen} to {}.{hint} Card ids can change when marks are edited; call `board` again without `card` or `numbering` to re-read.",
                view.numbering
            )));
        }
        let Some(shown) = view.cards.iter().find(|s| s.card.id == card_id) else {
            let safe_id = masked.mask(card_id);
            return Err(bad(format!(
                "card \"{safe_id}\" was not found on the current board (numbering {}). Card ids change when marks in a file are edited, or the card may be hidden or removed; call `board` without `card` to re-read.",
                view.numbering
            )));
        };
        Ok(format_card(shown, view.numbering, &mut masked))
    }
}

fn bad(message: impl Into<String>) -> EngineError {
    EngineError::new("bad_request", message.into())
}

fn is_given(raw: Option<&Value>) -> bool {
    raw.is_some_and(|v| !v.is_null())
}

fn parse_query(raw: &Value) -> Result<Query<'_>> {
    if !raw.is_null() && !raw.is_object() {
        return Err(bad("arguments must be an object"));
    }
    if let Some(map) = raw.as_object() {
        for key in map.keys() {
            if !matches!(
                key.as_str(),
                "folder" | "stage" | "offset" | "card" | "numbering"
            ) {
                return Err(bad(format!(
                    "unknown argument \"{key}\", only stage, offset, card, numbering"
                )));
            }
        }
    }
    let stage_raw = raw.get("stage");
    let offset_raw = raw.get("offset");
    let filter = parse_stage(stage_raw)?;
    let offset = match parse_u64(offset_raw, "offset")? {
        Some(n) => usize::try_from(n).map_err(|_| bad("\"offset\" is too large"))?,
        None => 0,
    };
    let card = match raw.get("card").filter(|v| !v.is_null()) {
        None => None,
        Some(v) => Some(
            v.as_str()
                .filter(|s| !s.trim().is_empty())
                .ok_or_else(|| bad("\"card\" must be a non-empty card id"))?,
        ),
    };
    let numbering = parse_u64(raw.get("numbering"), "numbering")?;
    if card.is_some() && (is_given(stage_raw) || is_given(offset_raw)) {
        return Err(bad(
            "\"card\" cannot be combined with \"stage\" or \"offset\"",
        ));
    }
    Ok(Query {
        filter,
        offset,
        card,
        numbering,
    })
}

fn parse_stage(raw: Option<&Value>) -> Result<Filter> {
    let Some(value) = raw.filter(|v| !v.is_null()) else {
        return Ok(Filter::Open);
    };
    let text = value
        .as_str()
        .ok_or_else(|| bad(format!("\"stage\" must be one of {VALID_STAGES}")))?;
    match text.to_ascii_lowercase().as_str() {
        "open" => Ok(Filter::Open),
        "doing" => Ok(Filter::Only(Stage::Doing)),
        "review" => Ok(Filter::Only(Stage::Review)),
        "planned" => Ok(Filter::Only(Stage::Planned)),
        "idea" => Ok(Filter::Only(Stage::Idea)),
        "done" => Ok(Filter::Only(Stage::Done)),
        "archived" => Ok(Filter::Only(Stage::Archived)),
        "dropped" => Ok(Filter::Only(Stage::Dropped)),
        _ => Err(bad(format!(
            "invalid \"stage\" \"{text}\"; use {VALID_STAGES}"
        ))),
    }
}

fn parse_u64(raw: Option<&Value>, name: &str) -> Result<Option<u64>> {
    let Some(value) = raw.filter(|v| !v.is_null()) else {
        return Ok(None);
    };
    if let Some(number) = value.as_u64() {
        return Ok(Some(number));
    }
    if let Some(text) = value.as_str()
        && !text.is_empty()
        && text.bytes().all(|b| b.is_ascii_digit())
    {
        return text
            .parse::<u64>()
            .map(Some)
            .map_err(|_| bad(format!("\"{name}\" is too large")));
    }
    Err(bad(format!("\"{name}\" must be a non-negative integer")))
}
