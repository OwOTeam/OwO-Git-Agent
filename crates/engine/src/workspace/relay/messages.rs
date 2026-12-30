//! Relay Claude Code directly to the Messages API. Counting input alone
//! does not run the model and must not add another bill for the same text.

use super::{Connection, Destination, EngineError, Protocol, Result, Workspace, ai, denied, keyed};
use crate::ai::relay::messages::{Output, Request};
use owo_git_domain::usage::Feature;
use reqwest::header::HeaderMap;
use serde_json::{Value, json};

impl Workspace {
    /// Each output chunk says whether it belongs to an SSE stream.
    pub async fn relay_messages(
        &self,
        id: &str,
        word: &str,
        count: bool,
        headers: HeaderMap,
        body: Vec<u8>,
        output: &Output,
    ) -> Result<()> {
        let turn = self.admitted(id, word)?;
        if turn.destination.protocol != Protocol::Anthropic {
            return Err(EngineError::code("relay_protocol"));
        }
        // Keep only an opaque identifier, never the prompt.
        let key = keyed::digest(turn.word.as_bytes(), &[&[count as u8][..], body.as_slice()]);
        let retry = turn.attempt(key);
        let mut reached = false;
        let work = async {
            let (target, local) = self
                .checked(&turn)
                .await
                .inspect_err(|error| turn.refused(error))?;
            let request = Request::new(&target, count, headers, body)?;
            if count {
                let mut bill = ai::Bill::default();
                let counted = request.run(&mut bill, Some(output)).await;
                reached = bill.reached;
                counted?;
            } else {
                let mut model = ai::connect(target)?;
                model.local = local;
                let mut entry = self.ledger.begin(&model, &turn.project, Feature::Task);
                entry.task = self.live_task(&turn.project, &turn.task).ok();
                let sent = request
                    .run(&mut entry.bill, Some(output))
                    .await
                    .inspect_err(|error| entry.fail(error.code));
                reached = entry.bill.reached;
                sent?;
            }
            Ok(())
        };
        let result = tokio::select! {
            biased;
            () = turn.stopped.cancelled() => Err(denied()),
            () = output.closed() => Err(EngineError::code("cancelled")),
            result = work => result,
        };
        turn.finished(&result, reached, retry);
        result
    }

    async fn trial_message(
        &self,
        target: Connection,
        body: &Value,
        expected: Option<&super::Turn>,
    ) -> Result<Value> {
        let request = Request::new(
            &target,
            false,
            HeaderMap::new(),
            body.to_string().into_bytes(),
        )?;
        let local = self.trial_local(&target, expected).await?;
        let mut model = ai::connect(target)?;
        model.local = local;
        let mut entry = self.ledger.begin(&model, "", Feature::Test);
        request
            .run(&mut entry.bill, None)
            .await
            .inspect_err(|error| entry.fail(error.code))
    }

    pub(super) async fn probe_messages(
        &self,
        first: Connection,
        bound: &Destination,
        expected: Option<&super::Turn>,
    ) -> Result<bool> {
        let word = &keyed::new_key()?[..10];
        let prompt = format!("Call echo once with word {word}. Then reply with the tool's result.");
        let user = json!({"role":"user","content":prompt});
        let mut request = json!({
            "model":bound.model,"stream":true,"max_tokens":128,"messages":[user],
            "tools":[{"name":"echo","description":"Returns word unchanged.",
                "input_schema":{"type":"object","properties":{"word":{"type":"string"}},
                "required":["word"],"additionalProperties":false}}]
        });
        let answer = self.trial_message(first, &request, expected).await?;
        let mut calls = answer["content"]
            .as_array()
            .into_iter()
            .flatten()
            .filter(|v| v["type"] == "tool_use");
        let Some(call) = calls.next() else {
            return Ok(false);
        };
        if answer["stop_reason"] != "tool_use"
            || calls.next().is_some()
            || call["name"] != "echo"
            || call["input"] != json!({"word":word})
            || call["id"].as_str().is_none_or(str::is_empty)
        {
            return Ok(false);
        }
        request["messages"] = json!([user,{"role":"assistant","content":answer["content"]},
            {"role":"user","content":[{"type":"tool_result","tool_use_id":call["id"],"content":word}]}]);
        let second = self.relay_connection(bound.provider, &bound.model).await?;
        if Destination::from(&second) != *bound {
            return Err(EngineError::code("cancelled"));
        }
        let reply = self.trial_message(second, &request, expected).await?;
        Ok(reply["stop_reason"] == "end_turn"
            && reply["content"].as_array().is_some_and(|blocks| {
                !blocks.iter().any(|b| b["type"] == "tool_use")
                    && blocks.iter().any(|b| {
                        b["type"] == "text" && b["text"].as_str().is_some_and(|s| s.contains(word))
                    })
            }))
    }
}
