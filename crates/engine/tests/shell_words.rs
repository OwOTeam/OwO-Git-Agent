//! Compares how lines are read here with what a real shell makes of them.
#![cfg(unix)]
#![allow(clippy::unwrap_used)]

use std::os::unix::fs::PermissionsExt;
use std::process::Command;

use owo_git_domain::git_command::only_git;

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

    let mut dice = Dice(20_261_224);
    let mut compared = 0;
    for _ in 0..400_000 {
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
        if compared == 1_500 {
            break;
        }
    }
    assert!(compared > 500, "only {compared}");
}
