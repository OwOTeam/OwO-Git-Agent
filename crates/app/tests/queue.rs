//! Several real programs in one line, some of them ended by force.
//!
//! The commands that wait are this test program itself (`acts`), because no
//! other one behaves the same on all systems.
#![allow(clippy::unwrap_used)]

mod line;

use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Output, Stdio};
use std::time::Duration;

use line::{World, code, one_by_one, text};

/// Not a test, but what the others put into the line.
#[test]
#[ignore = "only started by the other tests"]
fn acts() {
    line::act_out();
}

#[test]
fn a_command_behaves_as_without_the_line() {
    let world = World::new();
    let run = |mut command: Command| -> Output {
        command.stdin(Stdio::piped());
        command.stdout(Stdio::piped()).stderr(Stdio::piped());
        let mut child = command.spawn().unwrap();
        child.stdin.take().unwrap().write_all(b"a\r\n\xff").unwrap();
        child.wait_with_output().unwrap()
    };
    let mut direct = Command::new("git");
    direct.args(["hash-object", "--stdin"]);
    let queued = run(world.queue(&["--", "git", "hash-object", "--stdin"]));
    assert_eq!(queued, run(direct));

    let mut fails = world.act("fails", &[], Some(1));
    assert_eq!(code(fails.env("ACT_CODES", "3").spawn().unwrap()), 3);
    let missing = run(world.queue(&["--", "no-such-program-here"]));
    assert_eq!(missing.status.code(), Some(127));
    assert_eq!(world.list(), "Nothing runs and nothing waits.\n");
}

#[test]
fn many_at_once_run_one_after_the_other() {
    let world = World::new();
    let names = ["a", "b", "c", "d", "e"];
    let start = |name: &&str| world.act(name, &[], Some(60)).spawn().unwrap();
    let children: Vec<Child> = names.iter().map(start).collect();
    for child in children {
        assert_eq!(code(child), 0);
    }
    let acts = world.acted();
    assert_eq!(acts.len(), 10, "{acts:?}");
    assert!(one_by_one(&acts), "{acts:?}");
}

#[test]
fn the_important_one_is_first_and_everybody_hears_how_long() {
    let world = World::new();
    let first = world.hold("first");
    let normal = world.line_up("normal", &[]);
    let blocking = world.line_up("blocking", &["--importance", "blocking"]);
    let list = world.list();
    let at = |name: &str| list.find(&format!("--ignored {name}")).unwrap();
    assert!(at("first") < at("blocking") && at("blocking") < at("normal"));
    assert!(list.contains("waits for 2 others"), "{list}");
    world.may_end("first");
    assert_eq!(code(first), 0);
    assert_eq!(code(blocking), 0);
    let output = normal.wait_with_output().unwrap();
    let said = text(&output.stderr);
    assert!(said.contains("waiting for 1 other, about 10 min"), "{said}");
    assert!(said.contains("starting after"), "{said}");
    let acts = world.acted();
    assert!(one_by_one(&acts), "{acts:?}");
    assert_eq!(
        (&*acts[2], &*acts[4]),
        ("start blocking", "start normal"),
        "{acts:?}"
    );
}

#[test]
fn nobody_waits_for_a_program_that_was_ended_by_force() {
    let world = World::new();
    let mut first = world.hold("first");
    let mut dead = world.line_up("dead", &["--importance", "blocking"]);
    let last = world.line_up("last", &[]);
    dead.kill().unwrap();
    dead.wait().unwrap();
    world.wait("the dead one is still there", || !world.waits("dead"));

    // Now the one that runs. Its command does not notice.
    first.kill().unwrap();
    first.wait().unwrap();
    if cfg!(unix) {
        std::thread::sleep(Duration::from_millis(1500));
        assert_eq!(world.acted(), ["start first"]);
    }
    world.may_end("first");
    assert_eq!(code(last), 0);
    let acts = world.acted();
    assert!(!acts.contains(&"start dead".to_owned()), "{acts:?}");
    assert!(cfg!(windows) || one_by_one(&acts), "{acts:?}");
    assert_eq!(world.list(), "Nothing runs and nothing waits.\n");
}

