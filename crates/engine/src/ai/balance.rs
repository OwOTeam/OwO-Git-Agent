//! Asks a provider how much credit is left, where an ordinary key may do that.

use std::time::Duration;

use owo_git_domain::quota::{Balance, read_amount};
use reqwest::Url;
use serde_json::Value;

use super::Connection;
use super::http::Http;
use crate::error::{EngineError, Result};

const TIMEOUT: Duration = Duration::from_secs(15);

/// `None` if the answer has no amount in it. See
/// <https://api-docs.deepseek.com/api/get-user-balance>.
pub async fn balance(connection: &Connection, path: &str) -> Result<Option<Balance>> {
    // The models can be below `/v1` or `/beta`, this is not.
    let mut url = Url::parse(&connection.base_url)
        .map_err(|_| EngineError::new("ai_bad_url", &connection.base_url))?;
    url.set_path("");
    let http = Http::new(url.as_str(), connection.key.clone())?;
    let answer = tokio::time::timeout(TIMEOUT, http.read(path)).await;
    let answer = answer.map_err(|_| EngineError::code("ai_timeout"))??;
    Ok(largest(&answer))
}

/// An account can hold two currencies. The larger one is the one in use.
fn largest(answer: &Value) -> Option<Balance> {
    let all = answer["balance_infos"].as_array()?;
    let read = all.iter().filter_map(|item| {
        Some(Balance {
            amount: read_amount(item["total_balance"].as_str()?)?,
            currency: item["currency"].as_str()?.to_owned(),
        })
    });
    read.max_by_key(|balance| balance.amount)
}
