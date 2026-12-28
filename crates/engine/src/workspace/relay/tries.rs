//! An explicit, project-free round trip. A text-only answer to the first
//! question says nothing about a tool result, so never count it as success.

use super::{Connection, Context, Destination, Workspace, known, lock};
use crate::{
    EngineError, Result,
    ai::{Protocol, relay::Thoughts},
    keyed,
};
use serde::Serialize;
use serde_json::{Value, json};
use std::sync::Mutex;
use std::time::{Duration, Instant};

const DAY: Duration = Duration::from_secs(86400);

#[derive(Clone, Copy, Debug, Serialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum ToolAbility {
    Yes,
    No,
    Unavailable,
    Unsupported,
}

#[derive(Clone, Debug, Serialize, PartialEq, Eq)]
pub struct ToolTrial {
    pub result: ToolAbility,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub reason: Option<&'static str>,
    pub context: Context,
    pub warnings: Vec<&'static str>,
}

impl ToolTrial {
    fn new(result: ToolAbility, context: Context) -> Self {
        let mut warnings = Vec::new();
        if context.tokens < 16_384 {
            warnings.push("small_context");
        }
        Self {
            result,
            reason: None,
            context,
            warnings,
        }
    }
}

pub(super) fn will_try(trial: Option<&ToolTrial>) -> bool {
    trial.is_none_or(|t| t.result == ToolAbility::No)
}

#[derive(Default)]
pub(in crate::workspace) struct Cache(Mutex<Trials>);

#[derive(Default)]
struct Trials {
    results: Vec<(Destination, Instant, ToolTrial)>,
    lists: std::collections::HashMap<String, Vec<String>>,
    changed: std::collections::HashMap<String, u64>,
    revision: u64,
}

impl Trials {
    fn remove(&mut self, provider: &str) {
        self.results.retain(|(d, _, _)| d.provider != provider);
        self.revision += 1;
        self.changed.insert(provider.to_owned(), self.revision);
    }
}

impl Cache {
    pub(in crate::workspace) fn expire(&self) {
        self.expire_at(Instant::now());
    }

    fn expire_at(&self, now: Instant) {
        lock(&self.0)
            .results
            .retain(|(_, at, _)| now.duration_since(*at) < DAY);
    }

    pub(in crate::workspace) fn revision(&self) -> u64 {
        lock(&self.0).revision
    }

    // Refresh the list without invalidating trials for explicitly chosen models.
    pub(in crate::workspace) fn default_changed(&self) {
        lock(&self.0).revision += 1;
    }

    pub(in crate::workspace) fn models(&self, provider: &str, names: &[String], started: u64) {
        let mut next = names.to_vec();
        next.sort();
        next.dedup();
        let mut cache = lock(&self.0);
        // A late reply from the old address cannot establish local discovery.
        if cache
            .changed
            .get(provider)
            .is_some_and(|rev| *rev > started)
        {
            return;
        }
        if cache.lists.get(provider).is_some_and(|old| old != &next) {
            cache.remove(provider);
        }
        cache.lists.insert(provider.to_owned(), next);
    }

    /// Both pickers reuse successful model lookups without probing local ports.
    pub(in crate::workspace) fn has_list(&self, provider: &str) -> bool {
        lock(&self.0).lists.contains_key(provider)
    }

    pub(in crate::workspace) fn remove(&self, provider: &str) {
        let mut cache = lock(&self.0);
        cache.lists.remove(provider);
        cache.remove(provider);
    }

    pub(super) fn retry_no(&self, at: &Destination) {
        lock(&self.0)
            .results
            .retain(|(d, _, trial)| d != at || trial.result != ToolAbility::No);
    }

    pub(super) fn get(&self, at: &Destination) -> Option<ToolTrial> {
        self.expire();
        lock(&self.0)
            .results
            .iter()
            .find(|(d, _, _)| d == at)
            .map(|(_, _, answer)| answer.clone())
    }

    fn save(&self, at: Destination, answer: ToolTrial, started: u64) -> Result<()> {
        // A slow probe must not repopulate the list we just invalidated.
        let mut cache = lock(&self.0);
        if cache
            .changed
            .get(at.provider)
            .is_some_and(|revision| *revision > started)
        {
            return Err(EngineError::code("relay_choice_changed"));
        }
        if answer.result != ToolAbility::Unavailable {
            cache.results.retain(|(d, _, _)| d != &at);
            cache.results.push((at, Instant::now(), answer));
        }
        Ok(())
    }
}

impl Workspace {
    pub async fn tries_tools(&self, provider: &str, model: &str) -> Result<ToolTrial> {
        let spec = known(provider).map_err(|e| EngineError::code(e.code))?;
        if spec.plan || (spec.protocol == Protocol::Anthropic && !super::route::is_claude(model)) {
            return Ok(ToolTrial::new(ToolAbility::Unsupported, Context::default()));
        }
        let target = self.relay_connection(provider, model).await?;
        self.try_bound(target, None).await
    }

