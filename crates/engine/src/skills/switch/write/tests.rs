use super::super::super::agents::find_agent;
use super::*;

const CLAUDE: &str = ".claude/settings.json";

/// The text of a settings file after these switches, one after the other.
fn after(agent: &str, file: &str, text: &str, switches: &[(&str, bool)]) -> String {
    let home = tempfile::tempdir().unwrap();
    let path = home.path().join(file);
    std::fs::create_dir_all(path.parent().unwrap()).unwrap();
    std::fs::write(&path, text).unwrap();
    let agent = find_agent(agent).unwrap();
    for (name, enabled) in switches {
        write(agent, home.path(), None, name, Path::new("/x"), *enabled).unwrap();
    }
    std::fs::read_to_string(&path).unwrap()
}

#[test]
fn off_and_on_again_leaves_every_letter_as_it_was() {
    let texts = [
        "{\n  \"permissions\": { \"allow\": [\"Bash(ls)\", \"Read\"] },\n\n  \"n\": 1.50\n}\n",
        "{\r\n\t\"twice\": 1,\r\n\t\"twice\": 2\r\n}",
        "{\"a\":1,\"b\":[true,null]}",
        "{ \"skillOverrides\": { \"x\": \"off\" }, \"disabledSkills\": [\"x\"], \"skills\": { \"disabled\": [\"x\"] } }\n",
        // It was empty before, and not at the end. So it stays.
        "{\n  \"skillOverrides\": {},\n  \"disabledSkills\": [],\n  \"skills\": { \"disabled\": [] },\n  \"a\": 1\n}\n",
        // Two with the same key: without the last one, the first one would count.
        "{\"skillOverrides\":{\"x\":\"off\"},\"skillOverrides\":{},\"a\":1}",
        "{}\n",
    ];
    let files = [
        ("claude", CLAUDE),
        ("copilot", ".copilot/settings.json"),
        ("gemini", ".gemini/settings.json"),
    ];
    for (agent, file) in files {
        for text in texts {
            let off = after(agent, file, text, &[("demo", false)]);
            assert!(off.contains("demo"), "{agent}: {off}");
            let again = after(agent, file, &off, &[("demo", true)]);
            assert_eq!(again, text, "{agent}");
            // Several at once, and not in the same order.
            let steps = [("a1", false), ("b2", false), ("a1", true), ("b2", true)];
            assert_eq!(after(agent, file, text, &steps), text, "{agent}");
        }
    }
    let config = "# mine\nmodel = \"x\" # fast\n\n[tools]\na = [1,\n 2]\n";
    for (agent, file) in [
        ("codex", ".codex/config.toml"),
        ("grok", ".grok/config.toml"),
    ] {
        let off = after(agent, file, config, &[("demo", false)]);
        assert!(off.starts_with(config) && off.contains("demo"), "{off}");
        assert_eq!(after(agent, file, &off, &[("demo", true)]), config);
    }
}

#[test]
fn on_and_off_again_finds_its_place() {
    let text = "{\n  \"skillOverrides\": {\n    \"demo\": \"off\"\n  },\n  \"a\": 1\n}\n";
    let on = after("claude", CLAUDE, text, &[("demo", true)]);
    assert_eq!(on, "{\n  \"skillOverrides\": {},\n  \"a\": 1\n}\n");
    assert_eq!(after("claude", CLAUDE, &on, &[("demo", false)]), text);
}

#[test]
fn only_the_own_entry_is_written() {
    let text = "{\n  \"allow\": [\"a\", \"b\"],\n  \"n\": 1.50\n}\n";
    let off = after("claude", CLAUDE, text, &[("one", false), ("two", false)]);
    let entry = ",\n  \"skillOverrides\": {\n    \"one\": \"off\",\n    \"two\": \"off\"\n  }\n}\n";
    assert_eq!(off, text.replace("\n}\n", entry));
    // What is so already is not written again.
    assert_eq!(after("claude", CLAUDE, &off, &[("one", false)]), off);
    assert_eq!(after("claude", CLAUDE, text, &[("one", true)]), text);
    assert_eq!(
        after("gemini", ".gemini/settings.json", text, &[("one", true)]),
        text
    );
}

#[test]
fn what_is_not_understood_is_not_written() {
    let home = tempfile::tempdir().unwrap();
    let texts = [
        ("claude", CLAUDE, "{ // mine\n}"),
        ("claude", CLAUDE, "[]"),
        ("claude", CLAUDE, "{\"skillOverrides\": [\"demo\"]}"),
        // Without the second one, the first one would count.
        (
            "claude",
            CLAUDE,
            "{\"skillOverrides\": {\"demo\": \"on\", \"demo\": \"off\"}}",
        ),
        (
            "gemini",
            ".gemini/settings.json",
            "{\"skills\": [\"demo\"]}",
        ),
        (
            "gemini",
            ".gemini/settings.json",
            "{\"skills\": {\"disabled\": {\"demo\": 1}}}",
        ),
        ("grok", ".grok/config.toml", "skills = 1\n"),
    ];
    for (agent, file, text) in texts {
        let path = home.path().join(file);
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(&path, text).unwrap();
        let agent = find_agent(agent).unwrap();
        let error = write(agent, home.path(), None, "demo", Path::new("/x"), true);
        assert_eq!(
            error.unwrap_err().code,
            "skill_settings_unreadable",
            "{text}"
        );
        assert_eq!(std::fs::read_to_string(&path).unwrap(), text);
    }
}

#[test]
fn turning_on_what_was_never_off_makes_no_file() {
    let home = tempfile::tempdir().unwrap();
    for agent in ["claude", "copilot", "gemini", "codex", "grok"] {
        let agent = find_agent(agent).unwrap();
        write(agent, home.path(), None, "demo", Path::new("/x"), true).unwrap();
    }
    assert_eq!(std::fs::read_dir(home.path()).unwrap().count(), 0);
}
