//! What the usual programs are for, by their names and their first words.

use super::category::Category::{self, *};

/// The words that are no options. The values of the usual options are left out.
fn plain<'a>(words: &[&'a str]) -> Vec<&'a str> {
    const WITH_VALUE: &[&str] = &[
        "--prefix",
        "-C",
        "--filter",
        "-F",
        "--workspace",
        "-w",
        "--manifest-path",
        "-p",
        "--package",
        "--dir",
        "--cwd",
        "-f",
        "--file",
        "--project",
        "--project-directory",
        "-R",
        "--repo",
        "-c",
    ];
    let mut plain = Vec::new();
    let mut words = words.iter();
    while let Some(word) = words.next() {
        if WITH_VALUE.contains(word) {
            words.next();
        } else if !word.starts_with(['-', '+']) {
            plain.push(*word);
        }
    }
    plain
}

pub fn known(program: &str, args: &[&str]) -> Category {
    let words = plain(args);
    let first = words.first().copied().unwrap_or_default();
    let second = words.get(1).copied().unwrap_or_default();
    let has = |options: &[&str]| args.iter().any(|word| options.contains(word));
    match program {
        "vitest" | "jest" | "playwright" | "cypress" | "mocha" | "pytest" | "tox" | "nox"
        | "ruff" | "mypy" | "pyright" | "eslint" | "stylelint" | "biome" | "tsc" | "shellcheck"
        | "ctest" | "phpunit" | "rspec" | "golangci-lint" | "gitleaks" | "unittest" => Test,
        "sleep" | "wait" | "wait-on" | "inotifywait" => Wait,
        "tail" | "journalctl" if has(&["-f", "-F", "--follow"]) => Wait,
        "wget" | "aria2c" | "yt-dlp" => Download,
        "curl" if saves(args) => Download,
        "cargo" => match first {
            "test" | "t" | "nextest" | "clippy" | "check" | "c" | "bench" | "miri" => Test,
            "build" | "b" | "install" | "doc" | "package" => Build,
            "fmt" if has(&["--check"]) => Test,
            "fetch" => Download,
            "watch" => Service,
            "run" | "r" => by_words(&words[1..].join(" ")),
            _ => Other,
        },
        "npm" | "pnpm" | "yarn" | "bun" => match first {
            "test" | "t" => Test,
            "ci" | "install" | "i" | "add" => Build,
            "" if program == "yarn" => Build,
            "run" | "run-script" => by_words(second),
            "start" => Service,
            _ if program == "npm" => Other,
            _ => by_words(first),
        },
        "go" | "dotnet" | "flutter" | "dart" | "swift" | "zig" | "deno" | "mvn" | "mvnw"
        | "gradle" | "gradlew" => {
            let all = words.iter().map(|word| match *word {
                "vet" | "test" | "analyze" | "verify" => Test,
                "publish" | "restore" | "assemble" | "generate" | "get" => Build,
                "run" => Other,
                word => by_words(word),
            });
            all.min().unwrap_or(Other)
        }
        "make" | "gmake" => match by_words(&words.join(" ")) {
            Other => Build,
            category => category,
        },
        "just" | "task" | "rake" => by_words(first),
        "vite" | "next" | "astro" | "nuxt" => match first {
            "build" => Build,
            _ => Service,
        },
        "webpack" | "rollup" | "esbuild" | "cmake" | "ninja" | "meson" | "gcc" | "g++"
        | "clang" | "clang++" | "rustc" | "electron-builder" | "msbuild" | "xcodebuild" => Build,
        "pip" | "pip3" | "uv" | "poetry" | "apt" | "apt-get" | "brew" | "dnf" | "winget"
        | "composer" | "gem" => match first {
            "install" | "sync" | "add" | "update" | "upgrade" | "build" | "pip" => Build,
            "download" => Download,
            _ => Other,
        },
        "git" => match first {
            "clone" | "fetch" | "pull" | "lfs" => Download,
            _ => Other,
        },
        "gh" | "glab" => match second {
            "watch" => Wait,
            _ if has(&["--watch"]) => Wait,
            "download" | "clone" => Download,
            _ => Other,
        },
        "docker" | "podman" => match (first, second) {
            ("compose", verb) => compose(verb),
            ("build" | "buildx", _) => Build,
            ("pull", _) => Download,
            ("wait", _) => Wait,
            _ => Other,
        },
        "docker-compose" => compose(first),
        "serve" | "http-server" | "http.server" | "uvicorn" | "gunicorn" | "nodemon" | "caddy"
        | "nginx" | "redis-server" | "postgres" => Service,
        "flask" | "rails" if matches!(first, "run" | "server" | "s") => Service,
        _ => Other,
    }
}

fn compose(verb: &str) -> Category {
    match verb {
        "up" | "watch" => Service,
        "build" => Build,
        "pull" => Download,
        _ => Other,
    }
}

/// Whether `curl` keeps what it gets. Looking whether a service answers is no
/// download.
fn saves(args: &[&str]) -> bool {
    let mut args = args.iter().peekable();
    while let Some(word) = args.next() {
        let is_short = word.starts_with('-') && !word.starts_with("--");
        if matches!(*word, "--remote-name" | "--remote-name-all") || is_short && word.contains('O')
        {
            return true;
        }
        if *word == "--output" || is_short && word.ends_with('o') {
            return args.peek().is_some_and(|file| **file != "/dev/null");
        }
    }
    false
}

/// The name of a script without its folder and its ending.
pub fn by_file(path: &str) -> Category {
    let name = path.rsplit(['/', '\\']).next().unwrap_or(path);
    by_words(name.rsplit_once('.').map_or(name, |(name, _)| name))
}

/// People call things what they are: `e2e`, `build:web`, `check.sh`.
fn by_words(name: &str) -> Category {
    let lower = name.to_ascii_lowercase();
    let words = lower.split(|c: char| !c.is_ascii_alphanumeric());
    let word = |word: &str| match word {
        // The number of `test5` says nothing, the one of `e2e` does.
        "e2e" => Test,
        _ => match word.trim_end_matches(|c: char| c.is_ascii_digit()) {
            "test" | "tests" | "check" | "checks" | "lint" | "typecheck" | "spec" | "verify"
            | "coverage" | "unit" | "bench" | "clippy" => Test,
            "build" | "install" | "compile" | "bundle" | "setup" | "package" | "dist" => Build,
            "download" | "fetch" => Download,
            "dev" | "start" | "serve" | "server" | "watch" | "preview" | "storybook" => Service,
            "wait" => Wait,
            _ => Other,
        },
    };
    words.map(word).min().unwrap_or(Other)
}
