//! Which models Codex offers, and which one it takes by itself.

use std::path::Path;

use owo_git_domain::agent_model::AgentModel;
use serde_json::{Value, json};

use super::super::process::{Pushing, command};
use super::super::{Offer, Offers};
use super::Server;
use crate::error::Result;

/// More pages than this are a mistake.
const PAGES: usize = 10;

pub async fn offers(program: &Path, calm: &Path, project: &Path) -> Result<Offers> {
    let mut server = Server::open(command(program, calm, &Pushing::Allowed)).await?;
    let mut models = Vec::new();
    let mut cursor = Value::Null;
    for _ in 0..PAGES {
        let mut page = server
            .call("model/list", json!({ "cursor": cursor }))
            .await?;
        if let Value::Array(more) = page["data"].take() {
            models.extend(more);
        }
        cursor = page["nextCursor"].take();
        if cursor.is_null() {
            break;
        }
    }
    // The settings of the project count as well, if the user trusts it.
    let wanted = json!({ "includeLayers": false, "cwd": project });
    let settings = server.call("config/read", wanted).await;
    Ok(read(&models, &settings.unwrap_or_default()["config"]))
}

fn read(models: &[Value], settings: &Value) -> Offers {
    let text = |value: &Value| value.as_str().map(str::to_owned);
    let offer = |model: &Value| {
        let id = text(&model["model"]).or_else(|| text(&model["id"]))?;
        let efforts = model["supportedReasoningEfforts"].as_array();
        let efforts = efforts.into_iter().flatten();
        Some(Offer {
            name: text(&model["displayName"]).unwrap_or_else(|| id.clone()),
            means: None,
            efforts: efforts
                .filter_map(|effort| text(&effort["reasoningEffort"]))
                .collect(),
            effort: text(&model["defaultReasoningEffort"]),
            model: id,
        })
    };
    let shown = models.iter().filter(|model| model["hidden"] != true);
    let offers: Vec<Offer> = shown.filter_map(offer).collect();
    let first = models.iter().find(|model| model["isDefault"] == true);
    let own = text(&settings["model"]).or_else(|| Some(offer(first?)?.model));
    let known = offers
        .iter()
        .find(|offer| Some(&offer.model) == own.as_ref());
    let usual = known.and_then(|offer| offer.effort.clone());
    let effort = text(&settings["model_reasoning_effort"]);
    Offers {
        own: AgentModel {
            effort: effort.clone().or(usual),
            model: own,
        },
        effort,
        models: offers,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_settings_of_the_user_come_before_the_list() {
        let model = |name: &str, usual: bool, hidden: bool| {
            json!({ "id": name, "model": name, "displayName": name.to_uppercase(), "hidden": hidden,
                "isDefault": usual, "defaultReasoningEffort": "medium",
                "supportedReasoningEfforts": [{ "reasoningEffort": "low", "description": "" },
                    { "reasoningEffort": "medium", "description": "" }] })
        };
        let list = [
            model("a", true, false),
            model("b", false, false),
            model("c", false, true),
        ];
        let offers = read(&list, &Value::Null);
        let names: Vec<_> = offers.models.iter().map(|offer| &offer.name).collect();
        assert_eq!(names, ["A", "B"]);
        assert_eq!(offers.models[0].efforts, ["low", "medium"]);
        let own = |settings: Value| {
            let own = read(&list, &settings).own;
            (own.model.unwrap(), own.effort)
        };
        let some = |text: &str| Some(text.to_owned());
        assert_eq!(own(Value::Null), ("a".into(), some("medium")));
        let settings = json!({ "model": "b", "model_reasoning_effort": "low" });
        // The level is for every model, also for one that is chosen here.
        assert_eq!(read(&list, &settings).effort, some("low"));
        assert_eq!(read(&list, &Value::Null).effort, None);
        assert_eq!(own(settings), ("b".into(), some("low")));
        // Not in the list: nobody knows its level.
        assert_eq!(own(json!({ "model": "x" })), ("x".into(), None));
        assert_eq!(read(&[], &Value::Null), Offers::default());
    }
}