    pub(super) async fn try_bound(
        &self,
        target: Connection,
        expected: Option<&super::Turn>,
    ) -> Result<ToolTrial> {
        let started = self.tries.revision();
        let destination = Destination::from(&target);
        if let Some(result) = self.tries.get(&destination) {
            return Ok(result);
        }
        let context = target.context().await;
        let probe = if target.spec.protocol == Protocol::Anthropic {
            self.probe_messages(target, &destination, expected).await
        } else {
            self.probe(target, &destination, expected).await
        };
        let reason = probe.as_ref().err().map(|error| error.code);
        let result = match probe {
            Ok(true) => ToolAbility::Yes,
            Ok(false) => ToolAbility::No,
            Err(e) => match e.code {
                // A refused request is about this model, for example without
                // tools in Ollama, and can change. The user may try it again.
                "relay_arguments" | "relay_call" | "ai_empty_reply" | "ai_refused"
                | "ai_reply_cut" | "ai_bad_request" => ToolAbility::No,
                "relay_protocol" => ToolAbility::Unsupported,
                _ => ToolAbility::Unavailable,
            },
        };
        let mut result = ToolTrial::new(result, context);
        result.reason = reason;
        if expected.is_some_and(|turn| turn.stopped.is_cancelled()) {
            return Err(EngineError::code("relay_choice_changed"));
        }
        self.tries.save(destination, result.clone(), started)?;
        Ok(result)
    }

    async fn probe(
        &self,
        first: Connection,
        bound: &Destination,
        expected: Option<&super::Turn>,
    ) -> Result<bool> {
        let word = &keyed::new_key()?[..10];
        let mut history = vec![json!({"type":"message","role":"user","content":[
            {"type":"input_text","text":format!("Call echo once with word {word}. Then reply with the tool's result.")}]})];
        let mut request = json!({"input":history,"stream":true,"store":false,"max_output_tokens":128,
            "tool_choice":"auto","tools":[{"type":"function","name":"echo","description":"Returns word unchanged.",
            "parameters":{"type":"object","properties":{"word":{"type":"string"}},"required":["word"],"additionalProperties":false}}]});
        let mut thoughts = Thoughts::default();
        let local = self.trial_local(&first, expected).await?;
        let output = self
            .relay_request((first, local), None, &request, &mut thoughts, None)
            .await?;
        let mut calls = output.iter().filter(|item| item["type"] == "function_call");
        let Some(call) = calls.next() else {
            return Ok(false);
        };
        let args: Value = serde_json::from_str(call["arguments"].as_str().unwrap_or_default())
            .unwrap_or_default();
        if calls.next().is_some() || call["name"] != "echo" || args != json!({"word":word}) {
            return Ok(false);
        }
        let result = json!({"type":"function_call_output","call_id":call["call_id"],"output":word});
        history.extend(output);
        history.push(result);
        request["input"] = Value::Array(history);
        let second = self.relay_connection(bound.provider, &bound.model).await?;
        if Destination::from(&second) != *bound {
            return Err(EngineError::code("cancelled"));
        }
        let local = self.trial_local(&second, expected).await?;
        let output = self
            .relay_request((second, local), None, &request, &mut thoughts, None)
            .await?;
        Ok(!output.iter().any(|item| item["type"] == "function_call")
            && output.iter().any(|item| {
                item["content"].as_array().is_some_and(|a| {
                    a.iter()
                        .any(|p| p["text"].as_str().is_some_and(|s| s.contains(word)))
                })
            }))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn list_changes_invalidate_results_but_reordering_does_not() {
        let cache = Cache::default();
        let models = |names: &[&str]| {
            cache.models(
                "custom",
                &names.iter().map(|n| n.to_string()).collect::<Vec<_>>(),
                cache.revision(),
            )
        };
        models(&["a", "b"]);
        let version = cache.revision();
        models(&["b", "a"]);
        assert_eq!(version, cache.revision());
        models(&["a"]);
        assert_ne!(version, cache.revision());
    }
    #[test]
    fn only_a_matching_destination_can_use_a_recent_result() {
        let cache = Cache::default();
        let route = Destination {
            provider: "custom",
            protocol: Protocol::ChatCompletions,
            model: "one".into(),
            url: "http://127.0.0.1:1".into(),
            key: "main".into(),
            authenticated: true,
            stamp: String::new(),
        };
        let trial = ToolTrial::new(ToolAbility::Yes, Context::default());
        let started = cache.revision();
        assert!(cache.save(route.clone(), trial.clone(), started).is_ok());
        assert_eq!(cache.get(&route), Some(trial.clone()));
        for other in [
            Destination {
                model: "two".into(),
                ..route.clone()
            },
            Destination {
                key: "second".into(),
                ..route.clone()
            },
            Destination {
                stamp: "changed".into(),
                ..route.clone()
            },
            Destination {
                url: "http://127.0.0.1:2".into(),
                ..route.clone()
            },
            Destination {
                protocol: Protocol::OpenAiResponses,
                ..route.clone()
            },
        ] {
            assert_eq!(cache.get(&other), None);
        }
        cache.models("custom", &["one".into()], started);
        cache.models("custom", &["two".into()], started);
        assert_eq!(cache.get(&route), None);
        assert!(cache.save(route.clone(), trial.clone(), started).is_err());
        assert_eq!(cache.get(&route), None);
        assert!(cache.save(route.clone(), trial, cache.revision()).is_ok());
        cache.expire_at(Instant::now() + DAY);
        assert_eq!(cache.get(&route), None);
    }
}
