//! RPC replies and notifications share stdout. Do not lose usage or a
//! cancellation signal while waiting for the reply to a setup request.
use owo_git_domain::usage::{Paid, Tokens};
use serde_json::{Value, json};

use super::{Talking, failed, tool, tried_tool};
use crate::agents::Account;
use crate::agents::codex::limits::{all_windows, credits, tokens, windows};
use crate::agents::copy::Limits;
use crate::agents::process::unsupported;
use crate::error::{EngineError, Result};

pub(super) struct Protocol<'a> {
    process: &'a mut Talking,
    update: &'a Limits<'a>,
    latest: Option<(String, Tokens)>,
}

impl<'a> Protocol<'a> {
    pub fn new(process: &'a mut Talking, update: &'a Limits<'a>) -> Self {
        Self {
            process,
            update,
            latest: None,
        }
    }

    pub fn baseline(&self, id: &str) -> Option<Tokens> {
        self.latest
            .as_ref()
            .filter(|(thread, _)| thread == id)
            .map(|(_, total)| *total)
    }

    pub async fn send(&mut self, message: &Value) -> Result<()> {
        self.process.send(message).await.map_err(|_| failed())
    }

    pub async fn next(&mut self) -> Result<Value> {
        let message = self.process.checked().await.ok_or_else(failed)?;
        if tried_tool(&message) {
            return Err(tool());
        }
        if message["method"] == "account/rateLimits/updated" {
            let limits = &message["params"]["rateLimits"];
            let extra = limits["credits"].is_object().then(|| credits(limits));
            (self.update)(&windows(limits), extra.as_ref());
        }
        Ok(message)
    }

    pub async fn call(&mut self, id: u64, method: &str, params: Value) -> Result<Value> {
        self.send(&json!({"id":id, "method":method, "params":params}))
            .await?;
        loop {
            let mut message = self.next().await?;
            if !message["error"].is_null() {
                return Err(error(&message));
            }
            if message["id"] == id {
                if !message["result"].is_object() {
                    return Err(failed());
                }
                return Ok(message["result"].take());
            }
            if message["method"] == "thread/tokenUsage/updated" {
                let params = &message["params"];
                let total = &params["tokenUsage"]["total"];
                if let Some(thread) = params["threadId"].as_str()
                    && total.is_object()
                {
                    self.latest = Some((thread.to_owned(), tokens(total)));
                }
            }
        }
    }

    pub async fn account(&mut self, config: &Value, fork: &Value) -> Result<Account> {
        let reply = self.call(2, "account/read", json!({})).await?;
        let account = &reply["account"];
        let way = account["type"].as_str();
        let subscription = way == Some("chatgpt");
        let gateway = config["openai_base_url"].is_string()
            || config["chatgpt_base_url"]
                .as_str()
                .is_some_and(|address| !is_own(address))
            || config["model_provider"]
                .as_str()
                .is_some_and(|name| name != "openai")
            || fork["modelProvider"] != "openai";
        let rates = if subscription && !gateway {
            self.call(1001, "account/rateLimits/read", json!({}))
                .await?
        } else {
            Value::Null
        };
        Ok(Account {
            signed_in: way.is_some(),
            login: match way {
                Some("apiKey") => Some(Paid::Key),
                Some("chatgpt") => Some(Paid::Plan),
                _ => None,
            },
            subscription,
            gateway,
            kind: account["planType"].as_str().map(str::to_owned),
            email: account["email"].as_str().map(str::to_owned),
            windows: all_windows(&rates),
            credits: credits(&rates["rateLimits"]),
        })
    }
}

/// Codex always names the address of ChatGPT, also when nobody has changed it.
fn is_own(address: &str) -> bool {
    address.trim_end_matches('/') == "https://chatgpt.com/backend-api"
}

pub(super) fn error(message: &Value) -> EngineError {
    if message["error"]["message"]
        .as_str()
        .is_some_and(unsupported)
    {
        EngineError::code("ask_version")
    } else {
        failed()
    }
}

#[test]
fn only_the_address_of_chatgpt_is_no_gateway() {
    assert!(is_own("https://chatgpt.com/backend-api/"));
    assert!(is_own("https://chatgpt.com/backend-api"));
    for other in [
        "",
        "http://chatgpt.com/backend-api/",
        "https://chatgpt.com.example.com/backend-api/",
        "https://chatgpt.com/backend-api/other",
    ] {
        assert!(!is_own(other), "{other}");
    }
}
