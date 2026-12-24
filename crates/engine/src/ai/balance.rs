//! Asks a provider how much credit is left, where an ordinary key may do that.

use std::time::Duration;

use owo_git_domain::quota::{Balance, read_amount};
use reqwest::Url;
use serde_json::Value;

use super::Connection;
use super::http::Http;
use crate::error::{EngineError, Result};

const TIMEOUT: Duration = Duration::from_secs(15);

/// One amount for each currency of the account, none if the answer has no
/// amount in it. See <https://api-docs.deepseek.com/api/get-user-balance>.
pub async fn balances(connection: &Connection, path: &str) -> Result<Vec<Balance>> {
    // The models can be below `/v1` or `/beta`, this is not.
    let mut url = Url::parse(&connection.base_url)
        .map_err(|_| EngineError::new("ai_bad_url", &connection.base_url))?;
    url.set_path("");
    let http = Http::new(url.as_str(), connection.key.clone())?;
    let answer = tokio::time::timeout(TIMEOUT, http.read(path)).await;
    let answer = answer.map_err(|_| EngineError::code("ai_timeout"))??;
    Ok(read(&answer))
}

fn read(answer: &Value) -> Vec<Balance> {
    let all = answer["balance_infos"].as_array();
    let read = all.into_iter().flatten().filter_map(|item| {
        let currency = item["currency"].as_str()?;
        let is_code = currency.len() == 3 && currency.bytes().all(|b| b.is_ascii_uppercase());
        is_code.then_some(Balance {
            amount: read_amount(item["total_balance"].as_str()?)?,
            currency: currency.to_owned(),
        })
    });
    read.collect()
}
