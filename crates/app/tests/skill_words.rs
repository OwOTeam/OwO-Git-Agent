//! The skill for users names tools and messages of the program. They have to
//! be the real ones, or agents wait for something that never comes.

use owo_git_engine::workspace::TOOLS;

const SKILL: &str = include_str!("../../../skills/work-with-owo-git-agent/SKILL.md");
const GIT: &str = include_str!("../../../skills/work-with-owo-git-agent/references/git.md");

#[test]
fn tools_have_their_real_names() {
    for tool in TOOLS {
        let name = format!("`{}`", tool.name);
        assert!(SKILL.contains(&name), "{name} is missing");
    }
}

#[test]
fn messages_are_the_real_ones() {
    let guard = include_str!("../src/guard.rs");
    for message in [
        "The user is still looking at a preview of this command.",
        "OwO! Git Agent does not answer, so nothing was changed.",
    ] {
        assert!(
            guard.contains(message) && GIT.contains(message),
            "{message}"
        );
    }
    let wishes = include_str!("../../engine/src/workspace/tasks/wishes.rs");
    for message in [
        "This would replace files that Git ignores, ",
        "This would delete files that are in no commit and no backup: ",
        "This reaches the project without being in one of its folders, ",
    ] {
        assert!(
            wishes.contains(message) && GIT.contains(message),
            "{message}"
        );
    }
    let bridge = include_str!("../src/bridge.rs");
    let codes = include_str!("../../domain/src/codes/project.rs");
    for (source, message) in [
        (bridge, "OwO! Git Agent is not running"),
        (codes, "The project allows only local models"),
    ] {
        assert!(
            source.contains(message) && SKILL.contains(message),
            "{message}"
        );
    }
}
