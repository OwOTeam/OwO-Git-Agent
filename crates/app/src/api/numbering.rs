//! Which board somebody has seen who names a card. After a reading, the id can
//! belong to another one. Rules: `docs/DESIGN.md`, section 5.107.

use std::convert::Infallible;

use axum::extract::rejection::PathRejection;
use axum::extract::{FromRequestParts, Path};
use axum::http::request::Parts;
use owo_git_domain::board::numbering::CardRef;

const HEADER: &str = "x-board-numbering";

/// The number of the board from the header `X-Board-Numbering`, for ids in the
/// body. `None` if somebody does not know it: then nothing is written into a
/// file of the project.
pub struct SeenBoard(pub Option<u64>);

/// The project and the card in the address, with that number.
pub struct OneCard(pub String, pub CardRef);

fn seen(parts: &Parts) -> Option<u64> {
    let value = parts.headers.get(HEADER)?;
    let number = value.to_str().ok().and_then(|text| text.parse().ok());
    // Something that cannot be read is no board that was shown.
    Some(number.unwrap_or(u64::MAX))
}

impl<S: Sync> FromRequestParts<S> for SeenBoard {
    type Rejection = Infallible;

    async fn from_request_parts(parts: &mut Parts, _: &S) -> Result<Self, Infallible> {
        Ok(SeenBoard(seen(parts)))
    }
}

impl<S: Send + Sync> FromRequestParts<S> for OneCard {
    type Rejection = PathRejection;

    async fn from_request_parts(parts: &mut Parts, state: &S) -> Result<Self, PathRejection> {
        let Path((id, card)): Path<(String, String)> =
            Path::from_request_parts(parts, state).await?;
        Ok(OneCard(id, CardRef::new(&card, seen(parts))))
    }
}
