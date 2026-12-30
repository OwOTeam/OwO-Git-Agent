//! Metadata for "Ask AI". Local runtimes must report the size they serve.

use serde_json::{Value, json};

use super::http::Http;
use super::{Connection, is_local_url};

pub(crate) enum Lookup {
    Anthropic,
    Listed,
    LmStudio,
    Ollama,
    Local,
}

impl Lookup {
    pub(crate) fn at(target: &Connection) -> Option<Self> {
        let local = is_local_url(&target.base_url);
        match target.spec.id {
            "anthropic" => Some(Self::Anthropic),
            "deepseek" | "openrouter" | "mistral" | "moonshot" | "xai" => Some(Self::Listed),
            "lmstudio" => Some(Self::LmStudio),
            "ollama" if !local || target.is_local() => Some(Self::Ollama),
            // Gateways and servers without a key of their own.
            _ if !target.spec.needs_key && target.is_local() => Some(Self::Local),
            _ => None,
        }
    }

    pub(crate) async fn read(self, target: &Connection, local_only: bool) -> Option<u32> {
        let base = target.base_url.trim_end_matches('/');
        let model = &target.model;
        let address = if matches!(self, Self::Listed) {
            base
        } else {
            base.strip_suffix("/v1").unwrap_or(base)
        };
        let http = Http::new(address, target.key.clone()).ok()?;
        match self {
            Self::Anthropic => {
                let info = http.anthropic().model_metadata(model).await?;
                length(&info["max_input_tokens"])
            }
            Self::LmStudio => lm_studio(&http, model).await,
            Self::Ollama => ollama(&http, target, local_only).await,
            Self::Local => {
                if let Some(size) = llama_cpp(&http, model).await {
                    return Some(size);
                }
                if let Some(size) = lm_studio(&http, model).await {
                    return Some(size);
                }
                ollama(&http, target, local_only).await
            }
            Self::Listed => {
                let reply = http.metadata("/models", None).await.ok()?;
                listed(&reply, model, target.spec.id)
            }
        }
    }
}

fn length(value: &Value) -> Option<u32> {
    u32::try_from(value.as_u64()?).ok().filter(|n| *n > 0)
}

fn row<'a>(list: &'a Value, model: &str) -> Option<&'a Value> {
    list["data"]
        .as_array()?
        .iter()
        .find(|item| item["id"] == model)
}

fn listed(reply: &Value, model: &str, provider: &str) -> Option<u32> {
    let item = row(reply, model)?;
    match provider {
        "deepseek" => length(&item["context_window"]),
        "openrouter" => length(&item["top_provider"]["context_length"])
            .or_else(|| length(&item["context_length"])),
        "mistral" => length(&item["max_context_length"]),
        "moonshot" | "xai" => length(&item["context_length"]),
        _ => None,
    }
}

async fn llama_cpp(http: &Http, model: &str) -> Option<u32> {
    if let Ok(props) = http.metadata("/props", None).await {
        let configured = &props["default_generation_settings"]["n_ctx"];
        if let Some(size) = length(configured) {
            return Some(size);
        }
        // A zero marks the router. Only accept its model list as such after
        // seeing this field; generic catalogs also advertise context_length.
        if configured.as_u64() == Some(0)
            && let Ok(reply) = http.metadata("/models", None).await
            && let Some(size) = row(&reply, model).and_then(|item| length(&item["context_length"]))
        {
            return Some(size);
        }
    }
    let reply = http.metadata("/v1/models", None).await.ok()?;
    length(&row(&reply, model)?["meta"]["n_ctx"])
}

async fn lm_studio(http: &Http, model: &str) -> Option<u32> {
    if let Ok(reply) = http.metadata("/api/v1/models", None).await
        && let Some(size) = loaded_lm_studio(&reply, model)
    {
        return Some(size);
    }
    let reply = http.metadata("/api/v0/models", None).await.ok()?;
    length(&row(&reply, model)?["loaded_context_length"])
}

fn loaded_lm_studio(reply: &Value, model: &str) -> Option<u32> {
    let models = reply["models"].as_array()?;
    let mut by_id = None;
    let mut by_model = None;
    for item in models {
        let Some(instances) = item["loaded_instances"].as_array() else {
            continue;
        };
        for instance in instances {
            let Some(size) = length(&instance["config"]["context_length"]) else {
                continue;
            };
            if instance["id"] == model {
                by_id = Some(by_id.map_or(size, |old: u32| old.min(size)));
            } else if item["key"] == model || item["id"] == model {
                by_model = Some(by_model.map_or(size, |old: u32| old.min(size)));
            }
        }
    }
    by_id.or(by_model)
}

async fn ollama(http: &Http, target: &Connection, local_only: bool) -> Option<u32> {
    let model = target.model.as_str();
    let ps = http.metadata("/api/ps", None).await.ok();
    let models = ps.as_ref().and_then(|value| value["models"].as_array());
    if models.is_none() && target.spec.id != "ollama" {
        return None;
    }
    let alias = format!("{model}:latest");
    let matches = |name: &Value| name == model || name == alias.as_str();
    if let Some(loaded) = models
        .into_iter()
        .flatten()
        .find(|item| matches(&item["name"]) || matches(&item["model"]))
    {
        return length(&loaded["context_length"]);
    }
    // The local Ollama server can pass a show request on for a cloud alias.
    // Its list identifies installed aliases without sending a show request.
    if local_only {
        let tags = http.metadata("/api/tags", None).await.ok()?;
        if target.ollama_is_local(&tags) != Some(true) {
            return None;
        }
    }
    let reply = http
        .metadata("/api/show", Some(json!({"model": model})))
        .await
        .ok()?;
    length(&reply["serving_context_length"])
        .or_else(|| length(&reply["num_ctx"]))
        .or_else(|| ollama_parameters(&reply["parameters"]))
}

fn ollama_parameters(parameters: &Value) -> Option<u32> {
    length(&parameters["num_ctx"]).or_else(|| {
        parameters.as_str()?.lines().find_map(|line| {
            let mut fields = line.split_whitespace();
            if fields.next()? == "num_ctx" {
                fields.next()?.parse().ok().filter(|n| *n > 0)
            } else {
                None
            }
        })
    })
}
