//! Antigravity subscription limits and the optional tier name.

pub(crate) mod tier;

use std::path::Path;
use std::process::Stdio;
use std::time::Duration;

use owo_git_domain::plan::{FIVE_HOURS, WEEK, Window};
use owo_git_domain::time::seconds;
use serde_json::Value;
use tokio::process::Command;

use super::Account;
use super::process::{Pushing, command};
use crate::error::{EngineError, Result};

const PLAN_TIMEOUT: Duration = Duration::from_secs(30);
const EXIT_ONE: &str = "usage exited with status 1";

/// agy can exit 1 without a message when signed out. Keep the existing quota
/// reading, but err on the side of forgetting the account's tier and session.
pub(crate) fn invalidates_tier(error: &EngineError) -> bool {
    error.code == "agent_failed" && error.detail == EXIT_ONE
}

/// Reads what is left of the user's Antigravity subscription without spending
/// quota. Never calls `agy login --status`, which prints the account email.
pub async fn plan(program: &Path, folder: &Path) -> Result<Account> {
    let output = usage_output(program, folder).await?;
    let windows = parse_usage(&output)?;
    Ok(Account {
        signed_in: true,
        subscription: true,
        login: None,
        gateway: false,
        kind: None,
        email: None,
        windows,
        credits: None,
    })
}

async fn usage_output(program: &Path, folder: &Path) -> Result<String> {
    let mut command: Command = command(program, folder, &Pushing::Allowed);
    command
        .args(["usage", "--json"])
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .kill_on_drop(true);
    let output = tokio::time::timeout(PLAN_TIMEOUT, command.output()).await;
    let output = output
        .map_err(|_| EngineError::new("agent_failed", "no answer"))?
        .map_err(|error| match error.kind() {
            std::io::ErrorKind::NotFound => EngineError::code("agent_not_found"),
            _ => EngineError::new("agent_failed", "could not start"),
        })?;
    if !output.status.success() {
        // Output is never put into errors or logs.
        let detail = match output.status.code() {
            Some(1) => EXIT_ONE,
            _ => "usage failed",
        };
        return Err(EngineError::new("agent_failed", detail));
    }
    Ok(String::from_utf8_lossy(&output.stdout).into_owned())
}

/// Parses the undocumented `agy usage --json` output into subscription windows.
/// Unrecognised entries are skipped; if none can be understood, this returns an
/// error instead of reporting 0% or 100%.
fn parse_usage(text: &str) -> Result<Vec<Window>> {
    let body: Value =
        serde_json::from_str(text).map_err(|_| EngineError::new("agent_failed", "bad usage"))?;
    if body["status"].as_str() != Some("SUCCESS") {
        return Err(EngineError::new("agent_failed", "usage failed"));
    }
    let command = &body["command"];
    if command["name"].as_str() != Some("usage") {
        return Err(EngineError::new("agent_failed", "bad usage"));
    }
    let groups = command["data"]["groups"]
        .as_array()
        .ok_or_else(|| EngineError::new("agent_failed", "no limits"))?;
    let mut windows = Vec::new();
    for group in groups {
        let Some(name) = group["name"]
            .as_str()
            .map(str::trim)
            .filter(|name| !name.is_empty())
        else {
            continue;
        };
        let Some(buckets) = group["buckets"].as_array() else {
            continue;
        };
        for bucket in buckets {
            if let Some(window) = parse_bucket(name, bucket) {
                windows.push(window);
            }
        }
    }
    if windows.is_empty() {
        return Err(EngineError::new("agent_failed", "no limits"));
    }
    Ok(windows)
}

fn parse_bucket(scope: &str, bucket: &Value) -> Option<Window> {
    let minutes = match bucket["window"].as_str()? {
        "5h" => Some(FIVE_HOURS),
        "weekly" => Some(WEEK),
        _ => None,
    }?;
    let remaining = bucket["remaining_fraction"]
        .as_f64()
        .filter(|fraction| fraction.is_finite() && (0.0..=1.0).contains(fraction))?;
    Some(Window {
        minutes: Some(minutes),
        scope: Some(scope.to_owned()),
        used: used_from_remaining(remaining),
        resets_at: bucket["reset_time"].as_str().and_then(seconds),
    })
}

/// What is left is rounded down, so 0.4% is reported as nothing left and never as
/// 1%. The small addition is for numbers such as 0.29, which are a little less
/// than they look: 0.29 * 100 is 28.999….
fn used_from_remaining(remaining: f64) -> u8 {
    100 - (remaining * 100.0 + 1e-6).floor().clamp(0.0, 100.0) as u8
}

#[cfg(test)]
mod tests {
    use super::*;

