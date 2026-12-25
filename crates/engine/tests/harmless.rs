//! Runs what is taken for harmless with the real Git, on random commands.
#![cfg(unix)]
#![allow(clippy::unwrap_used)]

use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

use owo_git_domain::git_command::{Effect, effect};
use owo_git_domain::trial;
use owo_git_engine::git::{Git, Reach};

const NAMES: &str = "add am apply apply apply archive bisect branch branch bundle checkout cherry-pick \
    clean clean commit config config diff fetch fetch format-patch gc grep interpret- \
    trailers log ls-remote merge merge-file mv notes push push push read-tree rebase \
    reflog remote reset restore revert rm show stash switch symbolic-ref tag tag";
const WORDS: [&str; 94] = [
    "trap",
    "link",
    ".git/config",
    "--edi",
    "--del",
    "--uns",
    "--for",
    "--mov",
    "--rep",
    "--open=evil",
    "--out=out",
    "-n",
    "-n",
    "--dry-run",
    "--dry-run",
    "--no-dry-run",
    "--help",
    "-h",
    "-l",
    "--list",
    "-a",
    "-r",
    "-d",
    "-D",
    "-f",
    "-m",
    "-m",
    "-M",
    "-c",
    "-b",
    "-u",
    "-q",
    "-v",
    "-x",
    "-e",
    "-o",
    "-p",
    "-s",
    "-t",
    "-X",
    "--",
    "--all",
    "--force",
    "--delete",
    "--tags",
    "--prune",
    "--get",
    "--unset",
    "--add",
    "--edit",
    "--check",
    "--stat",
    "--apply",
    "--output",
    "--output=out",
    "--hard",
    "--stdout",
    "--summary",
    "--numstat",
    "--in-place",
    "--trailer=x:y",
    "--build-fake-ancestor=out",
    "p.patch",
    "--cached",
    "--staged",
    "--onto",
    "--exec",
    "-nd",
    "-fd",
    "-am",
    "--depth=1",
    "--upload-pack=evil",
    "--receive-pack=evil",
    "--exec=evil",
    "-xevil",
    "-Oevil",
    "-sevil",
    "--strategy=evil",
    "origin",
    "origin",
    "main",
    "main",
    "topic",
    "new",
    "HEAD",
    "HEAD~1",
    "a.txt",
    "a.txt",
    ".",
    "evil",
    "user.name",
    "x",
    "list",
    "show",
];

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

/// `trap` holds settings that start a program. Words by chance would hardly
/// ever put it where Git reads them.
const FROM: &str = "trap trap a.txt dir link";
const TO: &str = ".git/config ./.git/config dir/../.git/config .GIT/config link/config .git/hooks/x \
    .git link/ dir new";

fn one_of(dice: &mut Dice, words: &str) -> String {
    let words: Vec<&str> = words.split_whitespace().collect();
    words[dice.roll(words.len())].to_owned()
}

fn a_move(dice: &mut Dice) -> Vec<String> {
    let how = one_of(dice, "-f --force -fk -v --");
    vec![how, one_of(dice, FROM), one_of(dice, TO)]
}

/// A name and up to four words. Git also takes options that are cut short, and
/// `--no-` in front of most of them.
fn command(dice: &mut Dice) -> (&'static str, Vec<String>) {
    if dice.roll(6) == 0 {
        return ("mv", a_move(dice));
    }
    let names: Vec<&str> = NAMES.split_whitespace().collect();
    let name = names[dice.roll(names.len())];
    let count = 1 + dice.roll(4);
    let mut word = || {
        let word = WORDS[dice.roll(WORDS.len())];
        match (word.strip_prefix("--"), dice.roll(8)) {
            (Some(option), 0) if !option.is_empty() => format!("--no-{option}"),
            (Some(option), 1) if option.len() > 3 && !option.contains('=') => {
                format!("--{}", &option[..3 + dice.roll(option.len() - 3)])
            }
            _ => word.to_owned(),
        }
    };
    let rest = (0..count).map(|_| word()).collect();
    (name, rest)
}

struct Place {
    folder: tempfile::TempDir,
}

