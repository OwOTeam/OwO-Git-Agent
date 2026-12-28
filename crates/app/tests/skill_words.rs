//! The skill for users names tools and messages of the program. They have to
//! be the real ones, or agents wait for something that never comes.

use owo_git_engine::workspace::{TOOLS, Tool};

const SKILL: &str = include_str!("../../../skills/work-with-owo-git-agent/SKILL.md");
const GIT: &str = include_str!("../../../skills/work-with-owo-git-agent/references/git.md");

#[test]
fn tools_have_their_real_names() {
    for tool in TOOLS {
        let name = format!("`{}`", tool.name);
        assert!(SKILL.contains(&name), "{name} is missing");
    }
}

/// The window says what an agent looks at. Without a text it would show a key.
#[test]
fn tools_have_words_in_the_window() {
    let texts = include_str!("../../../web/src/i18n/en.json");
    let looked = include_str!("../../../web/src/features/chats/Looked.tsx");
    for Tool { name, .. } in TOOLS {
        for key in ["visits.what_", "looked."] {
            assert!(texts.contains(&format!("\"{key}{name}\":")), "{key}{name}");
        }
        assert!(looked.contains(&format!("'{name}'")), "{name}");
    }
}

/// How an agent recognizes what became of its request.
#[test]
fn answers_to_a_request_are_the_real_ones() {
    let git = include_str!("../../../skills/work-with-owo-git-agent/references/git.md");
    let words = include_str!("../../engine/src/workspace/requests/words.rs");
    let local = include_str!("../../domain/src/codes/local.rs");
    assert!(SKILL.contains("`request_git`") && git.contains("`request_git`"));
    for message in [
        "Done. The user agreed.",
        "The user agreed, but Git could not do it.",
        "The user looked at it and said no.",
        "Nobody answered in time.",
        "The user does not want this agent to ask",
    ] {
        assert!(git.contains(&format!("| `{message}` |")), "{message}");
        assert!(
            words.contains(message) || local.contains(message),
            "{message}"
        );
    }
}

#[test]
fn messages_are_the_real_ones() {
    let guard = include_str!("../src/guard.rs");
    let handshake = include_str!("../../engine/src/hold/service.rs");
    for message in [
        "The user is still looking at a preview of this command.",
        "OwO! Git Agent does not answer, so nothing was changed.",
    ] {
        assert!(
            guard.contains(message) && GIT.contains(message),
            "{message}"
        );
    }
    let denied = "The sandbox or network policy denied access to the local Git approval service.";
    assert!(
        handshake.contains(denied) && GIT.contains(denied),
        "{denied}"
    );
    let kept = include_str!("../../engine/src/git/rehearse/ignored.rs");
    for message in [
        "This would replace files that Git ignores, ",
        "This would delete files that Git ignores, ",
    ] {
        assert!(kept.contains(message) && GIT.contains(message), "{message}");
    }
    let bridge = include_str!("../src/bridge.rs");
    let codes = include_str!("../../domain/src/codes/project.rs");
    let local = include_str!("../../domain/src/codes/local.rs");
    for (source, message) in [
        (bridge, "OwO! Git Agent is not running"),
        (codes, "The project allows only local models"),
        (local, "The user has paused the tools for agents"),
    ] {
        assert!(
            source.contains(message) && SKILL.contains(message),
            "{message}"
        );
    }
}
