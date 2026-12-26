//! Whether an agent can have changed something with a tool. A conversation that
//! was sent again in other words goes to the trash only if nothing in the
//! project comes from it, see [`crate::board::kin`]. So whatever is not known to
//! only look counts as a change.

use super::line::{Line, is_assignment};
use crate::git_command::{Effect, Operation, effect};

/// Tools of Claude Code that look, ask, or keep the list of the agent itself.
const LOOKS: &[&str] = &[
    "AskUserQuestion",
    "BashOutput",
    "EnterPlanMode",
    "ExitPlanMode",
    "Glob",
    "Grep",
    "KillShell",
    "LS",
    "ListMcpResourcesTool",
    "NotebookRead",
    "Read",
    "ReadMcpResourceTool",
    "SendMessage",
    "Skill",
    "TaskCreate",
    "TaskGet",
    "TaskList",
    "TaskOutput",
    "TaskStop",
    "TaskUpdate",
    "TodoRead",
    "TodoWrite",
    "ToolSearch",
    "WebFetch",
    "WebSearch",
];

/// How the names of tools begin that only look, on servers of others.
const LOOKING: &[&str] = &[
    "describe", "fetch", "find", "get", "list", "query", "read", "search", "show", "status", "view",
];

/// The list of the agent, and the headings of its conversation.
const OWN: &[&str] = &["mark_chapter", "update_plan"];

/// Programs that write nothing but their output, whatever they are told.
const PRINTS: &[&str] = &[
    "[",
    "basename",
    "cat",
    "cd",
    "cmp",
    "column",
    "comm",
    "cut",
    "date",
    "df",
    "diff",
    "dirname",
    "done",
    "du",
    "echo",
    "egrep",
    "esac",
    "false",
    "fgrep",
    "fi",
    "file",
    "for",
    "free",
    "grep",
    "head",
    "hostname",
    "id",
    "jq",
    "ls",
    "md5sum",
    "nl",
    "pgrep",
    "printf",
    "ps",
    "pwd",
    "readlink",
    "realpath",
    "rev",
    "rg",
    "seq",
    "sha256sum",
    "sleep",
    "stat",
    "tail",
    "test",
    "tr",
    "tree",
    "true",
    "type",
    "uname",
    "uptime",
    "wait",
    "wc",
    "which",
    "whoami",
    "}",
];

/// `command` is what a shell got, and empty for the other tools.
pub fn may_change(tool: &str, command: &str) -> bool {
    if matches!(tool, "Bash" | "PowerShell" | "Monitor") {
        return !only_looks(command);
    }
    if let Some(name) = tool.strip_prefix("mcp__") {
        let name = name.rsplit("__").next().unwrap_or(name);
        let first = name.split(['_', '-']).next().unwrap_or(name);
        return !OWN.contains(&name) && !LOOKING.contains(&first);
    }
    !LOOKS.contains(&tool)
}

fn only_looks(command: &str) -> bool {
    let line = Line::read(command);
    let is_nowhere = |file: &String| {
        let is_output = file.bytes().all(|byte| byte.is_ascii_digit());
        is_output || matches!(&file[..], "/dev/null" | "/dev/stderr" | "$null" | "NUL")
    };
    line.written.iter().all(is_nowhere)
        && line.commands.iter().all(|words| {
            let words: Vec<&str> = words.iter().map(|word| &word.text[..]).collect();
            // A command inside of a text is not taken apart.
            !words
                .iter()
                .any(|word| word.contains("$(") || word.contains('`'))
                && looks(&words)
        })
}

fn looks(words: &[&str]) -> bool {
    let is_front = |word: &&&str| {
        is_assignment(word)
            || matches!(
                **word,
                "!" | "{" | "do" | "elif" | "else" | "if" | "then" | "time" | "until" | "while"
            )
    };
    let front = words.iter().take_while(is_front).count();
    let Some((program, rest)) = words[front..].split_first() else {
        return true;
    };
    let has = |starts: &[&str]| {
        let mut options = rest.iter();
        options.any(|word| starts.iter().any(|start| word.starts_with(start)))
    };
    match program.rsplit('/').next().unwrap_or(program) {
        "git" => {
            let args: Vec<String> = rest.iter().map(|word| (*word).to_owned()).collect();
            matches!(
                effect(&args),
                Effect::Looks | Effect::Does(Operation::Fetch)
            )
        }
        "find" | "fd" => !has(&[
            "-delete", "-exec", "-ok", "-fprint", "-fls", "-x", "-X", "--exec",
        ]),
        "sort" => !has(&["-o", "--output"]),
        "sed" => !rest.iter().any(|word| edits(word)),
        "uniq" => rest.iter().filter(|word| !word.starts_with('-')).count() < 2,
        name => PRINTS.contains(&name),
    }
}

/// `-i`, also in `-Ei`, and `w file` in the words of the script.
fn edits(word: &str) -> bool {
    let is_option = word.starts_with('-') && !word.starts_with("--");
    (is_option && word.contains('i'))
        || word.starts_with("--in-place")
        || word.contains("w ")
        || word.contains("W ")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_what_surely_looks_changes_nothing() {
        for command in [
            "ls -la && git status --short | head -5",
            "FOO=1 git -C /a log --oneline 2>&1 | grep -c x",
            "rg 'fn main' src 2>/dev/null; echo done",
            "find . -name '*.rs' | sort -u | wc -l",
            "sed -n '1,20p' a.txt < b.txt",
            "for f in a b; do cat $f; done",
            "git fetch origin",
        ] {
            assert!(!may_change("Bash", command), "{command}");
        }
        for command in [
            "echo x > a.txt",
            "cat a >> b",
            "git commit -am x",
            "git checkout -- a.txt",
            "sed -Ei 's/a/b/' a.txt",
            "find . -name x -delete",
            "sort -o a.txt a.txt",
            "cargo build",
            "python3 -c 'print(1)'",
            "echo \"$(rm a.txt)\"",
            "x=$(touch a)",
            "tee a.txt",
        ] {
            assert!(may_change("Bash", command), "{command}");
        }
    }

    #[test]
    fn an_unknown_tool_may_change_something() {
        for tool in [
            "Read",
            "TodoWrite",
            "mcp__github__list_issues",
            "mcp__ccd_turn__update_plan",
        ] {
            assert!(!may_change(tool, ""), "{tool}");
        }
        for tool in [
            "Edit",
            "Write",
            "MultiEdit",
            "NotebookEdit",
            "Agent",
            "mcp__files__write_file",
            "Whatever",
        ] {
            assert!(may_change(tool, ""), "{tool}");
        }
    }
}