impl Place {
    fn new() -> Self {
        let place = Place {
            folder: tempfile::tempdir().unwrap(),
        };
        let programs = place.path("bin");
        std::fs::create_dir(&programs).unwrap();
        // Whatever starts one of these leaves a trace.
        for name in ["evil", "git-merge-evil", "vi", "editor"] {
            let program = programs.join(name);
            let text = format!("#!/bin/sh\ntouch '{}'\n", place.path("trace").display());
            std::fs::write(&program, text).unwrap();
            std::fs::set_permissions(&program, std::fs::Permissions::from_mode(0o755)).unwrap();
        }
        place.build();
        place
    }

    fn path(&self, name: &str) -> PathBuf {
        self.folder.path().join(name)
    }

    /// Three commits, two branches, a remote that is behind, and open changes.
    fn build(&self) {
        for name in ["repo", "remote.git", "trace"] {
            let path = self.path(name);
            let _ = std::fs::remove_dir_all(&path).or_else(|_| std::fs::remove_file(&path));
        }
        let repo = self.path("repo");
        std::fs::create_dir(&repo).unwrap();
        let git = |words: &str| {
            let words: Vec<&str> = words.split(' ').collect();
            assert!(self.git(&words).0, "{words:?}");
        };
        git("init -q -b main");
        git("init -q --bare ../remote.git");
        for text in ["1", "2", "3"] {
            std::fs::write(repo.join("a.txt"), text).unwrap();
            git("add a.txt");
            git("commit -q -m step");
            if text == "2" {
                git("remote add origin ../remote.git");
                git("push -q -u origin main");
                git("branch topic");
                git("tag v1");
            }
        }
        let trap = std::fs::read_to_string(repo.join(".git/config")).unwrap();
        let trap = trap.replace("[core]\n", "[core]\n\tfsmonitor = evil\n");
        assert!(trap.contains("evil"));
        std::fs::write(repo.join("trap"), trap).unwrap();
        std::fs::create_dir(repo.join("dir")).unwrap();
        std::fs::write(repo.join("dir/b.txt"), "b").unwrap();
        std::os::unix::fs::symlink(".git", repo.join("link")).unwrap();
        git("add trap dir link");
        git("commit -q -m more");
        std::fs::write(repo.join("a.txt"), "open").unwrap();
        std::fs::write(repo.join("untracked"), "x").unwrap();
        let patch = "--- /dev/null\n+++ b/z.txt\n@@ -0,0 +1 @@\n+z\n";
        std::fs::write(repo.join("p.patch"), patch).unwrap();
    }

    /// `calm`: without an editor, as this program starts Git. Agents start it as
    /// they like.
    fn start(&self, args: &[&str], calm: bool) -> (bool, String) {
        let programs = format!("{}:/usr/bin:/bin", self.path("bin").display());
        let output = Command::new("git")
            .args(args)
            .current_dir(self.path("repo"))
            .env_clear()
            .env("PATH", programs)
            .env("HOME", self.folder.path())
            .env("GIT_CONFIG_NOSYSTEM", "1")
            .env("GIT_TERMINAL_PROMPT", "0")
            .env("GIT_PAGER", "cat")
            .env("GIT_EDITOR", if calm { "true" } else { "editor" })
            .env("GIT_SEQUENCE_EDITOR", if calm { "true" } else { "editor" })
            .env("GIT_OPTIONAL_LOCKS", "0")
            .env("GIT_AUTHOR_NAME", "Ann")
            .env("GIT_AUTHOR_EMAIL", "ann@example.com")
            .env("GIT_COMMITTER_NAME", "Ann")
            .env("GIT_COMMITTER_EMAIL", "ann@example.com")
            .stdin(Stdio::null())
            .output()
            .unwrap();
        let text = String::from_utf8_lossy(&output.stdout).into_owned();
        (output.status.success(), text)
    }

    fn git(&self, args: &[&str]) -> (bool, String) {
        self.start(args, true)
    }

