use super::*;

/// The commands, with a `?` in front if they are not certain.
fn read(line: &str) -> Vec<String> {
    let commands = git_in(line, Shell::Posix).commands.into_iter();
    let shown = commands.map(|command| {
        let mark = if command.certain { "" } else { "?" };
        format!("{mark}{}", command.args.join("|"))
    });
    shown.collect()
}

fn is_alone(line: &str) -> bool {
    git_in(line, Shell::Posix).alone
}

#[test]
fn at_the_reserve_line_the_whole_line_must_be_for_finishing() {
    let only_finishing =
        |line: &str, shell| reserve_targets(line, shell, Some(Program::Codex)).is_empty();
    for shell in [Shell::Posix, Shell::PowerShell] {
        for line in [
            "git status && git diff --stat",
            "git log -3; git --no-pager show HEAD",
            "git add -- a.txt && git commit -m 'fix: x; npm test'",
            "git -C web add -A",
            "git commit -m 'literal $(expr) > file'",
        ] {
            assert!(only_finishing(line, shell), "{shell:?}: {line}");
        }
        for line in [
            "",
            "npm test",
            "git stage a",
            "git update-index a",
            "git push",
            "git add a && git commit -m x && git push",
            "git status | head",
            "git status > file",
            "git status > /dev/null",
            "git status 2>&1",
            "cd web && git status",
            "git add a; cd web",
            "git status; npm test",
            "cargo check\ngit commit -m x",
            "git commit -m \"$(npm test)\"",
            "git commit -m \"$(cat <<'EOF'\nx\nEOF\n)\"",
            "git add $file",
            "git -c core.pager=other status",
            "GIT_EDITOR=true git commit -m x",
            "git unknown",
        ] {
            assert!(!only_finishing(line, shell), "{shell:?}: {line}");
        }
    }
    assert!(only_finishing(
        "git commit -F - <<'EOF'\nx\nEOF",
        Shell::Posix
    ));
    assert!(!only_finishing("git status", Shell::Unknown));
}

