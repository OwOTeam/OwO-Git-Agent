//! Compares how lines are read here with what a real shell makes of them.
#![cfg(unix)]
#![allow(clippy::unwrap_used)]

use std::os::unix::fs::PermissionsExt;
use std::process::Command;

use owo_git_domain::git_command::{Shell, git_in, only_git};

/// Everything that means something to a shell, and a little text around it.
const PIECES: [&str; 40] = [
    "git ",
    "git ",
    "git ",
    "commit",
    "-m",
    "-C",
    "a",
    "b",
    " ",
    " ",
    " ",
    " ",
    "'",
    "'",
    "'",
    "\"",
    "\"",
    "\"",
    ";",
    "touch EVIL",
    "$",
    "\\",
    "&",
    "|",
    "\n",
    "\t",
    "=",
    "~",
    "*",
    "{a,b}",
    "#",
    "!",
    "(",
    ")",
    "`",
    ">",
    "bash -c ",
    "x=1 ",
    "--no-pager",
    "^",
];

/// The same numbers every time, so that a failure can be repeated.
struct Dice(u64);

/// `ROUNDS` and `SEED` compare more lines, and other ones.
fn game(seed: u64) -> (usize, Dice) {
    let read = |name: &str| std::env::var(name).ok().map(|text| text.parse().unwrap());
    let rounds = read("ROUNDS").unwrap_or(1_500);
    (rounds as usize, Dice(read("SEED").unwrap_or(seed)))
}

impl Dice {
    fn roll(&mut self, sides: usize) -> usize {
        self.0 = self
            .0
            .wrapping_mul(6_364_136_223_846_793_005)
            .wrapping_add(1);
        ((self.0 >> 33) as usize) % sides
    }
}

#[test]
fn a_shell_reads_the_same_words() {
    let folder = tempfile::tempdir().unwrap();
    let programs = folder.path().join("bin");
    std::fs::create_dir(&programs).unwrap();
    // In place of Git: says what it was given. Nothing else can be found.
    let git = programs.join("git");
    std::fs::write(&git, "#!/bin/sh\nprintf '%s\\0' \"$@\"\n").unwrap();
    std::fs::set_permissions(&git, std::fs::Permissions::from_mode(0o755)).unwrap();
    std::os::unix::fs::symlink("/bin/bash", programs.join("bash")).unwrap();
    let work = folder.path().join("work");
    std::fs::create_dir(&work).unwrap();

    let (rounds, mut dice) = game(20_261_224);
    let mut compared = 0;
    for _ in 0..rounds * 270 {
        let length = 2 + dice.roll(9);
        let mut line: String = (0..length)
            .map(|_| PIECES[dice.roll(PIECES.len())])
            .collect();
        if dice.roll(3) == 0 {
            line = format!("bash -c '{line}'");
        } else if dice.roll(2) == 0 {
            line.insert_str(0, "git ");
        }
        let Some(words) = only_git(&line) else {
            continue;
        };
        // Plain lines are the most frequent ones, and say the least.
        if !line.contains(['\'', '"']) && dice.roll(20) != 0 {
            continue;
        }
        let output = Command::new("/bin/bash")
            .args(["-c", &line])
            .current_dir(&work)
            .env_clear()
            .env("PATH", &programs)
            .output()
            .unwrap();
        let expected: String = words.iter().map(|word| format!("{word}\0")).collect();
        assert_eq!(
            String::from_utf8_lossy(&output.stdout),
            expected,
            "{line:?}"
        );
        assert_eq!(std::fs::read_dir(&work).unwrap().count(), 0, "{line:?}");
        compared += 1;
        if compared == rounds {
            break;
        }
    }
    assert!(compared > rounds / 3, "only {compared}");
}

