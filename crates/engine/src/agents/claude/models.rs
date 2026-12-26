//! Which models Claude Code offers. It tells programs that start it, before
//! anybody has said something to a model.

use std::path::Path;
use std::time::Duration;

use owo_git_domain::agent_model::AgentModel;
use serde_json::{Value, json};

use super::super::process::{Pushing, Talking, command};
use super::super::{Offer, Offers};
use super::{EFFORT, settings};
use crate::error::{EngineError, Result};

const TIMEOUT: Duration = Duration::from_secs(30);
/// Stands in the list for what it takes by itself.
const OWN: &str = "default";

/// `calm` is a folder without settings of a project, which could start programs
/// of its own. The settings of `project` are only read.
pub async fn offers(program: &Path, calm: &Path, project: &Path) -> Result<Offers> {
    let mut command = command(program, calm, &Pushing::Allowed);
    command.args(["-p", "--input-format", "stream-json"]);
    command.args(["--output-format", "stream-json", "--verbose"]);
    command.args(["--no-session-persistence", "--strict-mcp-config"]);
    command.args(["--permission-mode", "plan"]);
    let mut talking = Talking::start(command)?;
    let request = json!({ "subtype": "initialize" });
    let message = json!({ "type": "control_request", "request_id": "models", "request": request });
    talking.send(&message).await?;
    let answer = async {
        while let Some(mut message) = talking.next().await {
            if message["type"] == "control_response" {
                return Ok(message["response"]["response"]["models"].take());
            }
        }
        Err(EngineError::new("agent_failed", talking.last_words().await))
    };
    let answer = tokio::time::timeout(TIMEOUT, answer).await;
    let models =
        answer.map_err(|_| EngineError::new("agent_failed", "initialize: no answer"))??;
    let mut offers = read(&models);
    let named = |name: &str, settings: &Value| settings[name].as_str().map(str::to_owned);
    let files = settings(project);
    let chosen = std::env::var("ANTHROPIC_MODEL").ok().or_else(|| {
        let mut all = files.iter();
        all.find_map(|file| named("ANTHROPIC_MODEL", &file["env"]).or_else(|| named("model", file)))
    });
    let chosen = chosen.filter(|model| !model.is_empty() && model != OWN);
    offers.own.model = chosen.or(offers.own.model);
    // Where else its settings name a level, it does not count for every model.
    let level = std::env::var(EFFORT).ok();
    let level = level.or_else(|| files.iter().find_map(|file| named(EFFORT, &file["env"])));
    offers.effort = level.filter(|level| is_level(level));
    offers.own.effort.clone_from(&offers.effort);
    Ok(offers)
}

/// Two words in the variable mean that no level is sent.
fn is_level(text: &str) -> bool {
    !matches!(text, "" | "auto" | "unset")
}

fn read(models: &Value) -> Offers {
    let text = |value: &Value| value.as_str().map(str::to_owned);
    let all = models.as_array().into_iter().flatten();
    let mut offers = Offers::default();
    for model in all {
        let Some(id) = text(&model["value"]) else {
            continue;
        };
        let means = text(&model["resolvedModel"]);
        if id == OWN {
            offers.own = AgentModel {
                model: means,
                effort: None,
            };
            continue;
        }
        let efforts = model["supportedEffortLevels"].as_array();
        offers.models.push(Offer {
            name: text(&model["displayName"]).unwrap_or_else(|| id.clone()),
            means: means.filter(|means| *means != id),
            efforts: efforts.into_iter().flatten().filter_map(text).collect(),
            // It does not say which one it takes.
            effort: None,
            model: id,
        });
    }
    offers
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_the_list() {
        let list = json!([
            { "value": "default", "resolvedModel": "claude-opus-5-6", "displayName": "Default", "description": "" },
            { "value": "haiku", "resolvedModel": "claude-haiku-5-5", "displayName": "Haiku", "description": "",
              "supportedEffortLevels": ["low", "high"] },
            { "value": "claude-old", "displayName": "Old", "description": "" },
        ]);
        let offers = read(&list);
        assert_eq!(offers.own.model.as_deref(), Some("claude-opus-5-6"));
        assert_eq!(offers.models.len(), 2);
        assert_eq!(offers.models[0].means.as_deref(), Some("claude-haiku-5-5"));
        assert_eq!(offers.models[0].efforts, ["low", "high"]);
        assert!(offers.models[1].efforts.is_empty());
        assert_eq!(read(&Value::Null), Offers::default());
        assert!(is_level("max") && !is_level("auto") && !is_level("unset"));
    }
}
