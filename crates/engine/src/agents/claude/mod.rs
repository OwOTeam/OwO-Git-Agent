//! Claude Code through `claude -p`: one JSON message for each line. It asks
//! for permission through a tool of this program, not here (ADR-0024).

mod copy;
mod count;
mod models;
mod turn;

use std::io::Write;
use std::path::Path;
use std::process::Stdio;
use std::time::Duration;

use owo_git_domain::plan::{Credits, Window};
use owo_git_domain::task::Permission;
use owo_git_domain::time::seconds;
use owo_git_domain::usage::Paid;
use serde_json::{Value, json};
use tempfile::NamedTempFile;
use tokio::process::Command;
use tokio::sync::mpsc;

pub(super) use self::copy::{answer, configure};
pub use self::models::offers;
pub use self::turn::subject;

use self::count::Counter;
use self::turn::Run;
use super::process::{Pushing, Talking, command, guard};
use super::{Account, Session, Start};
use crate::error::{EngineError, Result};
use crate::workspace::CodexHome;

/// Name of the tool that asks the user. The service provides it.
const ASK: &str = "mcp__owo__approve";
/// How long the user may take to answer, in milliseconds: a day. Without it,
/// Claude Code gives up after a minute.
const PATIENCE: u64 = 86_400_000;
const PLAN_TIMEOUT: Duration = Duration::from_secs(30);
/// A level in this variable counts more than the argument
/// (code.claude.com/docs/en/model-config, 2026-12-26).
const EFFORT: &str = "CLAUDE_CODE_EFFORT_LEVEL";

pub fn start(start: Start, home: Option<CodexHome>) -> Result<Session> {
    // In a file only the user can read: arguments are visible to everybody.
    let servers = servers(&start)?;
    let routed = home.is_some();
    let stopped = home.as_ref().map(|one| one.stopped.clone());
    let command = command_of(&start, servers.path(), routed);
    let talking = Talking::task(command, home)?;
    let (orders, received) = mpsc::channel(8);
    let (sender, events) = mpsc::channel(64);
    let run = if routed {
        Run::routed(start.model.model)
    } else {
        let gateway = has_gateway(&start.folder);
        let counter = Counter::new(start.program, start.folder, gateway, start.beyond);
        Run::new(counter, start.model.model, start.resume.is_some())
    };
    tokio::spawn(super::drive(
        stopped,
        run.run(talking, servers, received, sender),
    ));
    Ok(Session { orders, events })
}

