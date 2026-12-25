//! A computer with a line of its own, and commands that wait in it.
#![allow(dead_code)]

use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::time::{Duration, Instant};

use tempfile::TempDir;

pub struct World {
    pub home: TempDir,
    /// Where the commands are typed.
    pub folder: TempDir,
}

impl World {
    pub fn new() -> Self {
        World {
            home: tempfile::tempdir().unwrap(),
            folder: tempfile::tempdir().unwrap(),
        }
    }

    pub fn program(&self) -> Command {
        let mut command = Command::new(env!("CARGO_BIN_EXE_owo-git-agent"));
        command
            .env("OWO_GIT_AGENT_HOME", self.home.path())
            .current_dir(self.folder.path());
        // These tests can wait in a line themselves.
        for name in ["OWO_GIT_AGENT_QUEUED", "CLAUDECODE", "CODEX_THREAD_ID"] {
            command.env_remove(name);
        }
        command
    }

    pub fn queue(&self, args: &[&str]) -> Command {
        let mut command = self.program();
        command.arg("queue");
        // How full the disk is must not matter.
        if args.contains(&"--") && !args.contains(&"--space") {
            command.args(["--space", "0"]);
        }
        command.args(args);
        command
    }

    /// Runs `acts` in the line. It writes down when it starts and ends, and
    /// ends once `may_end` is called or after some milliseconds.
    pub fn act(&self, name: &str, options: &[&str], milliseconds: Option<u64>) -> Command {
        let program = std::env::current_exe().unwrap();
        self.act_as(&program, name, options, milliseconds)
    }

    /// The same under another name, from which the line takes what it is for.
    pub fn called(&self, name: &str) -> PathBuf {
        let program = std::env::current_exe().unwrap();
        let link = self.home.path().join(name);
        let link = link.with_extension(std::env::consts::EXE_EXTENSION);
        if !link.exists() {
            #[cfg(unix)]
            std::os::unix::fs::symlink(program, &link).unwrap();
            #[cfg(windows)]
            std::fs::copy(program, &link).unwrap();
        }
        link
    }

    /// A small script that is found before the real program. Returns `PATH`.
    #[cfg(unix)]
    pub fn stand_in(&self, name: &str, script: &str) -> std::ffi::OsString {
        let folder = self.home.path().join("bin");
        std::fs::create_dir_all(&folder).unwrap();
        write_script(&folder.join(name), script);
        let paths = std::env::var_os("PATH").unwrap();
        let all = std::iter::once(folder).chain(std::env::split_paths(&paths));
        std::env::join_paths(all).unwrap()
    }

    pub fn act_as(
        &self,
        program: &Path,
        name: &str,
        options: &[&str],
        milliseconds: Option<u64>,
    ) -> Command {
        let mut command = self.queue(&[options, &["--"]].concat());
        command.arg(program);
        command.args(["--exact", "acts", "--ignored", name]);
        command.env("ACT_LOG", self.log()).env("ACT_NAME", name);
        if let Some(milliseconds) = milliseconds {
            command.env("ACT_FOR", milliseconds.to_string());
        }
        command.stdout(Stdio::null()).stderr(Stdio::piped());
        command
    }

    fn log(&self) -> PathBuf {
        self.home.path().join("acts.log")
    }

    pub fn acted(&self) -> Vec<String> {
        let text = std::fs::read_to_string(self.log()).unwrap_or_default();
        text.lines().map(str::to_owned).collect()
    }

    pub fn may_end(&self, name: &str) {
        std::fs::write(self.home.path().join(format!("{name}.end")), "").unwrap();
    }

    pub fn list(&self) -> String {
        text(&self.queue(&[]).output().unwrap().stdout)
    }

    pub fn wait(&self, what: &str, ready: impl Fn() -> bool) {
        let begun = Instant::now();
        while !ready() {
            let late = begun.elapsed() > Duration::from_secs(60);
            assert!(!late, "{what}\n{}\n{:?}", self.list(), self.acted());
            std::thread::sleep(Duration::from_millis(50));
        }
    }

    /// Starts one that keeps the place until `may_end`.
    pub fn hold(&self, name: &str) -> Child {
        let child = self.act(name, &[], None).spawn().unwrap();
        let begun = format!("start {name}");
        self.wait("nobody holds the place", || self.acted().contains(&begun));
        child
    }

    pub fn waits(&self, name: &str) -> bool {
        self.list().contains(&format!("--ignored {name}"))
    }

    pub fn line_up(&self, name: &str, options: &[&str]) -> Child {
        let child = self.act(name, options, Some(20)).spawn().unwrap();
        self.wait("it is not in the line", || self.waits(name));
        child
    }
}

/// What a command in the line does. It is no test, and only started by them.
pub fn act_out() {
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
    let before = std::fs::read_to_string(&log).unwrap_or_default();
    let start = format!("start {name}");
    let earlier = before.lines().filter(|line| *line == start).count();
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
    // One for each time it runs, and then always the last.
    let codes = std::env::var("ACT_CODES").unwrap_or_else(|_| "0".to_owned());
    let codes: Vec<i32> = codes.split(',').map(|code| code.parse().unwrap()).collect();
    std::process::exit(codes[earlier.min(codes.len() - 1)]);
}

#[cfg(unix)]
pub fn write_script(path: &Path, script: &str) {
    use std::os::unix::fs::PermissionsExt;
    std::fs::write(path, format!("#!/bin/sh\n{script}\n")).unwrap();
    std::fs::set_permissions(path, std::fs::Permissions::from_mode(0o755)).unwrap();
}

pub fn text(bytes: &[u8]) -> String {
    String::from_utf8_lossy(bytes).into_owned()
}

pub fn code(child: Child) -> i32 {
    child.wait_with_output().unwrap().status.code().unwrap()
}

/// `true` if nobody started before the one before had ended.
pub fn one_by_one(acts: &[String]) -> bool {
    acts.chunks(2).all(|pair| match pair {
        [start, end] => start.strip_prefix("start ") == end.strip_prefix("end "),
        _ => false,
    })
}
