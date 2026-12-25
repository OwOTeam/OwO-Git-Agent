//! What a command is for, as far as its words tell. That decides what may be
//! done without asking: leaving it out, or running it once more.

use super::options::only_answers;

/// Not certain means `Other`, and then nothing is assumed.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    /// Takes seconds. It does not have to wait.
    Light,
    /// Only says whether something is right. Knowing the answer is enough.
    Check,
    /// Makes files. They can be missing although it has passed before.
    Build,
    /// Could be anything, such as putting a version on a server.
    Other,
}

/// Seconds. What takes longer is not light, whatever it is called.
const QUICK: i64 = 60;

/// Whether it may run at once, beside everything else.
pub fn is_quick(kind: Kind, expected: Option<i64>) -> bool {
    kind == Kind::Light && expected.is_none_or(|seconds| seconds < QUICK)
}

/// What the first word after the program means.
type Table = [(&'static str, Kind)];

const CARGO: &Table = &[
    ("check", Kind::Light),
    ("c", Kind::Light),
    ("fmt", Kind::Light),
    ("tree", Kind::Light),
    ("metadata", Kind::Light),
    ("test", Kind::Check),
    ("t", Kind::Check),
    ("nextest", Kind::Check),
    ("clippy", Kind::Check),
    ("build", Kind::Build),
    ("b", Kind::Build),
    ("doc", Kind::Build),
];
const GO: &Table = &[
    ("fmt", Kind::Light),
    ("test", Kind::Check),
    ("vet", Kind::Check),
    ("build", Kind::Build),
];
const DOTNET: &Table = &[
    ("format", Kind::Light),
    ("test", Kind::Check),
    ("build", Kind::Build),
];
const FLUTTER: &Table = &[
    ("analyze", Kind::Light),
    ("format", Kind::Light),
    ("test", Kind::Check),
    ("build", Kind::Build),
];
const PACKAGES: &Table = &[
    ("test", Kind::Check),
    ("t", Kind::Check),
    ("install", Kind::Build),
    ("ci", Kind::Build),
];
const PLAYWRIGHT: &Table = &[("test", Kind::Check)];

/// Programs that do only one thing.
const SINGLE: &Table = &[
    ("tsc", Kind::Light),
    ("eslint", Kind::Light),
    ("prettier", Kind::Light),
    ("ruff", Kind::Light),
    ("mypy", Kind::Light),
    ("rustfmt", Kind::Light),
    ("pytest", Kind::Check),
    ("tox", Kind::Check),
    ("jest", Kind::Check),
    ("vitest", Kind::Check),
    ("ctest", Kind::Check),
    ("phpunit", Kind::Check),
    ("rspec", Kind::Check),
    ("ninja", Kind::Build),
];

/// Parts of names that people give to scripts and targets. The first line that
/// fits counts: `build:test-data` makes files.
const NAMES: [(Kind, &[&str]); 4] = [
    (
        Kind::Other,
        &[
            "deploy", "publish", "release", "push", "upload", "watch", "fix", "update",
        ],
    ),
    (Kind::Build, &["build", "compile", "bundle", "dist"]),
    (
        Kind::Check,
        &["test", "tests", "e2e", "spec", "unit", "check", "verify"],
    ),
    (
        Kind::Light,
        &["lint", "typecheck", "types", "format", "fmt"],
    ),
];

/// Options of package managers that are followed by a value.
const WITH_VALUE: [&str; 7] = [
    "--prefix",
    "-C",
    "--dir",
    "--cwd",
    "-w",
    "--workspace",
    "--filter",
];

const TO_HELP: [&str; 4] = ["--help", "-h", "--version", "-V"];
/// It never ends, waits for somebody, or changes the code.
const TO_WORK: [&str; 9] = [
    "--watch",
    "--watchAll",
    "--ui",
    "--debug",
    "--headed",
    "--fix",
    "--write",
    "--update-snapshots",
    "-u",
];

pub fn kind(words: &[String]) -> Kind {
    let has = |options: &[&str]| words.iter().any(|word| options.contains(&word.as_str()));
    match by_words(words) {
        Kind::Other => Kind::Other,
        _ if has(&TO_HELP) => Kind::Light,
        _ if has(&TO_WORK) => Kind::Other,
        Kind::Check if !words.iter().all(|word| only_answers(word)) => Kind::Build,
        kind => kind,
    }
}

fn by_words(words: &[String]) -> Kind {
    let mut words = words.iter().map(String::as_str).peekable();
    // `env NAME=value` changes nothing about what it is.
    if words.peek() == Some(&"env") {
        words.next();
        while words.next_if(|word| is_setting(word)).is_some() {}
    }
    let Some(program) = words.next() else {
        return Kind::Other;
    };
    let name = file_name(program);
    let rest: Vec<&str> = words.collect();
    let by = |table: &Table| {
        let word = rest.iter().find(|word| !word.starts_with(['-', '+']));
        word.map_or(Kind::Other, |word| look_up(table, word))
    };
    match name {
        "cargo" => by(CARGO),
        "go" => by(GO),
        "dotnet" => by(DOTNET),
        "flutter" | "dart" => by(FLUTTER),
        "playwright" => by(PLAYWRIGHT),
        "npm" | "pnpm" | "yarn" | "bun" => package(&rest),
        // All targets have to be harmless, not just the first.
        "make" | "gradle" | "gradlew" | "mvn" | "mvnw" | "just" => targets(&rest),
        "npx" => by_words(&owned(&rest)),
        "python" | "python3" if rest.first() == Some(&"-m") => by_words(&owned(&rest[1..])),
        // A script of the project says it with its name.
        "bash" | "sh" | "python" | "python3" | "node" => match rest.first() {
            Some(script) if !script.starts_with('-') => by_name(stem(script)),
            _ => Kind::Other,
        },
        _ => match look_up(SINGLE, name) {
            Kind::Other if program.contains(['/', '\\']) => by_name(stem(program)),
            known => known,
        },
    }
}

fn package(rest: &[&str]) -> Kind {
    let mut words = rest.iter();
    while let Some(word) = words.next() {
        if WITH_VALUE.contains(word) {
            words.next();
        } else if matches!(*word, "run" | "run-script") {
            let name = words.find(|word| !word.starts_with('-'));
            return name.map_or(Kind::Other, |name| by_name(name));
        } else if !word.starts_with('-') {
            return look_up(PACKAGES, word);
        }
    }
    Kind::Other
}

fn targets(rest: &[&str]) -> Kind {
    let named = rest
        .iter()
        .filter(|word| !word.starts_with('-') && !is_setting(word));
    let kinds: Vec<Kind> = named.map(|word| by_name(word)).collect();
    match kinds.as_slice() {
        [first, others @ ..] if others.iter().all(|other| other == first) => *first,
        _ => Kind::Other,
    }
}

fn by_name(name: &str) -> Kind {
    let lower = name.to_lowercase();
    let parts: Vec<&str> = lower.split(|c: char| !c.is_alphanumeric()).collect();
    let found = NAMES
        .iter()
        .find(|(_, names)| names.iter().any(|name| parts.contains(name)));
    found.map_or(Kind::Other, |(kind, _)| *kind)
}

fn look_up(table: &Table, word: &str) -> Kind {
    let found = table.iter().find(|(name, _)| *name == word);
    found.map_or(Kind::Other, |(_, kind)| *kind)
}

fn is_setting(word: &str) -> bool {
    let name = word.split_once('=').map(|(name, _)| name);
    name.is_some_and(|name| {
        !name.is_empty()
            && name
                .chars()
                .all(|c| c.is_alphanumeric() || "_.".contains(c))
    })
}

fn file_name(word: &str) -> &str {
    let name = word.rsplit(['/', '\\']).next().unwrap_or(word);
    let ending = [".exe", ".cmd", ".bat"]
        .iter()
        .find_map(|ending| name.strip_suffix(ending));
    ending.unwrap_or(name)
}

/// Without the folder and the ending.
fn stem(word: &str) -> &str {
    let name = file_name(word);
    name.rsplit_once('.').map_or(name, |(stem, _)| stem)
}

fn owned(words: &[&str]) -> Vec<String> {
    words.iter().map(|word| (*word).to_owned()).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn knows_what_a_command_is_for() {
        for (line, wanted) in [
            ("cargo test -p shop", Kind::Check),
            ("cargo +nightly --quiet clippy", Kind::Check),
            ("env ROUNDS=3000 cargo test", Kind::Check),
            (
                "cargo test --workspace -j4 -- --test-threads=1",
                Kind::Check,
            ),
            ("cargo test -- --list", Kind::Build),
            ("cargo test -- --nocapture", Kind::Build),
            ("cargo nextest run --message-format json", Kind::Build),
            ("go test -race ./...", Kind::Check),
            ("go test -c", Kind::Build),
            ("go test -coverprofile=cover.out ./...", Kind::Build),
            ("pytest -k soup --maxfail=1", Kind::Check),
            ("pytest --junitxml report.xml", Kind::Build),
            ("npx playwright test --reporter=html", Kind::Build),
            ("cargo test --help", Kind::Light),
            ("cargo clippy --fix", Kind::Other),
            ("npx playwright test --ui", Kind::Other),
            ("cargo check --workspace", Kind::Light),
            ("cargo build --release", Kind::Build),
            ("cargo publish", Kind::Other),
            ("cargo run", Kind::Other),
            ("npm test", Kind::Check),
            ("npm --prefix web run e2e -- look", Kind::Check),
            ("npm --prefix web run typecheck", Kind::Light),
            ("pnpm --filter shop run test:unit", Kind::Check),
            ("npm run build", Kind::Build),
            ("npm run build:test-data", Kind::Build),
            ("npm run deploy:test", Kind::Other),
            ("npm run test:watch", Kind::Other),
            ("npm publish", Kind::Other),
            ("npm --prefix web", Kind::Other),
            ("npx playwright test", Kind::Check),
            ("scripts/check.sh", Kind::Check),
            ("scripts/check.sh --report", Kind::Build),
            ("bash scripts/run_tests.sh", Kind::Check),
            ("scripts/release.sh", Kind::Other),
            ("bash -c 'cargo test'", Kind::Other),
            ("python3 -m pytest", Kind::Check),
            ("python3 train.py", Kind::Other),
            ("make test lint=no", Kind::Check),
            ("make test deploy", Kind::Other),
            ("make", Kind::Other),
            ("./gradlew.bat build", Kind::Build),
            (r"C:\tools\cargo.exe test", Kind::Check),
            ("check", Kind::Other),
            ("env", Kind::Other),
            ("", Kind::Other),
        ] {
            let words: Vec<String> = line.split_whitespace().map(str::to_owned).collect();
            assert_eq!(kind(&words), wanted, "{line}");
        }
    }

    #[test]
    fn light_work_that_takes_long_waits_like_the_rest() {
        assert!(is_quick(Kind::Light, None));
        assert!(is_quick(Kind::Light, Some(20)));
        assert!(!is_quick(Kind::Light, Some(180)));
        assert!(!is_quick(Kind::Check, Some(1)));
    }
}
