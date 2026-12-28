//! app-server 0.180.0. Read-only applies to the shell, not to MCP or
//! lifecycle hooks. Disable tools before opening the server and on the fork.

use serde_json::{Value, json};
use tokio::process::Command;

use super::Protocol;
use crate::agents::copy::failed;
use crate::error::Result;

fn settings() -> Value {
    let mut options = json!({
        "notify": [],
        "web_search": "disabled",
        "browser_use.default_origin_policy.access": "deny",
        "computer_use.default_app_access": "deny",
        "history.persistence": "none",
        "otel.exporter": "none",
        "otel.trace_exporter": "none",
        "otel.metrics_exporter": "none"
    });
    for key in [
        "features.shell_tool",
        "features.unified_exec",
        "features.shell_snapshot",
        "features.view_image",
        "features.code_mode.enabled",
        "features.apps",
        "apps._default.enabled",
        "features.plugins",
        "features.remote_plugin",
        "plugins._default.enabled",
        "features.hooks",
        "features.image_generation",
        "features.standalone_web_search",
        "features.in_app_local_automation",
        "features.workspace_dependencies",
        "features.browser_use",
        "features.browser_use_external",
        "features.browser_use_full_cdp_access",
        "features.in_app_browser",
        "browser_use.allow_history_access",
        "features.computer_use",
        "features.multi_agent",
        "agents.enabled",
        "features.goals",
        "features.memories",
        "memories.generate_memories",
        "memories.use_memories",
        "features.skill_mcp_dependency_install",
        "skills.bundled.enabled",
        "skills.include_instructions",
        "otel.log_sse_deltas",
        "otel.log_user_prompt",
        "otel.log_agent_responses",
    ] {
        options[key] = Value::Bool(false);
    }
    options
}

pub(in crate::agents) fn configure(command: &mut Command) {
    // All values here are static booleans, plain strings and an empty array.
    // These have the same spelling in TOML and JSON.
    if let Value::Object(options) = settings() {
        for (key, value) in options {
            command.arg("-c").arg(format!("{key}={value}"));
        }
    }
    command.arg("app-server");
}

pub(super) fn overrides(read: &Value) -> Result<Value> {
    let mut options = settings();
    if !read["config"].is_object() {
        return Err(failed());
    }
    check_telemetry(&read["config"]["otel"])?;
    disable(&mut options, &read["config"])?;
    for layer in read["layers"].as_array().into_iter().flatten() {
        if layer["disabledReason"].is_null() {
            disable(&mut options, &layer["config"])?;
        }
    }
    Ok(options)
}

pub(super) async fn prepare(
    process: &mut Protocol<'_>,
    folder: &str,
    config: &mut Value,
) -> Result<()> {
    // Managed hooks can survive turning off user and project hooks.
    let answer = process
        .call(4, "configRequirements/read", Value::Null)
        .await?;
    let requirements = answer.get("requirements").ok_or_else(failed)?;
    check_telemetry(&requirements["otel"])?;
    if let Some(forced) = requirements["featureRequirements"].as_object() {
        for (name, value) in forced {
            let key = format!("features.{name}");
            if name != "unified_exec"
                && value == true
                && (config[&key] == false || config[format!("{key}.enabled")] == false)
            {
                return Err(failed());
            }
        }
    }
    let hooks = &requirements["hooks"];
    if !hooks.is_null()
        && hooks.as_object().is_none_or(|all| {
            all.values().any(|entry| {
                !entry.is_null() && entry.as_array().is_none_or(|rows| !rows.is_empty())
            })
        })
    {
        return Err(failed());
    }
    check_features(process, None).await?;
    // A literal $name in a question could otherwise inject a skill even
    // without the automatic catalog. Never forward a skill's dependencies.
    let wanted = json!({"cwds":[folder], "forceReload":true});
    let list = process.call(6, "skills/list", wanted).await?;
    let [entry] = list["data"].as_array().ok_or_else(failed)?.as_slice() else {
        return Err(failed());
    };
    if !entry["errors"].as_array().is_some_and(Vec::is_empty) {
        return Err(failed());
    }
    let mut rules = Vec::new();
    for skill in entry["skills"].as_array().ok_or_else(failed)? {
        let name = skill["name"]
            .as_str()
            .filter(|s| !s.is_empty())
            .ok_or_else(failed)?;
        rules.push(json!({"name":name, "enabled":false}));
    }
    config["skills.config"] = Value::Array(rules);
    Ok(())
}