#[test]
fn takes_out_what_belongs_to_this_folder() {
    let world = World::new();
    let first = world.hold("first");
    let waiting = world.line_up("waiting", &[]);
    let elsewhere = tempfile::tempdir().unwrap();
    let refused = world
        .queue(&["cancel", "1"])
        .current_dir(elsewhere.path())
        .output()
        .unwrap();
    assert!(!refused.status.success());
    let said = text(&refused.stderr);
    assert!(said.contains("queue_not_yours"), "{said}");

    // Without a number, only what waits.
    let done = world.queue(&["cancel"]).output().unwrap();
    assert_eq!(text(&done.stdout), "1 taken out of the queue.\n");
    assert_eq!(code(waiting), 125);
    assert_eq!(world.acted(), ["start first"]);
    assert!(world.queue(&["cancel", "1"]).status().unwrap().success());
    assert_eq!(code(first), 125);
    // Its command was really ended: it could not write the last line.
    world.may_end("first");
    std::thread::sleep(Duration::from_millis(300));
    assert_eq!(world.acted(), ["start first"]);
}

#[test]
fn a_command_that_hangs_does_not_stop_the_others() {
    let world = World::new();
    let hangs = world
        .act("hangs", &["--limit", "0.02"], None)
        .spawn()
        .unwrap();
    let output = hangs.wait_with_output().unwrap();
    assert_eq!(output.status.code(), Some(124));
    let said = text(&output.stderr);
    assert!(said.contains("took longer than 1 s"), "{said}");
    assert_eq!(code(world.act("next", &[], Some(1)).spawn().unwrap()), 0);
}

#[test]
fn a_command_in_the_line_does_not_wait_for_itself() {
    let world = World::new();
    let program = env!("CARGO_BIN_EXE_owo-git-agent");
    let args = ["--", program, "queue", "--", "git", "--version"];
    let output = world.queue(&args).output().unwrap();
    assert!(text(&output.stdout).starts_with("git version"));
    assert!(text(&output.stderr).contains("already has its turn"));
}

#[test]
fn runs_without_the_line_if_there_can_be_none() {
    let world = World::new();
    std::fs::write(world.home.path().join("queue"), "in the way").unwrap();
    let output = world.queue(&["--", "git", "--version"]).output().unwrap();
    assert!(output.status.success());
    assert!(text(&output.stdout).starts_with("git version"));
    let said = text(&output.stderr);
    assert!(said.contains("running without the queue"), "{said}");
}

/// Otherwise every agent would say so of its own work.
#[test]
fn nobody_can_call_his_own_work_the_most_important() {
    let world = World::new();
    let mut command = world.act("asked", &["--importance", "asked"], Some(1));
    let output = command.output().unwrap();
    assert_eq!(output.status.code(), Some(2));
    assert!(text(&output.stderr).contains("possible values: blocking"));
    assert!(world.acted().is_empty());
}

/// Two hours are too long for a test, so somebody else says that they are over.
#[test]
fn whoever_runs_for_very_long_lets_the_others_start_and_goes_on() {
    let world = World::new();
    let long = world.hold("long");
    let file = world.home.path().join("queue/queue.json");
    let read =
        || -> serde_json::Value { serde_json::from_slice(&std::fs::read(&file).unwrap()).unwrap() };
    // Right after the start the program writes down which process it is, and
    // would take back what is said here in the same moment. On Windows
    // nobody can say which one it is, so nothing is written there.
    let is_noted = || cfg!(windows) || read()["content"]["tickets"][0]["process"].is_object();
    world.wait("the process is not written down", is_noted);
    let mut line = read();
    line["content"]["tickets"][0]["gave_way"] = true.into();
    let changed = file.with_extension("new");
    std::fs::write(&changed, line.to_string()).unwrap();
    std::fs::rename(&changed, &file).unwrap();

    assert_eq!(code(world.act("next", &[], Some(1)).spawn().unwrap()), 0);
    let list = world.list();
    assert!(list.contains("no longer wait for it"), "{list}");
    std::thread::sleep(Duration::from_millis(1100));
    world.may_end("long");
    let output = long.wait_with_output().unwrap();
    assert_eq!(output.status.code(), Some(0));
    let said = text(&output.stderr);
    assert_eq!(
        said.matches("running for 2 h 0 min now").count(),
        1,
        "{said}"
    );
    let acts = ["start long", "start next", "end next", "end long"];
    assert_eq!(world.acted(), acts);
}

#[test]
fn keeps_no_secret() {
    let world = World::new();
    let words = ["--", "git", "version", "--token", "hunter2", "--build"];
    world.queue(&words).output().unwrap();
    let first = world.hold("first");
    let mut files = Vec::new();
    collect(&world.home.path().join("queue"), &mut files);
    // The line, its key, the lock, the one that runs, and what has run.
    assert!(files.len() >= 5, "{files:?}");
    for file in &files {
        let content = text(&std::fs::read(file).unwrap_or_default());
        assert!(!content.contains("hunter2"), "{}", file.display());
        let runs = file.extension().is_some_and(|ending| ending == "jsonl");
        assert!(!runs || !content.contains("git"), "{content}");
    }
    world.may_end("first");
    assert_eq!(code(first), 0);
}

