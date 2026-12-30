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
use shop::{ALONE, World, built, later, made_later, may_install};

#[tokio::test]
async fn a_click_installs_the_new_version() {
    if !may_install() {
        return;
    }
    let _alone = ALONE.lock().await;
    let mut world = World::new();
    let program = built(world.folder.path());
    let first = world.download("first", &program);
    world.install(&first);
    #[cfg(windows)]
    assert_eq!(registered_version(), owo_git_domain::release::own());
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
    assert_eq!(state["replaces_itself"], true, "{state}");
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
    #[cfg(windows)]
    assert_eq!(registered_version(), later());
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

#[cfg(windows)]
fn registered_version() -> String {
    use owo_git_engine::hidden::hide;
    use std::process::Command;

    let script = r"(Get-ItemProperty -ErrorAction Stop -LiteralPath 'HKCU:\Software\Microsoft\Windows\CurrentVersion\Uninstall\owo-git-agent').DisplayVersion";
    let output = hide(&mut Command::new("powershell"))
        .args(["-NoProfile", "-NonInteractive", "-Command", script])
        .output()
        .unwrap();
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    String::from_utf8(output.stdout).unwrap().trim().to_owned()
}

/// The files alone would change nothing: the old service would go on.
#[tokio::test]
async fn installing_by_hand_ends_the_old_version_and_starts_the_new_one() {
    if !may_install() {
        return;
    }
    let _alone = ALONE.lock().await;
    let mut world = World::new();
    let program = built(world.folder.path());
    let first = world.download("first", &program);
    let second = world.download("second", &made_later(&program));
    world.install(&first);
    world.start().await;
    if cfg!(unix) {
        std::fs::write(world.at("window"), "").unwrap();
    }
    let old = world.version().await;

    world.say_unsaved("yes").await;
    let before = std::fs::read(world.installed()).unwrap();
    let (done, said) = world.try_install(&second, &[], "agent");
    assert!(!done && said.contains("text that is not saved"), "{said}");
    // Not `assert_eq`: it would print the whole program.
    assert!(std::fs::read(world.installed()).unwrap() == before);
    assert_eq!(world.version().await, old);
    assert_eq!(world.window_log(), "");

    // Somebody else's service is not ended, not even with force.
    let (done, said) = world.try_install(&second, &["--force"], "other");
    assert!(done && said.contains("left alone"), "{said}");
    assert_eq!(world.version().await, old);

    world.say_unsaved("no").await;
    let (done, said) = world.try_install(&second, &[], "agent");
    assert!(done && said.contains("It runs."), "{said}");
    assert_eq!(world.version().await, Some(later()));
    // The old one has ended by itself.
    let service = world.service.as_mut().unwrap();
    assert!(service.wait().unwrap().success());
    // The second installation had left the old version running under another
    // name, and that must not have been in the way of the third.
    let places = std::fs::read_dir(world.installed().parent().unwrap()).unwrap();
    let names = places.map(|place| place.unwrap().file_name().into_string().unwrap());
    let left: Vec<String> = names.filter(|name| name.contains(".old")).collect();
    assert!(left.is_empty(), "{left:?}");
    if cfg!(unix) {
        world
            .wait("the window", async || {
                world.window_log().contains("--link=")
            })
            .await;
    }

    // Typed after the last look, and lost on purpose.
    world.say_unsaved("yes").await;
    let (done, said) = world.try_install(&first, &["--force"], "agent");
    assert!(done, "{said}");
    assert_eq!(world.version().await, old);

    // The same when it is removed, and by the program that is removed.
    world.say_unsaved("yes").await;
    let (done, said) = world.try_uninstall(&[]);
    assert!(!done && said.contains("text that is not saved"), "{said}");
    assert!(world.installed().exists());
    world.say_unsaved("no").await;
    let settings = world.at("agent/agents/claude/settings.json");
    std::fs::create_dir_all(settings.parent().unwrap()).unwrap();
    std::fs::write(&settings, hooked()).unwrap();
    let window = if cfg!(windows) {
        world.installed().with_file_name("window")
    } else {
        world.at("home/.local/lib/owo-git-agent")
    };
    if cfg!(windows) {
        // Something in there is in use, so it stays, and all of it.
        let files = || {
            let files = std::fs::read_dir(&window).unwrap();
            files.map(|file| file.unwrap().path()).collect::<Vec<_>>()
        };
        let before = files();
        let used = std::fs::File::open(&before[0]).unwrap();
        let (done, said) = world.try_uninstall(&[]);
        assert!(!done && said.contains("Is a window still open"), "{said}");
        assert_eq!(files(), before);
        assert_eq!(std::fs::read_to_string(&settings).unwrap(), hooked());
        assert!(world.installed().exists());
        drop(used);
    }
    let (done, said) = world.try_uninstall(&[]);
    assert!(done, "{said}");
    assert_eq!(world.version().await, None);
    assert!(!world.installed().exists());
    assert!(!window.exists());
    // Nothing else of the user is touched.
    let left = std::fs::read_to_string(&settings).unwrap();
    assert_eq!(left, "{\n  \"model\": \"opus\"\n}\n");
    if cfg!(windows) {
        assert!(!world.installed().parent().unwrap().exists());
    }
}

/// Settings of Claude Code with the hook of a program that is gone.
fn hooked() -> String {
    let line = r#"/bin/sh -c '{ test -x "$0" && "$0" agent-step claude || cat; } >/dev/null 2>&1; exit 0' '/x'"#;
    let hook = json!([{ "hooks": [{ "type": "command", "command": line }] }]);
    let settings = json!({ "model": "opus", "hooks": { "Stop": hook } });
    format!("{settings:#}\n")
}

/// The settings cannot be copied to a safe place, for example because the disk
/// is full. Then nothing is touched, and the old version goes on.
#[cfg(target_os = "linux")]
#[tokio::test]
async fn no_update_without_a_copy_of_the_settings() {
    use owo_git_domain::release::own;
    use std::os::unix::fs::PermissionsExt;

    let mut world = World::new();
    let program = built(world.folder.path());
    let first = world.download("first", &program);
    world.install(&first);
    world.release(&made_later(&program));
    world.start().await;
    let mut settings = world.call("GET", "/settings", Value::Null, true).await;
    settings["fetch_minutes"] = json!(60);
    world.call("PUT", "/settings", settings, true).await;
    let kept = std::fs::read(world.at("agent/settings.json")).unwrap();
    let closed = world.at("agent/closed.json");
    std::fs::write(&closed, "{}").unwrap();
    std::fs::set_permissions(&closed, std::fs::Permissions::from_mode(0o000)).unwrap();
    if std::fs::read(&closed).is_ok() {
        // An administrator can read everything, so nothing would fail.
        return;
    }

    world.call("POST", "/update/check", json!({}), true).await;
    world.call("POST", "/update/install", json!({}), true).await;
    world
        .wait("the old version again", async || {
            world.state(true).await["result"]["version"] == later()
        })
        .await;
    assert_eq!(world.state(true).await["result"]["succeeded"], false);
    assert_eq!(world.version().await.unwrap(), own());
    let now = std::fs::read(world.at("agent/settings.json")).unwrap();
    assert_eq!(now, kept);
    // Not `assert_eq`: it would print the whole program.
    assert!(std::fs::read(world.installed()).unwrap() == program);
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