// Only accept policies that cannot export text or run a header helper.
// CLI overrides are also checked in config/read, before forking.
fn check_telemetry(otel: &Value) -> Result<()> {
    if otel.is_null() {
        return Ok(());
    }
    let values = otel.as_object().ok_or_else(failed)?;
    for (name, value) in values {
        if value.is_null() {
            continue;
        }
        let safe = match name.as_str() {
            "exporter" | "trace_exporter" | "metrics_exporter" => value == "none",
            "environment"
            | "headers_helper_refresh_interval_ms"
            | "span_attributes"
            | "resource_attributes"
            | "tracestate" => true,
            "tool_result" => value["max_bytes"] == 0,
            _ => name.starts_with("log_") && value == false,
        };
        if !safe {
            return Err(failed());
        }
    }
    Ok(())
}

/// Check runtime values, including project/profile overrides. Unknown names
/// are omitted by the protocol. Require the core switches supported by 0.180.
pub(super) async fn check_features(process: &mut Protocol<'_>, thread: Option<&str>) -> Result<()> {
    let config = settings();
    let names: Vec<_> = config
        .as_object()
        .ok_or_else(failed)?
        .keys()
        .filter_map(|key| key.strip_prefix("features."))
        .map(|name| name.trim_end_matches(".enabled"))
        .collect();
    let wanted = json!({"names":names, "threadId":thread, "limit":100});
    let id = if thread.is_some() { 8 } else { 5 };
    let response = process.call(id, "experimentalFeature/list", wanted).await?;
    let features = response["data"].as_array().ok_or_else(failed)?;
    let core = ["hooks", "shell_tool", "plugins", "apps", "multi_agent"];
    if !response["nextCursor"].is_null()
        || features
            .iter()
            .any(|flag| flag["name"] != "unified_exec" && flag["enabled"] != false)
        || core
            .iter()
            .any(|name| !features.iter().any(|flag| flag["name"] == *name))
    {
        return Err(failed());
    }
    if let Some(id) = thread {
        check_servers(process, id).await?;
    }
    Ok(())
}

async fn check_servers(process: &mut Protocol<'_>, id: &str) -> Result<()> {
    let mut query = json!({"threadId": id, "detail": "toolsAndAuthOnly", "limit": 100});
    let mut seen = std::collections::BTreeSet::new();
    loop {
        let servers = process
            .call(
                10 + seen.len() as u64,
                "mcpServerStatus/list",
                query.clone(),
            )
            .await?;
        for entry in servers["data"].as_array().ok_or_else(failed)? {
            if entry["runtimeStatus"] != "disabled"
                || !entry["tools"]
                    .as_object()
                    .is_some_and(|tools| tools.is_empty())
            {
                return Err(failed());
            }
        }
        let cursor = &servers["nextCursor"];
        if cursor.is_null() {
            return Ok(());
        }
        let next = cursor.as_str().ok_or_else(failed)?;
        if next.is_empty() || !seen.insert(next.to_owned()) {
            return Err(failed());
        }
        query["cursor"] = cursor.clone();
    }
}

fn disable(options: &mut Value, config: &Value) -> Result<()> {
    // An empty map can merge with the existing one. Use the same dotted
    // overrides as the task server, naming each entry without copying any
    // command, header or token from the user's configuration.
    for table in ["mcp_servers", "plugins", "apps"] {
        let entries = &config[table];
        if entries.is_null() {
            continue;
        }
        for name in entries.as_object().ok_or_else(failed)?.keys() {
            // A dot would address a different setting.
            if name.is_empty() || name.contains('.') || name.chars().any(char::is_control) {
                return Err(failed());
            }
            options[format!("{table}.{name}.enabled")] = Value::Bool(false);
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reject_telemetry_that_could_export_content_or_start_a_helper() {
        for otel in [
            json!({"log_agent_responses":true}),
            json!({"log_user_prompt":true}),
            json!({"log_sse_deltas":true}),
            json!({"headers_helper":{"command":"untrusted"}}),
            json!({"trace_exporter":{"otlp_grpc":{}}}),
        ] {
            assert!(overrides(&json!({"config":{"otel":otel}})).is_err());
        }
        let safe = json!({"exporter":"none","log_agent_responses":false});
        assert!(overrides(&json!({"config":{"otel":safe}})).is_ok());
    }

    #[test]
    fn only_forwards_names_including_layered_servers() {
        let read = json!({
            "config": {
                "mcp_servers": {"first":{"command":"untrusted"}},
                "plugins":{"local@home":{"enabled":true}}
            },
            "layers":[{"config":{"mcp_servers":{"second":{"url":"untrusted"}}}}]
        });
        let config = overrides(&read).unwrap();
        assert_eq!(config["mcp_servers.first.enabled"], false);
        assert_eq!(config["mcp_servers.second.enabled"], false);
        assert_eq!(config["plugins.local@home.enabled"], false);
        assert!(!config.to_string().contains("untrusted"));
        assert!(overrides(&json!({"config":{"mcp_servers":{"a.b":{}}}})).is_err());
    }
}
