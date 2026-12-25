//! What kind of work a command is: a test, a build, waiting for something. It
//! comes from the names of the programs. What is not known is "other".

use std::collections::BTreeSet;

use serde::{Deserialize, Serialize};

use super::line::{Line, is_assignment};
use super::programs::{by_file, known};

/// If a line does several things, the first of these names it: that is where
/// the time goes.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Category {
    Test,
    Build,
    Download,
    Service,
    Wait,
    Other,
}
use Category::*;

/// A command can start another one, which can start another one.
const DEPTH: usize = 4;

/// What a command is, and whether it also waits, for example for its turn.
pub fn categorize(command: &str) -> (Category, bool) {
    let mut found = BTreeSet::new();
    look_at(command, DEPTH, &mut found);
    let category = found.first().copied().unwrap_or(Other);
    (category, category != Wait && found.contains(&Wait))
}

fn look_at(line: &str, depth: usize, found: &mut BTreeSet<Category>) {
    if depth == 0 {
        return;
    }
    for words in Line::read(line).commands {
        let words: Vec<&str> = words.iter().map(|word| &word.text[..]).collect();
        look_at_one(&words, depth, found);
    }
}

fn look_at_one(words: &[&str], depth: usize, found: &mut BTreeSet<Category>) {
    let mut words = words;
    while let Some((first, rest)) = words.split_first() {
        let program = name_of(first);
        words = match program {
            _ if is_assignment(first) => rest,
            "until" => {
                found.insert(Wait);
                rest
            }
            "if" | "then" | "else" | "elif" | "do" | "while" | "!" | "{" => rest,
            "sudo" | "doas" | "time" | "nohup" | "exec" | "command" | "setsid" | "stdbuf"
            | "xvfb-run" | "env" | "npx" | "bunx" | "uvx" | "xargs" => options(rest),
            "timeout" | "nice" | "ionice" => numbers(options(rest)),
            "flock" => {
                found.insert(Wait);
                // First the file, and then the command or `-c` with a text.
                let rest = numbers(options(rest)).get(1..).unwrap_or_default();
                if rest.first() == Some(&"-c") {
                    return look_at(rest.get(1).unwrap_or(&""), depth - 1, found);
                }
                rest
            }
            "owo-git-agent" if rest.first() == Some(&"queue") => {
                let Some(at) = rest.iter().position(|word| *word == "--") else {
                    // It only looks at the line.
                    return;
                };
                found.insert(Wait);
                &rest[at + 1..]
            }
            "uv" | "poetry" | "pipenv" | "bundle" | "pnpm" | "yarn" | "npm" | "bun"
                if matches!(rest.first(), Some(&("run" | "exec" | "dlx" | "x")))
                    && runs_programs(program, rest[0]) =>
            {
                options(&rest[1..])
            }
            "bash" | "sh" | "zsh" | "dash" | "ksh" => {
                let is_text = |word: &&&str| word.starts_with('-') && word.ends_with('c');
                if rest.first().filter(is_text).is_some() {
                    return look_at(rest.get(1).unwrap_or(&""), depth - 1, found);
                }
                found.extend(options(rest).first().map(|script| by_file(script)));
                return;
            }
            "python" | "python3" | "node" | "ruby" | "perl" | "tsx" | "ts-node" | "pwsh" => {
                match rest.first() {
                    Some(&"-m") => &rest[1..],
                    // The program itself, and not the name of one.
                    Some(&("-c" | "-e")) => return,
                    _ => return look_at_script(options(rest), depth, found),
                }
            }
            _ => {
                let category = known(program, rest);
                if category == Other {
                    return look_at_script(words, depth, found);
                }
                found.insert(category);
                return;
            }
        };
    }
}

/// `npm run` starts a script by its name, but `poetry run` any program.
fn runs_programs(program: &str, verb: &str) -> bool {
    verb != "run" || matches!(program, "uv" | "poetry" | "pipenv")
}