#[test]
fn finds_every_command_of_git() {
    for (line, expected) in [
        ("git push", &["push"][..]),
        (
            "git add -A && git commit -m 'a b' && git push",
            &["add|-A", "commit|-m|a b", "push"],
        ),
        ("git status; ls\ngit log | head -3", &["status", "log"]),
        ("git push 2>&1 | tail -5", &["push"]),
        ("git diff > a.patch", &["diff"]),
        ("git push &> /dev/null", &["push"]),
        ("npm test && git commit -m x", &["commit|-m|x"]),
        ("git add a\\ b \\\n  c", &["add|a b|c"]),
        (
            "git commit -m \"say \\\"a\\\" \\d\"",
            &[r#"commit|-m|say "a" \d"#],
        ),
        ("(cd web; git add .)", &["add|."]),
        ("git add . # git push", &["add|."]),
        (
            "GIT_EDITOR=true git rebase --continue",
            &["rebase|--continue"],
        ),
        ("/usr/bin/git push", &["push"]),
        ("bash -lc 'git push'", &["push"]),
        ("echo git push", &[]),
        ("grep -r 'git push' .", &[]),
        (
            "cat > a.sh <<'EOF'\ngit push\nEOF\ngit add a.sh",
            &["add|a.sh"],
        ),
        ("", &[]),
    ] {
        assert_eq!(read(line), expected, "{line}");
    }
}

#[test]
fn says_when_a_word_is_not_certain() {
    for (line, expected) in [
        ("git commit -m \"$TITLE\"", &["?commit|-m|$TITLE"][..]),
        ("git add *.rs", &["?add|*.rs"]),
        ("git add ~/x", &["?add|~/x"]),
        ("git commit -m $'a\\nb'", &["?commit|-m|ab"]),
        ("git push || git push -f", &["push", "?push|-f"]),
        ("for f in a b; do git add $f; done", &["?add|$f"]),
        ("if true; then git push; fi", &["?push"]),
        ("echo \"$(git push)\"", &["push"]),
        ("echo `git push`", &["push"]),
        ("git tag $(git describe)", &["describe", "?tag|$()"]),
        ("sudo -u me git push", &["?push"]),
        ("ls | xargs git add", &["?add"]),
        ("owo-git-agent queue -- git push", &["?push"]),
        ("GIT_DIR=../x git push", &["?push"]),
        ("eval git push", &["?push"]),
        ("echo x | git commit -F -", &["?commit|-F|-"]),
        ("git commit -m 'open", &["?commit|-m|open"]),
        ("cd $X && git push", &["?push"]),
        // A quoted number is a word, and one with more digits is for some.
        ("git reset \"1234567\">&1", &["reset|1234567"]),
        ("git reset \\2>&1", &["reset|2"]),
        ("git reset 2>&1", &["reset"]),
        ("git reset 1234567>&1", &["?reset|1234567"]),
    ] {
        assert_eq!(read(line), expected, "{line}");
    }
    let found = git_in("git push", Shell::PowerShell);
    assert!(!found.alone && !found.commands[0].certain);
}

#[test]
fn reads_a_long_message_as_the_shell_does() {
    let message = "feat: a \"b\" & 'c'\n\nIt costs $5; `x` \\ (y)";
    for line in [
        format!("git commit -m \"$(cat <<'EOF'\n{message}\nEOF\n)\""),
        format!("git commit -m \"$( cat << \"EOF\"\n{message}\n\n\nEOF\n  )\""),
    ] {
        assert_eq!(read(&line), [format!("commit|-m|{message}")], "{line}");
        assert!(is_alone(&line));
    }
    let line = "git commit -m \"$(cat <<EOF\nfix: x\nEOF\n)\" && git push";
    assert_eq!(read(line), ["commit|-m|fix: x", "push"]);
    // Here the shell puts something else in.
    let line = "git commit -m \"$(cat <<EOF\nfix: $X\nEOF\n)\" && git push";
    assert_eq!(read(line), ["?commit|-m|$()", "push"]);
    assert!(!is_alone(line));

    let line = format!("git commit -F - <<'EOF'\n{message}\nEOF\ngit push");
    let found = git_in(&line, Shell::Posix);
    let [commit, push] = &found.commands[..] else {
        panic!("{found:?}");
    };
    assert!(commit.certain && push.certain && push.input.is_none());
    assert_eq!(commit.input.as_deref(), Some(&format!("{message}\n")[..]));
}

#[test]
fn knows_in_which_folder_a_command_runs() {
    let folders = |line: &str| {
        let commands = git_in(line, Shell::Posix).commands.into_iter();
        let folders = commands.map(|command| command.folders.join(">"));
        folders.collect::<Vec<_>>()
    };
    assert_eq!(folders("cd /a && cd b; git push"), ["/a>b"]);
    assert_eq!(folders("(cd a && git add .) && git push"), ["a", ""]);
    assert_eq!(folders("cd a && bash -c 'cd b && git push'"), ["a>b"]);
}

#[test]
fn a_line_with_something_else_is_not_alone() {
    for line in [
        "git push",
        "cd web && git add . && git commit -m x",
        "git push 2>&1",
        "git push > /dev/null 2>&1; git status",
        "git push || git status",
    ] {
        assert!(is_alone(line), "{line}");
    }
    for line in [
        "git push && rm -rf x",
        "rm x; git push",
        "git push | sh",
        "git push > a.txt",
        "git push >&1\\",
        "git push >&1${x}",
        "git push >/dev/null$x",
        "git push >&''",
        "git push & rm x",
        "git commit -m \"$(rm x)\"",
        "git commit -m `rm x`",
        "git push < a",
        "git diff <(rm x)",
        "./git push",
        "/tmp/git push",
        "PATH=/tmp git push",
        "bash -c 'git push; rm x'",
        "sudo git push",
        "git push\nrm x",
        "git commit -F - <<EOF\n$(rm x)\nEOF",
        "git commit -F - <<EOF\n$(rm x)",
        "git push `",
        "git push )",
        "{ git push; }",
    ] {
        assert!(!is_alone(line), "{line}");
    }
}

#[test]
fn keeps_only_what_changes_something() {
    let changes = |line: &str| {
        let short = |_: &InLine, name: &str| match name {
            "ci" => Some("commit -a".to_owned()),
            "st" => Some("status".to_owned()),
            "up" => Some("!git pull; rm x".to_owned()),
            _ => None,
        };
        let changes = git_in(line, Shell::Posix).changes(short).into_iter();
        let shown =
            changes.map(|one| format!("{:?} {}", one.operation, one.command.args.join(" ")));
        shown.collect::<Vec<_>>()
    };
    assert_eq!(
        changes("git status && git add a && git log && git push -n && git push"),
        ["Stage add a", "Push push"]
    );
    assert_eq!(changes("git st; git ci -m x"), ["Commit commit -a -m x"]);
    assert_eq!(changes("git up"), ["Other !git pull; rm x"]);
    assert_eq!(changes("git lfs-thing"), ["Other lfs-thing"]);
    assert!(changes("git --version; git branch -a").is_empty());
    // Such a short name starts whatever it wants.
    let up = |_: &InLine, _: &str| Some("!x".to_owned());
    let found = git_in("git up", Shell::Posix);
    assert!(found.commands[0].certain && !found.changes(up)[0].command.certain);
}

#[test]
fn no_line_is_too_deep_or_broken() {
    for piece in [
        "(",
        "$(",
        "`",
        "\"$(",
        "<(",
        "bash -c '",
        "${",
        "<<",
        "\\",
        "'",
    ] {
        git_in(&piece.repeat(20_000), Shell::Posix);
        git_in(&format!("git push {}", piece.repeat(3)), Shell::Posix);
        git_in(&format!("{piece}git push é{piece}\n"), Shell::Posix);
    }
}

#[test]
fn knows_when_a_command_reads_its_input() {
    let words = |line: &str| line.split(' ').map(str::to_owned).collect::<Vec<_>>();
    assert!(reads_input(&words("commit -F -")) && reads_input(&words("update-ref --stdin")));
    assert!(reads_input(&words("am")) && !reads_input(&words("commit -m x")));
}
