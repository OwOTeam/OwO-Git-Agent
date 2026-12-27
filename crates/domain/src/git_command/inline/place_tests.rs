//! Where a command runs, and commands that are easy to miss. Whatever cannot be
//! known has to say so, because then the user is asked.

use super::*;

/// The folders in front, and the command. A `?` is not certain, a `!` is lost.
fn seen(shell: Shell, line: &str) -> Vec<String> {
    let commands = git_from(line, shell, Some("/home/me")).commands;
    let shown = commands.into_iter().map(|command| {
        let mark = match (command.lost, command.certain) {
            (true, _) => "!",
            (false, false) => "?",
            (false, true) => "",
        };
        let folders = command.folders.join(">");
        format!("{mark}{folders}:{}", command.args.join("|"))
    });
    shown.collect()
}

fn check(shell: Shell, lines: &[(&str, &[&str])]) {
    for (line, expected) in lines {
        assert_eq!(seen(shell, line), *expected, "{line}");
    }
}

#[test]
fn knows_the_folder_of_the_user() {
    let lines: [(&str, &[&str]); 14] = [
        ("git -C ~/shop push", &[":-C|/home/me/shop|push"]),
        ("git -C ~ push", &[":-C|/home/me|push"]),
        ("git -C \"$HOME/shop\" push", &[":-C|/home/me/shop|push"]),
        ("git -C ${HOME}/shop push", &[":-C|/home/me/shop|push"]),
        ("cd ~/shop && git push", &["/home/me/shop:push"]),
        ("cd ~/'my shop' && git push", &["/home/me/my shop:push"]),
        ("cd && git push", &["/home/me:push"]),
        ("cd a; cd ~; git push", &["/home/me:push"]),
        ("git add ~/x", &[":add|/home/me/x"]),
        // These are other folders, or names.
        ("git -C '~/shop' push", &[":-C|~/shop|push"]),
        ("cd ~other/shop && git push", &["!:push"]),
        (
            "git --git-dir=~/x/.git push",
            &["!:--git-dir=~/x/.git|push"],
        ),
        ("git add $HOMER", &["?:add|$HOMER"]),
        // Then it stands for something else.
        ("HOME=/tmp; cd ~/shop && git push", &["!:push"]),
    ];
    check(Shell::Posix, &lines);
    assert!(git_in("cd ~/shop && git push", Shell::Posix).commands[0].lost);
    // The shell would make several words of it.
    let found = git_from("git -C $HOME/x push", Shell::Posix, Some("/home/my name"));
    assert!(found.commands[0].lost);
}

#[test]
fn says_when_only_the_shell_knows_the_place() {
    let lines: [(&str, &[&str]); 24] = [
        ("git -C \"$ROOT\" push", &["!:-C|$ROOT|push"]),
        ("git --git-dir=\"$X\" push", &["!:--git-dir=$X|push"]),
        ("git $OPTIONS push", &["!:$OPTIONS|push"]),
        ("git \"$@\"", &["!:$@"]),
        ("cd \"$ROOT\" && git push", &["!:push"]),
        ("cd \"${ROOT}\" && git push", &["!:push"]),
        ("cd $(mktemp -d) && git init", &["!:init"]),
        ("bash -c \"cd ${ROOT} && git push\"", &["!:push"]),
        ("bash -c \"cd $(pwd) && git push\"", &["!:push"]),
        ("cd - && git push", &["!:push"]),
        ("cd /a; cd -; git push", &["!/a:push"]),
        ("for d in a b; do git -C $d push; done", &["!:-C|$d|push"]),
        ("true || cd /a; git push", &["!/a:push"]),
        ("GIT_DIR=/x/.git git push", &["!:push"]),
        ("export GIT_DIR=/x/.git; git push", &["!:push"]),
        ("GIT_WORK_TREE=/x; git add .", &["!:add|."]),
        ("env GIT_DIR=/x/.git git push", &["!:push"]),
        ("env -C /x git push", &["!:push"]),
        ("ls | xargs -I{} git -C {} push", &["!:-C|{}|push"]),
        // Here it is known again, or it has nothing to do with the place.
        ("cd \"$ROOT\"; cd /a && git push", &["/a:push"]),
        ("cd \"$ROOT\"; bash -c 'cd /a && git push'", &["/a:push"]),
        ("cd /a || exit 1; git push", &["?/a:push"]),
        ("if true; then cd web; fi; git add .", &["?web:add|."]),
        (
            "git -c user.name=\"$NAME\" commit",
            &["?:-c|user.name=$NAME|commit"],
        ),
    ];
    check(Shell::Posix, &lines);
}

#[test]
fn follows_every_way_to_another_folder() {
    let lines: [(&str, &[&str]); 9] = [
        ("pushd /a && git push", &["/a:push"]),
        ("pushd /a; git push; popd; git pull", &["/a:push", ":pull"]),
        ("cd /a; pushd b; popd; git push", &["/a:push"]),
        ("popd; git push", &["!:push"]),
        ("pushd; git push", &["!:push"]),
        ("pushd +1; git push", &["!:push"]),
        ("cd -P /a && git push", &["/a:push"]),
        ("cd -- a && git push", &["a:push"]),
        ("builtin cd /a && git push", &["/a:push"]),
    ];
    check(Shell::Posix, &lines);
    let lines: [(&str, &[&str]); 6] = [
        (
            "Set-Location C:\\code\\shop; git push",
            &["?C:\\code\\shop:push"],
        ),
        (
            "set-location -Path \"C:\\my shop\\\"; git push",
            &["?C:\\my shop\\:push"],
        ),
        (
            "Push-Location /a; git push; Pop-Location; git pull",
            &["?/a:push", "?:pull"],
        ),
        ("sl ~/shop; git push", &["?/home/me/shop:push"]),
        ("Set-Location $root; git push", &["!:push"]),
        ("$env:GIT_DIR = 'x'; git push", &["!:push"]),
    ];
    check(Shell::PowerShell, &lines);
}