/// What agents write around their commands.
const LINES: [&str; 54] = [
    "git ",
    "git ",
    "git ",
    "git ",
    "commit",
    "-m",
    "a",
    "b",
    " ",
    " ",
    " ",
    " ",
    " ",
    "'",
    "'",
    "\"",
    "\"",
    ";",
    "; ",
    " && ",
    " && ",
    "touch EVIL",
    "$",
    "\\",
    "|",
    "\n",
    "\n",
    "\t",
    "=",
    "~",
    "*",
    "#",
    "!",
    "(",
    ")",
    "`",
    ">",
    "<",
    "<<E\n",
    "\nE\n",
    "<<'E'\n",
    "\"$(cat <<'E'\n",
    "\nE\n)\"",
    "\"$(cat <<E\n",
    "bash -c ",
    "x=1 ",
    "é",
    "2>&1",
    " >/dev/null",
    "cd . && ",
    "{ ",
    "; }",
    "$(",
    "true",
];

const NOT_OPEN: &str = ": Bad file descriptor\n";

/// Whether only found commands ran, whole and in their order. Some can be missing.
fn is_part_of(ran: &str, expected: &str) -> bool {
    let mut found = expected.split_inclusive('\u{1}');
    let mut ran = ran.split_inclusive('\u{1}');
    ran.all(|command| found.any(|known| known == command))
}

/// The hook says "yes" to the agent for a line in which nothing else was found.
/// So a shell must run exactly these commands, and nothing beside them.
#[test]
fn a_shell_runs_nothing_but_the_commands_that_were_found() {
    let folder = tempfile::tempdir().unwrap();
    let (programs, note) = (folder.path().join("bin"), folder.path().join("note"));
    std::fs::create_dir(&programs).unwrap();
    let git = programs.join("git");
    // Written to a file, because a line can send the output somewhere else.
    let script =
        "#!/bin/bash\n[ $# = 0 ] || printf '%s\\0' \"$@\" >>\"$NOTE\"\nprintf '\\1' >>\"$NOTE\"\n";
    std::fs::write(&git, script).unwrap();
    std::fs::set_permissions(&git, std::fs::Permissions::from_mode(0o755)).unwrap();
    std::os::unix::fs::symlink("/bin/bash", programs.join("bash")).unwrap();
    std::os::unix::fs::symlink("/bin/cat", programs.join("cat")).unwrap();

    let (rounds, mut dice) = game(20_261_226);
    let mut compared = 0;
    for _ in 0..rounds * 1_340 {
        let length = 2 + dice.roll(12);
        let mut line: String = (0..length).map(|_| LINES[dice.roll(LINES.len())]).collect();
        if dice.roll(2) == 0 {
            line.insert_str(0, "git ");
        }
        let found = git_in(&line, Shell::Posix);
        let is_certain = found.commands.iter().all(|command| command.certain);
        if found.commands.is_empty() || !found.alone || !is_certain {
            continue;
        }
        // Plain lines are the most frequent ones, and say the least.
        if !line.contains(['\'', '"', '\\', '<', '\n']) && dice.roll(30) != 0 {
            continue;
        }
        let work = folder.path().join(format!("work-{compared}"));
        std::fs::create_dir(&work).unwrap();
        let _ = std::fs::remove_file(&note);
        let output = Command::new("/bin/bash")
            .args(["-c", &line])
            .current_dir(&work)
            .env_clear()
            .env("PATH", &programs)
            .env("NOTE", &note)
            .stdin(std::process::Stdio::null())
            .output()
            .unwrap();
        let ran = std::fs::read_to_string(&note).unwrap_or_default();
        let expected: String = found
            .commands
            .iter()
            .map(|command| {
                let words = command.args.iter().map(|word| format!("{word}\0"));
                words.collect::<String>() + "\u{1}"
            })
            .collect();
        // A line that the shell refuses runs only its beginning, or nothing.
        let is_whole = output.status.success();
        let is_right = ran == expected || (!is_whole && expected.starts_with(&ran));
        // `2>&12` makes the shell leave out one command, and go on with the next.
        let said = String::from_utf8_lossy(&output.stderr);
        let is_right = is_right || (said.contains(NOT_OPEN) && is_part_of(&ran, &expected));
        assert!(is_right, "{line:?}\n{expected:?}\n{ran:?}\n{said}");
        assert_eq!(std::fs::read_dir(&work).unwrap().count(), 0, "{line:?}");
        compared += 1;
        if compared == rounds {
            break;
        }
    }
    assert!(compared > rounds / 3, "only {compared}");
}