    const SAMPLE: &str = r#"{"status":"SUCCESS","command":{"name":"usage","data":{"groups":[
        {"name":"Gemini Models","buckets":[
            {"id":"gemini-weekly","window":"weekly","remaining_fraction":0.8488943576812744,"reset_time":"2026-12-30T23:04:16Z"},
            {"id":"gemini-5h","window":"5h","remaining_fraction":0.9438368678092957,"reset_time":"2026-12-27T04:20:32Z"}]},
        {"name":"Claude and GPT models","buckets":[
            {"id":"3p-weekly","window":"weekly","remaining_fraction":1},
            {"id":"3p-5h","window":"5h","remaining_fraction":1}]}]}}}"#;

    #[test]
    fn parses_real_response_and_missing_reset_time() {
        let windows = parse_usage(SAMPLE).unwrap();
        assert_eq!(
            windows,
            [
                Window {
                    minutes: Some(WEEK),
                    scope: Some("Gemini Models".to_owned()),
                    used: 16,
                    resets_at: Some(seconds("2026-12-30T23:04:16Z").unwrap()),
                },
                Window {
                    minutes: Some(FIVE_HOURS),
                    scope: Some("Gemini Models".to_owned()),
                    used: 6,
                    resets_at: Some(seconds("2026-12-27T04:20:32Z").unwrap()),
                },
                Window {
                    minutes: Some(WEEK),
                    scope: Some("Claude and GPT models".to_owned()),
                    used: 0,
                    resets_at: None,
                },
                Window {
                    minutes: Some(FIVE_HOURS),
                    scope: Some("Claude and GPT models".to_owned()),
                    used: 0,
                    resets_at: None,
                },
            ]
        );
    }

    #[test]
    fn rounds_used_up_so_remaining_is_never_overstated() {
        assert_eq!(used_from_remaining(0.004), 100);
        assert_eq!(100 - used_from_remaining(0.004), 0);
        assert_eq!(used_from_remaining(0.0), 100);
        assert_eq!(used_from_remaining(1.0), 0);
        assert_eq!(used_from_remaining(0.999), 1);
        // Whole percents stay what they are.
        for left in 0..=100_u8 {
            assert_eq!(100 - used_from_remaining(f64::from(left) / 100.0), left);
        }
    }

    #[test]
    fn keeps_extra_groups_and_skips_unrecognised_entries() {
        let text = r#"{"status":"SUCCESS","command":{"name":"usage","data":{"groups":[
            {"name":"","buckets":[{"window":"5h","remaining_fraction":0.5}]},
            {"name":"Gemini Models","buckets":[
                {"window":"monthly","remaining_fraction":0.5},
                {"window":"5h","remaining_fraction":1.2},
                {"window":"weekly","remaining_fraction":-0.1},
                {"window":"5h","remaining_fraction":"bad"},
                {"window":"5h","remaining_fraction":0.5,"reset_time":"not-a-time"}]},
            {"name":"Extra Models","buckets":[
                {"window":"5h","remaining_fraction":0.25},
                {"window":"weekly","remaining_fraction":0.5}]}]}}}"#;
        let windows = parse_usage(text).unwrap();
        assert_eq!(
            windows,
            [
                Window {
                    minutes: Some(FIVE_HOURS),
                    scope: Some("Gemini Models".to_owned()),
                    used: 50,
                    resets_at: None,
                },
                Window {
                    minutes: Some(FIVE_HOURS),
                    scope: Some("Extra Models".to_owned()),
                    used: 75,
                    resets_at: None,
                },
                Window {
                    minutes: Some(WEEK),
                    scope: Some("Extra Models".to_owned()),
                    used: 50,
                    resets_at: None,
                },
            ]
        );
    }

    #[test]
    fn rejects_invalid_or_fully_unrecognised_output() {
        for bad in [
            "",
            "not json",
            r#"{"status":"ERROR","command":{"name":"usage","data":{"groups":[]}}}"#,
            r#"{"status":"SUCCESS","command":{"name":"login","data":{"groups":[]}}}"#,
            r#"{"status":"SUCCESS","command":{"name":"usage","data":{}}}"#,
            r#"{"status":"SUCCESS","command":{"name":"usage","data":{"groups":[]}}}"#,
            r#"{"status":"SUCCESS","command":{"name":"usage","data":{"groups":[{"name":"X","buckets":[{"window":"day","remaining_fraction":0.5}]}]}}}"#,
            r#"{"status":"SUCCESS","command":{"name":"usage","data":{"groups":[{"name":"X","buckets":[{"window":"5h","percent":50}]}]}}}"#,
        ] {
            let error = parse_usage(bad).unwrap_err();
            assert_eq!(error.code, "agent_failed", "{bad}");
        }
    }

    #[cfg(unix)]
    #[tokio::test]
    async fn handles_exit_one_missing_binary_and_never_leaks_output() {
        use std::os::unix::fs::PermissionsExt;

        let folder = tempfile::tempdir().unwrap();
        let missing = plan(Path::new("/no/antigravity"), folder.path()).await;
        assert_eq!(missing.unwrap_err().code, "agent_not_found");

        let failing = folder.path().join("agy");
        let body = "#!/bin/sh\necho 'secret@example.com'\necho 'stderr@example.com' >&2\nexit 1\n";
        std::fs::write(&failing, body).unwrap();
        std::fs::set_permissions(&failing, std::fs::Permissions::from_mode(0o755)).unwrap();
        let error = plan(&failing, folder.path()).await.unwrap_err();
        assert_eq!(error.code, "agent_failed");
        assert!(!error.detail.contains("example.com"), "{}", error.detail);

        let working = folder.path().join("agy-ok");
        let body = format!("#!/bin/sh\npwd > \"$0.cwd\"\ncat <<'EOF'\n{SAMPLE}\nEOF\n");
        std::fs::write(&working, body).unwrap();
        std::fs::set_permissions(&working, std::fs::Permissions::from_mode(0o755)).unwrap();
        let cwd = folder.path().join("own-data");
        std::fs::create_dir_all(&cwd).unwrap();
        let account = plan(&working, &cwd).await.unwrap();
        assert!(account.signed_in && account.subscription && !account.gateway);
        assert_eq!(
            (account.kind, account.credits, account.email),
            (None, None, None)
        );
        assert_eq!(account.windows.len(), 4);
        let ran_in = std::fs::read_to_string(folder.path().join("agy-ok.cwd")).unwrap();
        assert_eq!(
            crate::true_path::true_path(Path::new(ran_in.trim())).unwrap(),
            crate::true_path::true_path(&cwd).unwrap()
        );
    }
}