#[test]
fn learns_how_long_a_command_takes() {
    let world = World::new();
    let first = world.hold("same");
    assert!(!world.list().contains("of about"), "{}", world.list());
    std::thread::sleep(Duration::from_millis(1100));
    world.may_end("same");
    assert_eq!(code(first), 0);
    std::fs::remove_file(world.home.path().join("same.end")).unwrap();
    let again = world.act("same", &[], None).spawn().unwrap();
    world.wait("it does not run", || world.acted().len() == 3);
    let list = world.list();
    assert!(list.contains(" of about "), "{list}");
    assert!(!list.contains(" min"), "{list}");
    world.may_end("same");
    assert_eq!(code(again), 0);
}

fn collect(folder: &Path, files: &mut Vec<PathBuf>) {
    for entry in std::fs::read_dir(folder).unwrap() {
        let path = entry.unwrap().path();
        if path.is_dir() {
            collect(&path, files);
        } else {
            files.push(path);
        }
    }
}

#[cfg(unix)]
mod signals {
    use super::*;

    fn tell(child: &Child, signal: &str) {
        let mut command = Command::new("kill");
        command.args([signal, &child.id().to_string()]);
        assert!(command.status().unwrap().success());
    }

    #[test]
    fn a_request_to_end_reaches_the_command() {
        let world = World::new();
        let first = world.hold("first");
        let waiting = world.line_up("waiting", &[]);
        // Ctrl+C is in `queue_ends`: a shell switches it off for whatever it
        // starts in the background, and these tests can be started that way.
        tell(&waiting, "-TERM");
        assert_eq!(code(waiting), 143);
        tell(&first, "-TERM");
        assert_eq!(code(first), 143);
        world.may_end("first");
        std::thread::sleep(Duration::from_millis(300));
        assert_eq!(world.acted(), ["start first"]);
        assert_eq!(world.list(), "Nothing runs and nothing waits.\n");
    }

    /// Every line counts from 1, and at a terminal all are in one group.
    #[test]
    fn a_command_of_another_line_is_somebody_else() {
        let (one, other) = (World::new(), World::new());
        let first = one.hold("first");
        let same_number = other.hold("same-number");
        assert!(one.queue(&["cancel", "1"]).status().unwrap().success());
        assert_eq!(code(first), 125);

        // Having a turn in one line does not count in the other.
        let home = format!("OWO_GIT_AGENT_HOME={}", other.home.path().display());
        let program = env!("CARGO_BIN_EXE_owo-git-agent");
        let outer = ["--space", "0", "--", "env", &home, program];
        let inner = ["queue", "--space", "0", "--", "git", "--version"];
        let mut command = one.queue(&[outer, inner].concat());
        command.stdout(Stdio::piped()).stderr(Stdio::piped());
        let waits = command.spawn().unwrap();
        other.wait("it does not wait", || {
            other.list().contains("git --version")
        });
        other.may_end("same-number");
        assert_eq!(code(same_number), 0);
        let output = waits.wait_with_output().unwrap();
        let said = text(&output.stderr);
        assert!(!said.contains("already has its turn"), "{said}");
        assert!(text(&output.stdout).starts_with("git version"));
    }

    /// As `nohup` does it.
    #[test]
    fn goes_on_after_the_terminal_if_it_was_told_to() {
        let world = World::new();
        let inner = world.act("kept", &[], None);
        let mut command = Command::new("sh");
        command.args(["-c", "trap '' HUP; exec \"$0\" \"$@\""]);
        command.arg(inner.get_program()).args(inner.get_args());
        command.current_dir(world.folder.path());
        for (name, value) in inner.get_envs() {
            match value {
                Some(value) => command.env(name, value),
                None => command.env_remove(name),
            };
        }
        let child = command.stdout(Stdio::null()).spawn().unwrap();
        world.wait("it does not run", || !world.acted().is_empty());
        tell(&child, "-HUP");
        std::thread::sleep(Duration::from_millis(300));
        world.may_end("kept");
        assert_eq!(code(child), 0);
        assert_eq!(world.acted(), ["start kept", "end kept"]);
    }
}