#[test]
fn finds_what_another_program_starts() {
    let lines: [(&str, &[&str]); 21] = [
        ("bash <<'EOF'\ngit push\nEOF", &[":push"]),
        (
            "cd /a && sh -s <<'EOF'\ncd b\ngit push\nEOF",
            &["/a>b:push"],
        ),
        (
            "bash <<EOF\ngit push $X\nEOF\ngit pull",
            &["?:push|$X", ":pull"],
        ),
        ("cat <<'EOF' | bash\ngit push\nEOF", &[":push"]),
        ("bash <<< 'git push'", &[":push"]),
        ("echo 'git push' | sh", &["!:…"]),
        ("cat <<EOF\n$(git push)\nEOF", &["?:push"]),
        ("find . -name a -exec git add {} \\;", &["?:add|{}"]),
        (
            "find . -exec git add {} + -exec git push \\;",
            &["?:add|{}", "?:push"],
        ),
        ("find . -execdir git push \\;", &["!:push"]),
        ("find . -exec sh -c 'git push' \\;", &["?:push"]),
        ("env -S 'git push'", &["?:push"]),
        ("env -S'A=b git push'", &["?:push"]),
        ("env --split-string='git push'", &["?:push"]),
        ("ssh-agent bash -c 'git push'", &["?:push"]),
        ("watch 'git pull'", &["?:pull"]),
        ("flock /tmp/x git push", &["?:push"]),
        ("trap 'git push' EXIT", &["?:push"]),
        ("cmd /c \"cd C:\\a && git push\"", &["?C:\\a:push"]),
        ("powershell -NoProfile -Command \"git push\"", &["?:push"]),
        ("echo \"${X:-$(git push)}\"", &[":push"]),
    ];
    check(Shell::Posix, &lines);
    // Nothing of it runs.
    for line in [
        "cat <<'EOF'\n$(git push)\nEOF",
        "bash x.sh <<'EOF'\ngit push\nEOF",
        "git diff | head; echo git push | cat",
        "command -v git",
        "find . -name git",
        "echo done | sh",
    ] {
        let found = git_in(line, Shell::Posix).changes(|_, _| None);
        assert!(found.is_empty(), "{line}: {found:?}");
    }
}

#[test]
fn a_sign_that_was_misread_hides_nothing() {
    let lines: [(&str, &[&str]); 9] = [
        // Here `<<` counts, and nothing is a text.
        ("x=$((1 << 4))\ngit push", &[":push"]),
        ("(( x = 1 << 4 ))\ngit push", &[":push"]),
        ("echo $(( (1 << 2) << 4 )); git push", &[":push"]),
        ("((git push); true)", &[":push"]),
        // Nothing ends it, so nobody knows what the shell makes of the rest.
        ("cat <<EOF\ngit push", &["!:…"]),
        ("echo \"it's\" 'a; git push", &["!:…"]),
        ("echo \"${x:-it's}\" && git push && echo 'x'", &[":push"]),
        ("echo ${x; git push", &["!:…"]),
        ("echo `x; git push", &[":push", "!:…"]),
    ];
    check(Shell::Posix, &lines);
    // Without Git in it, it is of no interest.
    assert!(
        git_in("cat <<EOF\nabout github", Shell::Posix)
            .commands
            .is_empty()
    );
    let deep = format!("{}git push{}", "$(".repeat(50), ")".repeat(50));
    assert_eq!(seen(Shell::Posix, &deep), ["!:…"]);
    let mut line = "git push".to_owned();
    for _ in 0..6 {
        line = format!("eval {line}");
    }
    assert_eq!(seen(Shell::Posix, &line), ["!:…"]);
}

#[test]
fn powershell_has_other_signs() {
    let lines: [(&str, &[&str]); 11] = [
        ("Write-Host \"done`n\"; git push", &["?:push"]),
        ("\"done`n\"; git push", &["?:push"]),
        ("Write-Host 'C:\\a\\'; git push", &["?:push"]),
        ("cd \"C:\\a\\\"; git push", &["?C:\\a\\:push"]),
        (
            "if ($ok) { git push } else { git pull }",
            &["?:push", "?:pull"],
        ),
        ("1..3 | ForEach-Object { git push }", &["?:push"]),
        ("$out = git push 2>&1", &["?:push"]),
        ("$out=git push", &["?:push"]),
        (
            "& \"C:\\Program Files\\Git\\bin\\git.exe\" push",
            &["?:push"],
        ),
        (
            "git commit -m @'\nit's \"done\"\n'@; git push",
            &["?:commit|-m|it's \"done\"", "?:push"],
        ),
        ("<# it's #> git push `\n  origin", &["?:push|origin"]),
    ];
    check(Shell::PowerShell, &lines);
}

#[test]
fn a_message_that_nobody_can_read_is_a_command() {
    let found = git_in("{\"tool\":", Shell::Unknown);
    let [change] = &found.changes(|_, _| None)[..] else {
        panic!("one");
    };
    assert_eq!(change.operation, Operation::Other);
    assert!(change.command.lost);
}
