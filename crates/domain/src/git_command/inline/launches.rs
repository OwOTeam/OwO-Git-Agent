//! Which subscription a command uses. The shell reader supplies the program
//! and its arguments, including those in nested shells. Never search prose.

use super::pieces::Word;
use crate::programs::Program;

#[derive(Debug, Default, PartialEq, Eq)]
pub(super) struct Launches {
    pub targets: Vec<Program>,
    pub other: bool,
}

impl Launches {
    pub fn add(&mut self, program: Program) {
        if !self.targets.contains(&program) {
            self.targets.push(program);
        }
    }

    pub fn include(&mut self, inner: Self) {
        self.other |= inner.other;
        for program in inner.targets {
            self.add(program);
        }
    }

    pub fn command(&mut self, name: &str, args: &[Word]) {
        let options = args
            .iter()
            .map(|word| word.text.as_str())
            .take_while(|arg| *arg != "--");
        if options
            .clone()
            .any(|arg| matches!(arg, "-h" | "--help" | "--version"))
        {
            self.other = true;
            return;
        }
        let mut options = options.map(|arg| arg.split_once('=').map_or(arg, |(key, _)| key));
        let program = executable(name);
        let target = match program {
            Some(Program::Claude) => options.any(|arg| {
                matches!(
                    arg,
                    "-p" | "--print" | "-r" | "--resume" | "-c" | "--continue"
                )
            }),
            Some(Program::Codex) => codex_work(args),
            Some(Program::Antigravity) => {
                options.any(|arg| matches!(arg, "-p" | "--prompt" | "--print"))
            }
            None => false,
        };
        if let Some(program) = program.filter(|_| target) {
            self.add(program);
        } else {
            self.other = true;
        }
    }
}

pub(super) fn executable(name: &str) -> Option<Program> {
    let name = name
        .strip_suffix(".cmd")
        .or_else(|| name.strip_suffix(".ps1"))
        .unwrap_or(name);
    match name {
        "claude" => Some(Program::Claude),
        "codex" => Some(Program::Codex),
        "agy" => Some(Program::Antigravity),
        _ => None,
    }
}

/// Only the subcommand counts. For example, 'codex mcp add ...' can name
/// another agent or have an argument called 'exec'.
fn codex_work(args: &[Word]) -> bool {
    let mut args = args.iter().map(|word| word.text.as_str());
    while let Some(arg) = args.next() {
        match arg {
            "exec" | "e" | "resume" => return true,
            "-c" | "--config" | "-m" | "--model" | "-C" | "--cd" | "-p" | "--profile" | "-s"
            | "--sandbox" | "-a" | "--ask-for-approval" | "--enable" | "--disable"
            | "--add-dir" | "--local-provider" | "-i" | "--image" => {
                args.next();
            }
            "--" | "-h" | "--help" | "-V" | "--version" => return false,
            _ if arg.starts_with('-') => {}
            _ => return false,
        }
    }
    false
}

#[cfg(test)]
mod tests {
    use super::Program::{Antigravity, Claude, Codex};
    use crate::git_command::{Shell, reserve_targets};

    #[test]
    fn only_a_program_in_command_position_starts_work() {
        for (line, program) in [
            ("claude -p --resume abc --fork-session 'read this'", Claude),
            (
                "nohup env A=b /bin/claude --print 'codex exec test' &",
                Claude,
            ),
            ("bash -c 'claude --resume=abc'", Claude),
            ("env -S 'claude --print review'", Claude),
            ("env -u HOME bash -lc 'nohup claude -p test'", Claude),
            ("env FOO=bar /usr/bin/codex -m model exec test", Codex),
            ("codex e test", Codex),
            ("codex resume abc", Codex),
            ("AGY.EXE -p 'review'", Antigravity),
            ("bash -c 'agy --prompt=test'", Antigravity),
        ] {
            for shell in [Shell::Posix, Shell::PowerShell] {
                assert_eq!(reserve_targets(line, shell, None), [program], "{line}");
            }
        }
        let targets = |line| reserve_targets(line, Shell::Posix, None);
        for line in [
            "printf '%s' 'claude -p test'",
            "echo claude -p test",
            "env echo claude -p test",
            "nohup echo codex exec",
            "grep -r claude .",
            "command -v claude",
            "git commit -m 'claude --resume abc'",
            "cat <<'EOF'\nclaude -p test\nEOF",
            "codex mcp add exec",
            "claude --version",
            "env echo 'claude -p git'",
            "codex exec --help",
            "claude -p --help",
            "agy usage --json",
            "claude -- --print",
            "bash -lc 'echo claude --print'",
            "true # claude --resume abc",
        ] {
            assert!(targets(line).is_empty(), "{line}");
        }
        assert_eq!(
            targets("echo $(claude -p test); codex exec test; claude -p again"),
            [Claude, Codex]
        );
        assert_eq!(
            reserve_targets(r#"& "C:\bin\codex.cmd" exec test"#, Shell::PowerShell, None),
            [Codex]
        );
    }
}
