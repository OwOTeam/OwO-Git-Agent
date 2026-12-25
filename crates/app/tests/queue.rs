//! Several real programs in one line, some of them ended by force.
//!
//! The commands that wait are this test program itself (`acts`), because no
//! other one behaves the same on all systems.
#![allow(clippy::unwrap_used)]

mod line;

use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Output, Stdio};
use std::time::{Duration, Instant};

use line::{World, code, one_by_one, text};

/// Not a test, but what the others put into the line.
#[test]
#[ignore = "only started by the other tests"]
fn acts() {
    let Some(log) = std::env::var_os("ACT_LOG").map(PathBuf::from) else {
        return;
    };
    let name = std::env::var("ACT_NAME").unwrap();
    let write = |what: &str| {
        let mut options = std::fs::OpenOptions::new();
        let mut file = options.create(true).append(true).open(&log).unwrap();
        file.write_all(format!("{what} {name}\n").as_bytes())
            .unwrap();
    };
    write("start");
    let length = std::env::var("ACT_FOR").ok();
    let length = length.map(|length| Duration::from_millis(length.parse().unwrap()));
    let end = log.with_file_name(format!("{name}.end"));
    let begun = Instant::now();
    let limit = length.unwrap_or(Duration::from_secs(90));
    while begun.elapsed() < limit && (length.is_some() || !end.exists()) {
        std::thread::sleep(Duration::from_millis(10));
    }
    write("end");
    let code = std::env::var("ACT_CODE").map_or(0, |code| code.parse().unwrap());
    std::process::exit(code);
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
    assert_eq!(code(fails.env("ACT_CODE", "3").spawn().unwrap()), 3);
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
    let asked = world.line_up("asked", &["--importance", "asked"]);
    let list = world.list();
    let at = |name: &str| list.find(&format!("--nocapture {name}")).unwrap();
    assert!(at("first") < at("asked") && at("asked") < at("normal"));
    assert!(list.contains("waits for 2 others"), "{list}");
    world.may_end("first");
    assert_eq!(code(first), 0);
    assert_eq!(code(asked), 0);
    let output = normal.wait_with_output().unwrap();
    let said = text(&output.stderr);
    assert!(said.contains("waiting for 1 other, about 10 min"), "{said}");
    assert!(said.contains("starting after"), "{said}");
    let acts = world.acted();
    assert!(one_by_one(&acts), "{acts:?}");
    assert_eq!(
        (&*acts[2], &*acts[4]),
        ("start asked", "start normal"),
        "{acts:?}"
    );
}

#[test]
fn nobody_waits_for_a_program_that_was_ended_by_force() {
    let world = World::new();
    let mut first = world.hold("first");
    let mut dead = world.line_up("dead", &["--importance", "asked"]);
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

#[test]
fn a_newer_commit_takes_the_place_of_the_same_command() {
    let world = World::new();
    let commit = || {
        let mut command = Command::new("git");
        command.args(["-c", "user.name=a", "-c", "user.email=a@example.com"]);
        command.args(["-c", "commit.gpgsign=false", "commit", "-q"]);
        command.args(["--allow-empty", "-m", "x", "--date"]);
        command.arg(format!("{} +0000", world.acted().len() + 1_700_000_000));
        let done = command.current_dir(world.folder.path()).status().unwrap();
        assert!(done.success());
    };
    let git = Command::new("git")
        .args(["init", "-q"])
        .current_dir(world.folder.path())
        .status();
    assert!(git.unwrap().success());
    commit();
    let first = world.hold("first");
    let old = world.line_up("same", &[]);
    commit();
    let new = world.act("same", &[], Some(20)).spawn().unwrap();
    let output = old.wait_with_output().unwrap();
    assert_eq!(output.status.code(), Some(125));
    let said = text(&output.stderr);
    assert!(said.contains("for a newer commit"), "{said}");
    world.may_end("first");
    assert_eq!((code(first), code(new)), (0, 0));
    let started = world.acted();
    let same = started.iter().filter(|act| *act == "start same");
    assert_eq!(same.count(), 1);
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
    assert!(!list.contains("min"), "{list}");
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
        tell(&waiting, "-INT");
        assert_eq!(code(waiting), 130);
        tell(&first, "-TERM");
        assert_eq!(code(first), 143);
        world.may_end("first");
        std::thread::sleep(Duration::from_millis(300));
        assert_eq!(world.acted(), ["start first"]);
        assert_eq!(world.list(), "Nothing runs and nothing waits.\n");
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
