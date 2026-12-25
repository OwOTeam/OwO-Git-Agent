//! A computer with a line of its own, and commands that wait in it.

use std::path::PathBuf;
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
        command.arg("queue").args(args);
        command
    }

    /// Runs `acts` in the line. It writes down when it starts and ends, and
    /// ends once `may_end` is called or after some milliseconds.
    pub fn act(&self, name: &str, options: &[&str], milliseconds: Option<u64>) -> Command {
        let mut command = self.queue(options);
        command.arg("--").arg(std::env::current_exe().unwrap());
        command.args(["--exact", "acts", "--ignored", "--nocapture", name]);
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
        self.list().contains(&format!("--nocapture {name}"))
    }

    pub fn line_up(&self, name: &str, options: &[&str]) -> Child {
        let child = self.act(name, options, Some(20)).spawn().unwrap();
        self.wait("it is not in the line", || self.waits(name));
        child
    }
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
