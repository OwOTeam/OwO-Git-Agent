//! How a command in the line is ended from outside: Ctrl+C at a real terminal,
//! and signals of other programs.
#![cfg(unix)]
#![allow(clippy::unwrap_used)]

mod line;

use std::io::{Read, Write};
use std::path::Path;
use std::process::Command;
use std::time::Duration;

use line::{World, code, text, write_script};
use portable_pty::{CommandBuilder, PtySize, native_pty_system};

/// Not a test, but what the others put into the line.
#[test]
#[ignore = "only started by the other tests"]
fn acts() {
    line::act_out();
}

/// Types a command at a terminal and presses Ctrl+C once `ready`. Returns the
/// exit code and what was to be seen.
fn interrupted(command: &Command, ready: impl Fn() -> bool) -> (u32, String) {
    let terminal = native_pty_system().openpty(PtySize::default()).unwrap();
    let mut typed = CommandBuilder::new(command.get_program());
    typed.args(command.get_args());
    typed.cwd(command.get_current_dir().unwrap());
    for (name, value) in command.get_envs() {
        match value {
            Some(value) => typed.env(name, value),
            None => typed.env_remove(name),
        }
    }
    let mut child = terminal.slave.spawn_command(typed).unwrap();
    drop(terminal.slave);
    let mut output = terminal.master.try_clone_reader().unwrap();
    let screen = std::thread::spawn(move || {
        let mut seen = Vec::new();
        let _ = output.read_to_end(&mut seen);
        text(&seen)
    });
    while !ready() {
        assert!(child.try_wait().unwrap().is_none(), "it has ended");
        std::thread::sleep(Duration::from_millis(20));
    }
    let mut keyboard = terminal.master.take_writer().unwrap();
    keyboard.write_all(&[3]).unwrap();
    let code = child.wait().unwrap().exit_code();
    drop(keyboard);
    drop(terminal.master);
    (code, screen.join().unwrap())
}

fn commit(folder: &Path) {
    let git = |args: &[&str]| {
        let mut command = Command::new("git");
        command.args(["-c", "user.name=a", "-c", "user.email=a@example.com"]);
        command.args(["-c", "commit.gpgsign=false"]).args(args);
        assert!(command.current_dir(folder).status().unwrap().success());
    };
    git(&["init", "-q"]);
    git(&["commit", "-q", "--allow-empty", "-m", "one"]);
}

/// Git is asked first, and the keys go to it.
#[test]
fn ctrl_c_before_the_start_is_not_lost() {
    let world = World::new();
    commit(world.folder.path());
    let paths = std::env::var_os("PATH").unwrap();
    let mut all = std::env::split_paths(&paths).map(|at| at.join("git"));
    let real = all.find(|git| git.is_file()).unwrap();
    let asked = world.home.path().join("asked");
    let slow = format!(
        "case \" $* \" in *\" status \"*) touch '{}'; sleep 2;; esac\nexec '{}' \"$@\"",
        asked.display(),
        real.display()
    );
    let paths = world.stand_in("git", &slow);
    let mut command = world.act("late", &[], Some(1));
    command.env("PATH", paths);
    let (code, screen) = interrupted(&command, || asked.exists());
    assert_eq!((code, world.acted().len()), (130, 0), "{screen}");
}

/// The command ends at the same moment in which this program hears of it. So
/// this is tried more than once.
#[test]
fn ctrl_c_is_no_reason_to_try_again() {
    for _ in 0..5 {
        let world = World::new();
        let program = world.called("run-tests");
        let command = world.act_as(&program, "check", &[], None);
        let (code, screen) = interrupted(&command, || !world.acted().is_empty());
        assert_eq!((code, world.acted().len()), (130, 1), "{screen}");
        assert!(!screen.contains("Trying"), "{screen}");
    }
}

/// It puts its things in order and says 0, but it has not finished.
#[test]
fn what_was_interrupted_has_not_passed() {
    let world = World::new();
    commit(world.folder.path());
    let program = world.home.path().join("run-tests");
    let script = "echo x >> \"$0.log\"\ntrap 'exit 0' TERM\n\
                  [ -e \"$0.end\" ] && exit 0\nwhile :; do sleep 0.05; done";
    write_script(&program, script);
    let times = || {
        let log = std::fs::read_to_string(program.with_extension("log"));
        log.unwrap_or_default().lines().count()
    };
    let start = || {
        let mut command = world.queue(&["--", program.to_str().unwrap()]);
        command.spawn().unwrap()
    };
    let first = start();
    world.wait("it does not run", || times() == 1);
    std::thread::sleep(Duration::from_millis(100));
    let id = first.id().to_string();
    let sent = Command::new("kill").args(["-TERM", &id]).status().unwrap();
    assert!(sent.success());
    assert_eq!(code(first), 0);
    std::fs::write(program.with_extension("end"), "").unwrap();
    for wanted in [2, 2] {
        assert_eq!((code(start()), times()), (0, wanted));
    }
}

/// All other tests say how much space there has to be.
#[test]
fn runs_with_nothing_said_about_space() {
    let world = World::new();
    let mut command = world.program();
    let output = command
        .args(["queue", "--", "git", "--version"])
        .output()
        .unwrap();
    assert_eq!(output.status.code(), Some(0), "{}", text(&output.stderr));
    assert!(text(&output.stdout).starts_with("git version"));
}