fn command_of(start: &Start, servers: &Path, routed: bool) -> Command {
    let mut command = command(&start.program, &start.folder, &start.pushing);
    guard(&mut command, start);
    command.args(["-p", "--input-format", "stream-json"]);
    command.args(["--output-format", "stream-json", "--verbose"]);
    if routed {
        command.args(["--strict-mcp-config", "--setting-sources", ""]);
        let rules = start.folder.join("CLAUDE.md");
        if rules.symlink_metadata().is_ok_and(|file| file.is_file()) {
            command.arg("--append-system-prompt-file").arg(rules);
        }
        command.args(["--settings", r#"{"disableAllHooks":true}"#]);
    }
    let mode = if routed {
        "default"
    } else {
        mode(start.permission)
    };
    command.args(["--permission-mode", mode]);
    command.args(["--permission-prompt-tool", ASK, "--mcp-config"]);
    command.arg(servers);
    if !start.tools.free.is_empty() {
        let names = start.tools.free.iter();
        let names: Vec<_> = names.map(|name| format!("mcp__owo__{name}")).collect();
        command.args(["--allowedTools", &names.join(",")]);
    }
    if let Some(model) = &start.model.model {
        command.args(["--model", model]);
    }
    if let Some(effort) = &start.model.effort {
        command.args(["--effort", effort]);
        command.env(EFFORT, effort);
    }
    if let Some(conversation) = &start.resume {
        command.args(["--resume", conversation]);
    }
    command
}

fn mode(permission: Permission) -> &'static str {
    match permission {
        Permission::Plan => "plan",
        Permission::Manual => "manual",
        Permission::Auto => "auto",
        Permission::Full => "bypassPermissions",
    }
}

fn servers(start: &Start) -> Result<NamedTempFile> {
    let servers = json!({ "mcpServers": { "owo": {
        "type": "http",
        "url": start.tools.url,
        "headers": { "Authorization": format!("Bearer {}", start.tools.token) },
        "timeout": PATIENCE,
    } } });
    // Created with mode 0600 on Unix.
    let mut file = tempfile::Builder::new().suffix(".json").tempfile()?;
    file.write_all(servers.to_string().as_bytes())?;
    Ok(file)
}

/// Whether somebody is signed in, and what is left of the subscription.
/// Neither needs a request to a model.
pub async fn plan(program: &Path, folder: &Path) -> Result<Account> {
    let status = ["auth", "status", "--json"];
    let usage = [
        "-p",
        "/usage",
        "--output-format",
        "stream-json",
        "--verbose",
        "--no-session-persistence",
        "--permission-mode",
        "plan",
    ];
    let (status, usage) = tokio::join!(
        lines(program, folder, &status),
        lines(program, folder, &usage)
    );
    // Printed over several lines.
    let status: Value = serde_json::from_str(&status?)
        .map_err(|_| EngineError::new("agent_failed", "no status"))?;
    let method = status["authMethod"].as_str().unwrap_or_default();
    let signed_in = status["loggedIn"] == true;
    let by_login = signed_in && method == "claude.ai";
    let limits = usage.map(|usage| reported(&usage));
    // Without a subscription, there is nothing to report. With one, silence
    // does not mean that there are no limits.
    let limits = match limits {
        Ok(None) if by_login => return Err(EngineError::new("agent_failed", "no limits")),
        Err(error) if by_login => return Err(error),
        limits => limits.ok().flatten().unwrap_or_default(),
    };
    let windows: Vec<Window> = limits.iter().flat_map(windows).collect();
    Ok(Account {
        signed_in,
        subscription: by_login || (signed_in && !windows.is_empty()),
        login: match method {
            "api_key" | "apiKey" => Some(Paid::Key),
            "claude.ai" => Some(Paid::Plan),
            _ => None,
        },
        gateway: has_gateway(folder),
        // Such as "max". It does not say which of the two sizes of Max it is.
        kind: status["subscriptionType"].as_str().map(str::to_owned),
        email: status["email"].as_str().map(str::to_owned),
        credits: limits.iter().find_map(credits),
        windows,
    })
}

/// What the messages say about limits, or `None` if none of them does.
fn reported(usage: &str) -> Option<Vec<Value>> {
    let messages = usage
        .lines()
        .filter_map(|line| serde_json::from_str::<Value>(line).ok());
    let limits = messages.map(|message| message["usage_report"]["rate_limits"].clone());
    let limits: Vec<Value> = limits.filter(Value::is_object).collect();
    (!limits.is_empty()).then_some(limits)
}

/// How requests without a key are paid. A token or a cloud can stand behind it
/// as well, and then nobody knows what they cost.
async fn paid_by_login(program: &Path, folder: &Path) -> Option<Paid> {
    let status = lines(program, folder, &["auth", "status", "--json"]).await;
    let status: Value = serde_json::from_str(&status.ok()?).ok()?;
    (status["authMethod"] == "claude.ai").then_some(Paid::Plan)
}

async fn lines(program: &Path, folder: &Path, args: &[&str]) -> Result<String> {
    let mut command: Command = command(program, folder, &Pushing::Allowed);
    command
        .args(args)
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .kill_on_drop(true);
    let output = tokio::time::timeout(PLAN_TIMEOUT, command.output()).await;
    let output = output
        .map_err(|_| EngineError::new("agent_failed", "no answer"))?
        .map_err(|error| match error.kind() {
            std::io::ErrorKind::NotFound => EngineError::code("agent_not_found"),
            _ => EngineError::new("agent_failed", error.to_string()),
        })?;
    Ok(String::from_utf8_lossy(&output.stdout).into_owned())
}

/// The settings of the user or of the project name another address. Only
/// whether there is one is of interest, never the key next to it.
fn has_gateway(folder: &Path) -> bool {
    const NAME: &str = "ANTHROPIC_BASE_URL";
    let named = |settings: &Value| settings["env"][NAME].is_string();
    std::env::var_os(NAME).is_some() || settings(folder).iter().any(named)
}

/// The files with settings that Claude Code reads in a folder. The first one
/// that says something counts.
fn settings(folder: &Path) -> Vec<Value> {
    let own = std::env::var_os("CLAUDE_CONFIG_DIR").map(std::path::PathBuf::from);
    let home = || directories::BaseDirs::new().map(|all| all.home_dir().join(".claude"));
    let project = folder.join(".claude");
    let files = [
        Some(project.join("settings.local.json")),
        Some(project.join("settings.json")),
        own.or_else(home).map(|own| own.join("settings.json")),
    ];
    let read = |file| {
        let text = std::fs::read(file).unwrap_or_default();
        serde_json::from_slice(&text).unwrap_or_default()
    };
    files.into_iter().flatten().map(read).collect()
}

/// What Claude Code calls usage credits: spent and allowed in this period.
/// They count only while they can pay for something.
fn credits(limits: &Value) -> Option<Credits> {
    let extra = &limits["extra_usage"];
    // Amounts come with a fraction, though their unit is the smallest one.
    let amount = |name: &str| extra[name].as_f64().filter(|amount| *amount >= 0.0);
    let (spent, cap) = (amount("used_credits"), amount("monthly_limit"));
    let is_over = spent.zip(cap).is_some_and(|(spent, cap)| spent >= cap);
    (extra["is_enabled"] == true && !is_over).then(|| Credits {
        spent: spent.map(|amount| amount.round() as u64),
        cap: cap.map(|amount| amount.round() as u64),
        currency: extra["currency"].as_str().map(str::to_owned),
        ..Credits::default()
    })
}

fn windows(limits: &Value) -> Vec<Window> {
    let rows = limits["limits"].as_array().into_iter().flatten();
    rows.filter_map(|row| {
        let kind = row["kind"].as_str()?;
        Some(Window {
            minutes: match row["group"].as_str().unwrap_or(kind) {
                "session" => Some(5 * 60),
                "weekly" => Some(7 * 24 * 60),
                _ => None,
            },
            scope: row["scope"]["model"]["display_name"]
                .as_str()
                .map(str::to_owned),
            used: row["percent"].as_f64()?.clamp(0.0, 100.0).round() as u8,
            resets_at: row["resets_at"].as_str().and_then(seconds),
        })
    })
    .collect()
}

#[cfg(test)]
mod tests {
    use owo_git_domain::agent_model::AgentModel;

    use super::*;

    #[test]
    fn the_project_can_name_another_address() {
        let folder = tempfile::tempdir().unwrap();
        let before = has_gateway(folder.path());
        std::fs::create_dir(folder.path().join(".claude")).unwrap();
        let settings = json!({ "env": { "ANTHROPIC_BASE_URL": "https://example.com" } });
        let file = folder.path().join(".claude/settings.local.json");
        std::fs::write(file, settings.to_string()).unwrap();
        // The computer that runs this may have one of its own.
        assert!(has_gateway(folder.path()), "{before}");
    }

    #[test]
    fn no_word_about_limits_is_not_the_same_as_no_limits() {
        assert_eq!(reported(""), None);
        assert_eq!(reported("not JSON\n{\"type\":\"assistant\"}\n"), None);
        let none = json!({ "usage_report": { "rate_limits": { "limits": [] } } });
        let found = reported(&format!("{{}}\n{none}\n")).unwrap();
        assert!(found.iter().flat_map(windows).next().is_none());
    }

    #[test]
    fn reads_the_limits_of_a_subscription() {
        let limits = json!({ "limits": [
            { "kind": "session", "group": "session", "percent": 36.4, "resets_at": "2026-12-24T17:00:00Z", "scope": null },
            { "kind": "weekly_scoped", "group": "weekly", "percent": 88, "resets_at": null,
              "scope": { "model": { "display_name": "Opus" } } },
        ] });
        assert_eq!(
            windows(&limits),
            [
                Window {
                    minutes: Some(300),
                    scope: None,
                    used: 36,
                    resets_at: Some(1_798_131_600)
                },
                Window {
                    minutes: Some(10_080),
                    scope: Some("Opus".into()),
                    used: 88,
                    resets_at: None
                },
            ]
        );
        assert!(windows(&Value::Null).is_empty());
    }

    #[test]
    fn credits_count_only_while_they_can_pay() {
        let limits = |on: bool| {
            json!({ "extra_usage": { "is_enabled": on, "monthly_limit": null,
                "used_credits": 1240.0, "utilization": null, "currency": "USD" } })
        };
        let expected = Credits {
            spent: Some(1240),
            currency: Some("USD".into()),
            ..Credits::default()
        };
        assert_eq!(credits(&limits(true)), Some(expected));
        assert_eq!(credits(&limits(false)), None);
        assert_eq!(credits(&Value::Null), None);
        // At the limit of the user, Claude Code waits for the reset as well.
        let capped = |cap: f64| {
            json!({ "extra_usage": { "is_enabled": true, "monthly_limit": cap,
                "used_credits": 5000.0, "currency": "USD" } })
        };
        assert_eq!(credits(&capped(5001.0)).unwrap().cap, Some(5001));
        assert_eq!(credits(&capped(5000.0)), None);
        assert_eq!(credits(&capped(0.0)), None);
    }

    #[test]
    fn the_chosen_level_counts_more_than_one_in_the_environment() {
        let start = |effort: Option<&str>| Start {
            program: "claude".into(),
            folder: "/".into(),
            permission: Permission::Plan,
            pushing: Pushing::Allowed,
            model: AgentModel {
                model: Some("opus".into()),
                effort: effort.map(str::to_owned),
            },
            beyond: Some(false),
            credits: false,
            resume: Some("conversation".into()),
            counted: None,
            tools: super::super::Tools {
                url: String::new(),
                token: "secret".into(),
                free: Vec::new(),
            },
            guard: None,
        };
        let command = command_of(&start(Some("high")), Path::new("servers.json"), false);
        let command = command.as_std();
        let args: Vec<_> = command
            .get_args()
            .map(|arg| arg.to_string_lossy())
            .collect();
        let has = |name: &str, value: &str| args.windows(2).any(|two| two == [name, value]);
        assert!(
            has("--model", "opus") && has("--effort", "high"),
            "{args:?}"
        );
        assert!(has("--resume", "conversation"));
        let mut all = command.get_envs().filter(|(name, _)| *name == EFFORT);
        assert_eq!(all.next().unwrap().1.unwrap(), "high");
        // Without a choice, what the user has set stays.
        let command = command_of(&start(None), Path::new("servers.json"), false);
        assert!(command.as_std().get_envs().all(|(name, _)| name != EFFORT));
    }
}