/// A script says what it does by its name. Some start what follows `--`.
fn look_at_script(words: &[&str], depth: usize, found: &mut BTreeSet<Category>) {
    let Some((script, rest)) = words.split_first() else {
        return;
    };
    let is_script = script.contains(['/', '\\', '.']);
    if !is_script {
        return;
    }
    found.insert(by_file(script));
    if let Some(at) = rest.iter().position(|word| *word == "--")
        && depth > 1
    {
        look_at_one(&rest[at + 1..], depth - 1, found);
    }
}

/// Without the options in front.
fn options<'a, 'b>(words: &'a [&'b str]) -> &'a [&'b str] {
    let count = words.iter().take_while(|word| word.starts_with('-'));
    &words[count.count()..]
}

/// Without the seconds of `timeout` and the like, which come after the options.
fn numbers<'a, 'b>(words: &'a [&'b str]) -> &'a [&'b str] {
    let is_number = |word: &&&str| word.starts_with(|c: char| c.is_ascii_digit());
    &words[words.iter().take_while(is_number).count()..]
}

/// `/usr/bin/cargo` and `cargo.exe` are the same program.
fn name_of(word: &str) -> &str {
    let name = word.rsplit(['/', '\\']).next().unwrap_or(word);
    let ends = [".exe", ".cmd", ".bat"];
    ends.iter()
        .find_map(|end| name.strip_suffix(end))
        .unwrap_or(name)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn knows_what_a_command_is() {
        for (category, lines) in [
            (
                Test,
                &[
                    "cargo test -p domain",
                    "cd web && npx --yes vitest run",
                    "cargo +nightly clippy --all-targets -- -D warnings",
                    "npm --prefix web run e2e -- look",
                    "pnpm lint",
                    "python3 -m pytest tests",
                    "RUST_LOG=x timeout --kill-after=5 600 bash scripts/check.sh --quick",
                    "bash -lc 'cd a; go vet ./...'",
                    "npm run build && npm test",
                    "/usr/bin/time -v ./gradlew :app:testDebug test",
                    "uv run pytest",
                    "make test",
                ][..],
            ),
            (
                Build,
                &[
                    "cargo build --release",
                    "npm ci",
                    "npm run build:web",
                    "docker build -t a .",
                    "make",
                    "pip install -r a.txt",
                    "./setup.sh",
                    "vite build",
                ],
            ),
            (
                Download,
                &[
                    "git clone https://a.example/b",
                    "curl -fsSLO https://a.example/b.tgz",
                    "curl -o b.tgz https://a.example/b.tgz",
                    "gh run download 12",
                    "docker pull a",
                ],
            ),
            (
                Service,
                &[
                    "npm run dev",
                    "docker compose -f a.yml up -d",
                    "cargo run -- serve",
                    "python3 -m http.server 8000",
                    "vite --port 5421",
                ],
            ),
            (
                Wait,
                &[
                    "sleep 60; cat log.txt",
                    "until curl -sf localhost:80 -o /dev/null; do sleep 2; done",
                    "gh run watch 12",
                    "tail -f log.txt | grep done",
                ],
            ),
            (
                Other,
                &[
                    "ls -la",
                    "git status",
                    "echo cargo test",
                    "while read line; do echo $line; done",
                    "curl -s https://a.example",
                    "python3 -c 'print(1)'",
                    "",
                ],
            ),
        ] {
            for line in lines {
                assert_eq!(categorize(line).0, category, "{line}");
            }
        }
    }

    #[test]
    fn waiting_for_a_turn_does_not_hide_the_work() {
        for (line, expected) in [
            ("flock /tmp/a.lock cargo test", (Test, true)),
            ("flock -w 600 /tmp/a.lock -c 'cargo build'", (Build, true)),
            ("sleep 5 && npm test", (Test, true)),
            (
                "~/.local/bin/owo-git-agent queue --limit 20 -- cargo test",
                (Test, true),
            ),
            ("owo-git-agent queue", (Other, false)),
            ("flock /tmp/a.lock ls", (Wait, false)),
            (
                "python3 turn.py --name x -- bash test5.sh rust",
                (Test, false),
            ),
            ("cargo test", (Test, false)),
        ] {
            assert_eq!(categorize(line), expected, "{line}");
        }
    }
}