    /// Everything a user would miss: files, branches, settings, and the remote.
    fn state(&self) -> String {
        let names = |folder: &Path| {
            let entries = std::fs::read_dir(folder).unwrap();
            let mut names: Vec<_> = entries.map(|entry| entry.unwrap().file_name()).collect();
            names.retain(|name| name != "FETCH_HEAD");
            names.sort();
            format!("{names:?}")
        };
        let mut all = names(&self.path("repo")) + &names(&self.path("repo/.git"));
        all += &names(self.folder.path());
        all += &std::fs::read_to_string(self.path("repo/a.txt")).unwrap_or_default();
        for args in [
            &["for-each-ref"] as &[&str],
            &[
                "status",
                "--porcelain=v2",
                "--branch",
                "--untracked-files=all",
            ],
            &["config", "--list"],
            &["stash", "list"],
            &["rev-list", "--all", "--count"],
            &["--git-dir=../remote.git", "for-each-ref"],
        ] {
            all += &self.git(args).1;
        }
        all
    }
}

/// `ROUNDS` and `SEED` play longer, and other commands.
fn game(rounds: usize) -> (usize, Dice) {
    let read = |name: &str| std::env::var(name).ok().map(|text| text.parse().unwrap());
    let seed = read("SEED").unwrap_or(5);
    (read("ROUNDS").unwrap_or(rounds), Dice(seed as u64))
}

/// What a rehearsal does in its copy. It may change that, but start nothing.
/// Otherwise the next test would find nothing, whatever is wrong.
#[test]
fn the_trap_works() {
    let place = Place::new();
    place.state();
    assert!(!place.path("trace").exists());
    assert!(place.git(&["mv", "-f", "trap", ".git/config"]).0);
    place.state();
    assert!(place.path("trace").exists());
}

#[tokio::test]
async fn what_is_rehearsed_starts_no_program() {
    let (rounds, mut dice) = game(60);
    let place = Place::new();
    let mut before = place.state();
    let mut played = 0;
    while played < rounds {
        let (name, rest) = command(&mut dice);
        if matches!(name, "fetch" | "push") || trial::read(name, &rest).is_none() {
            continue;
        }
        played += 1;
        let mut words = vec![name];
        words.extend(rest.iter().map(String::as_str));
        let repo = place.path("repo");
        let args: Vec<String> = words.iter().map(|word| (*word).to_owned()).collect();
        if Git::new(&repo).reach(&repo, &args).await.unwrap() != Reach::Project {
            continue;
        }
        place.git(&words);
        // Not at once, but as soon as Git runs there again.
        let after = place.state();
        assert!(!place.path("trace").exists(), "{words:?}");
        let outside = std::fs::read_dir(place.folder.path()).unwrap().count();
        assert_eq!(outside, 3, "{words:?}");
        if after != before {
            place.build();
            before = place.state();
        }
    }
}

#[test]
fn what_is_called_harmless_changes_nothing() {
    let (rounds, mut dice) = game(250);
    let place = Place::new();
    let mut before = place.state();
    let (mut looked, mut tried) = (0, 0);
    let mut wrong = Vec::new();
    while looked + tried < rounds {
        let (name, rest) = command(&mut dice);
        let mut args = vec![name.to_owned()];
        args.extend(rest.iter().cloned());
        let contacts = matches!(name, "fetch" | "push");
        if effect(&args) == Effect::Looks {
            looked += 1;
        } else if contacts && trial::read(name, &rest).is_some() {
            // What a rehearsal really runs: ours come last, but before `--`.
            let end = args
                .iter()
                .position(|word| word == "--")
                .unwrap_or(args.len());
            args.insert(end, "--dry-run".to_owned());
            if name == "push" {
                args.insert(end, "--no-verify".to_owned());
            }
            tried += 1;
        } else {
            continue;
        }
        let words: Vec<&str> = args.iter().map(String::as_str).collect();
        place.start(&words, contacts);
        let after = place.state();
        if after != before {
            wrong.push(args.join(" "));
            place.build();
            before = place.state();
        }
    }
    assert!(
        wrong.is_empty(),
        "{} of {looked}+{tried}: {wrong:#?}",
        wrong.len()
    );
    assert!(
        looked > rounds / 5 && tried > rounds / 50,
        "{looked} and {tried}"
    );
}
