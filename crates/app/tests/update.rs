//! Replaces an installed program by a later version, as a user would see it:
//! the real program, a real archive and a real signature. Only the place it
//! comes from and the window are stand-ins.
//!
//! On Windows, the folders of the user cannot be moved, so this changes the
//! real ones. It runs there only if `OWO_TEST_MAY_INSTALL` is set, as in CI.
#![cfg(any(target_os = "linux", windows))]
#![allow(clippy::unwrap_used)]

mod shop;

use serde_json::{Value, json};
use shop::{World, built, later, made_later, may_install};

#[tokio::test]
async fn a_click_installs_the_new_version() {
    if !may_install() {
        return;
    }
    let mut world = World::new();
    let program = built(world.folder.path());
    let first = world.download("first", &program);
    world.install(&first);
    world.release(&made_later(&program));
    world.start().await;
    if cfg!(unix) {
        // A window is open.
        std::fs::write(world.at("window"), "").unwrap();
    }

    let start = world
        .call("PUT", "/autostart", json!({ "on": true }), true)
        .await;
    assert_eq!(start, json!({ "available": true, "on": true }));

    let state = world.call("POST", "/update/check", json!({}), true).await;
    assert_eq!(state["found"]["version"], later());
    assert_eq!(state["can_install"], true, "{state}");
    world.call("POST", "/update/install", json!({}), true).await;
    world
        .wait("the new version", async || {
            world.version().await == Some(later())
                && world.state(true).await["result"]["version"] == later()
        })
        .await;
    if cfg!(unix) {
        world
            .wait("the window", async || {
                world.window_log().contains("--link=")
            })
            .await;
        let log = world.window_log();
        // Once to close it, and once more to see that it is gone.
        assert_eq!(log.matches("--leave").count(), 2, "{log}");
        assert!(!log.contains("--in-tray"), "{log}");
        let window = world.at("home/.local/lib/owo-git-agent/owo-git-agent-window");
        let window = std::fs::read_to_string(window).unwrap();
        assert!(window.contains(&format!("# owo-git-agent-v{}", later())));
        // For systemd, the service never ended.
        let service = world.service.as_mut().unwrap();
        assert!(service.try_wait().unwrap().is_none());
    }
    let state = world.state(true).await;
    assert_eq!(state["result"]["succeeded"], true, "{state}");
    assert!(state["found"].is_null() && state["progress"].is_null());
    let start = world.call("GET", "/autostart", Value::Null, true).await;
    assert_eq!(start["on"], true);
    let start = world
        .call("PUT", "/autostart", json!({ "on": false }), true)
        .await;
    assert_eq!(start["on"], false);
    world
        .wait("the space to be free again", async || {
            !world.at("agent/updates").exists()
        })
        .await;
}

/// The new version installs itself and changes the settings, but cannot run.
#[cfg(target_os = "linux")]
#[tokio::test]
async fn a_version_that_does_not_run_is_taken_back() {
    use owo_git_domain::release::own;
    use std::time::Duration;

    let mut world = World::new();
    let program = built(world.folder.path());
    let first = world.download("first", &program);
    world.install(&first);
    let broken = "#!/bin/sh\n\
        case $1 in install)\n\
        rm \"$HOME/.local/bin/owo-git-agent\"; cp \"$0\" \"$HOME/.local/bin/owo-git-agent\"\n\
        echo '{\"from\":\"the future\"}' > \"$OWO_GIT_AGENT_HOME/settings.json\";;\n\
        *) exit 1;; esac\n";
    world.release(broken.as_bytes());
    world.start().await;
    std::fs::write(world.at("window"), "").unwrap();

    world.call("POST", "/update/check", json!({}), true).await;
    let mut settings = world.call("GET", "/settings", Value::Null, true).await;
    settings["updates"] = json!("auto");
    settings["fetch_minutes"] = json!(60);
    world.call("PUT", "/settings", settings, true).await;
    // Not while somebody looks at it.
    for _ in 0..25 {
        let state = world.state(true).await;
        assert!(state["progress"].is_null(), "{state}");
        tokio::time::sleep(Duration::from_millis(200)).await;
    }
    assert_eq!(world.downloads(), 0);
    world
        .wait("the old version again", async || {
            world.state(false).await["result"]["version"] == later()
        })
        .await;
    assert_eq!(world.version().await.unwrap(), own());
    assert_eq!(world.state(false).await["result"]["succeeded"], false);
    let settings = world.call("GET", "/settings", Value::Null, false).await;
    assert_eq!(settings["fetch_minutes"], 60, "{settings}");
    let installed = std::fs::read(world.installed()).unwrap();
    assert_eq!(installed.len(), program.len());
    world
        .wait("the window", async || {
            world.window_log().contains("--link=")
        })
        .await;
    // It was in nobody's way before, and is not now.
    assert!(world.window_log().contains("--in-tray"));
    let service = world.service.as_mut().unwrap();
    assert!(service.try_wait().unwrap().is_none());
    // It does not try the same version again by itself.
    tokio::time::sleep(Duration::from_secs(6)).await;
    assert!(world.state(false).await["progress"].is_null());
    assert_eq!(world.downloads(), 1);
}
