//! Whether an agent can have changed something with a tool. A conversation that
//! was sent again in other words goes to the trash only if nothing in the
//! project comes from it alone, see [`crate::board::replaced`]. So whatever is
//! not known to only look counts as a change.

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
    "describe", "fetch", "find", "get", "list", "read", "search", "show", "status", "view",
];

/// Words behind these that say that a tool does something else as well. Two
/// things joined by the first three are never only a look.
const DOING: &[&str] = &[
    "and", "or", "then", "add", "append", "apply", "approve", "archive", "assign", "cancel",
    "change", "clear", "close", "commit", "create", "delete", "disable", "drop", "edit", "enable",
    "exec", "execute", "fix", "import", "insert", "install", "mark", "merge", "modify", "move",
    "patch", "post", "publish", "push", "put", "remove", "rename", "replace", "reset", "resolve",
    "restore", "run", "save", "send", "set", "start", "stop", "submit", "sync", "toggle",
    "trigger", "update", "upload", "upsert", "write",
];

/// The list of the agent, and the headings of its conversation.
const OWN: &[&str] = &["ccd_session__mark_chapter", "ccd_turn__update_plan"];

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
    "for",
    "free",
    "grep",
    "head",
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
    "seq",
    "sha256sum",
    "sleep",
    "stat",
    "tail",
    "test",
    "tr",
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
        return !OWN.contains(&name) && !is_look(name.rsplit("__").next().unwrap_or(name));
    }
    !LOOKS.contains(&tool)
}

/// Whether the name of a tool only speaks of looking, as `list_issues` or
/// `getIssue`.
fn is_look(name: &str) -> bool {
    let mut words = vec![String::new()];
    for letter in name.chars() {
        let is_border = !letter.is_alphanumeric() || letter.is_uppercase();
        if is_border && words.last().is_some_and(|word| !word.is_empty()) {
            words.push(String::new());
        }
        if let Some(word) = words.last_mut().filter(|_| letter.is_alphanumeric()) {
            word.extend(letter.to_lowercase());
        }
    }
    let mut words = words.iter().map(String::as_str);
    words.next().is_some_and(|first| LOOKING.contains(&first))
        && !words.any(|word| DOING.contains(&word))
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
    // Also together with others, as in `-uo`.
    let has_letter = |letters: &[char]| {
        let mut options = rest.iter().filter_map(|word| word.strip_prefix('-'));
        options.any(|word| !word.starts_with('-') && word.contains(letters))
    };
    match program.rsplit('/').next().unwrap_or(program) {
        "git" => {
            let args: Vec<String> = rest.iter().map(|word| (*word).to_owned()).collect();
            matches!(
                effect(&args),
                Effect::Looks | Effect::Does(Operation::Fetch)
            )
        }
        "find" => !has(&["-delete", "-exec", "-ok", "-fprint", "-fls"]),
        "fd" => !has(&["--exec"]) && !has_letter(&['x', 'X']),
        // Long options can be cut.
        "sort" => !has(&["--o"]) && !has_letter(&['o']),
        "sed" => !rest.iter().any(|word| edits(word)),
        "uniq" => {
            let files = rest.iter();
            files
                .filter(|word| !word.starts_with('-') || **word == "-")
                .count()
                < 2
        }
        "date" => !has(&["-s", "--s"]),
        "file" => !has(&["--c"]) && !has_letter(&['C']),
        // Runs a program for every file.
        "rg" => !has(&["--pre", "--hostname-bin"]),
        name => PRINTS.contains(&name),
    }
}

/// `-i`, also in `-Ei`, a script in a file, and `w file` in the words of one.
fn edits(word: &str) -> bool {
    let is_option = word.starts_with('-') && !word.starts_with("--");
    (is_option && word.contains(['i', 'f']))
        || word.starts_with("--i")
        || word.starts_with("--f")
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
            "sort -k 2 a.txt | uniq -c",
            "find . -xdev -type f; fd '\\.rs$' src",
            "date -Is; file a.png",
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
            "sort -uo a.txt a.txt",
            "sort --out=a.txt a.txt",
            "tree -o a.txt",
            "uniq - a.txt",
            "fd -Ix rm",
            "rg --pre ./a.sh x",
            "sed -f a.sed a.txt",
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
            "mcp__github__getIssue",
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
            "SendMessage",
            "mcp__files__write_file",
            "mcp__files__find_and_replace",
            "mcp__files__findReplace",
            "mcp__shop__get-or-create-order",
            "mcp__database__query",
            "mcp__planner__update_plan",
            "Whatever",
        ] {
            assert!(may_change(tool, ""), "{tool}");
        }
    }
}
