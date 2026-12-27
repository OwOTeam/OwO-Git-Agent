use std::path::PathBuf;

use super::super::super::agents::find_agent;
use super::*;

const CLAUDE: &str = ".claude/settings.json";

/// The folders of `file` one by one, as each system separates them.
fn below(home: &Path, file: &str) -> PathBuf {
    file.split('/')
        .fold(home.to_path_buf(), |path, part| path.join(part))
}

/// The text of a settings file after these switches, one after the other.
fn after(agent: &str, file: &str, text: &str, switches: &[(&str, bool)]) -> String {
    let home = tempfile::tempdir().unwrap();
    let path = below(home.path(), file);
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
        "{\n  \"a\": 1\n, \"b\": 2\n}\n",
        "{ \"skillOverrides\": { \"x\": \"off\" }, \"disabledSkills\": [\"x\"], \"skills\": { \"disabled\": [\"x\"] }, \"exclude\": [\"x\"] }\n",
        // It was empty before, and not at the end. So it stays.
        "{\n  \"skillOverrides\": {},\n  \"disabledSkills\": [],\n  \"skills\": { \"disabled\": [] },\n  \"exclude\": [],\n  \"a\": 1\n}\n",
        // Two with the same key: without the last one, the first one would count.
        "{\"skillOverrides\":{\"x\":\"off\"},\"skillOverrides\":{},\"a\":1}",
        "{}\n",
    ];
    let files = [
        ("claude", CLAUDE),
        ("copilot", ".copilot/settings.json"),
        ("gemini", ".gemini/settings.json"),
        ("antigravity", ".gemini/config/skills.json"),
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
}

const TOML: [(&str, &str); 2] = [
    ("codex", ".codex/config.toml"),
    ("grok", ".grok/config.toml"),
];

#[test]
fn off_and_on_again_leaves_every_letter_of_toml_as_it_was() {
    let texts = [
        "# mine\nmodel = \"x\" # fast\n\n[tools]\na = [1,\n 2]\n",
        "# mine\r\nmodel = \"x\"\r\n\r\n[tools]\r\na = [1,\r\n 2]\r\n",
        "model = \"x\"\n\n[tools]\na = 1",
        "model = \"x\"\r\n\r\n[tools]\r\na = 1",
        // Not every line ends in the same way, also within a text.
        "a = 1\nb = \"\"\"\r\nx\ny\"\"\"\r\n[tools]\nc = 1\n",
        // What stands at the end stays at the end.
        "a = 1\r\n\r\n# the end",
        "# only this\n",
    ];
    for (agent, file) in TOML {
        for text in texts {
            // Nothing to do, so nothing is written.
            assert_eq!(after(agent, file, text, &[("demo", true)]), text);
            let off = after(agent, file, text, &[("demo", false)]);
            assert!(off.contains("demo"), "{agent}: {off}");
            for line in text
                .split_inclusive('\n')
                .filter(|line| line.ends_with('\n'))
            {
                assert!(off.contains(line), "{agent}: {line:?} in {off:?}");
            }
            assert_eq!(off.ends_with('\n'), text.ends_with('\n'), "{off:?}");
            if text.matches('\n').count() == text.matches("\r\n").count() {
                assert!(!off.replace("\r\n", "").contains('\n'), "{off:?}");
            }
            assert_eq!(after(agent, file, &off, &[("demo", true)]), text, "{agent}");
            let steps = [("a1", false), ("b2", false), ("a1", true), ("b2", true)];
            assert_eq!(after(agent, file, text, &steps), text, "{agent}");
        }
    }
}

#[test]
fn a_list_of_the_user_keeps_its_form() {
    let file = ".grok/config.toml";
    let text = "[skills]\r\ndisabled = [\r\n  \"one\", # why\r\n  \"two\",\r\n]\r\nb = 1";
    let steps = [("demo", false), ("demo", true)];
    assert_eq!(after("grok", file, text, &steps), text);
    assert_eq!(after("grok", file, text, &[("one", false)]), text);
    // It was empty before, so it stays.
    let text = "[skills]\ndisabled = []\nb = 1\n";
    assert_eq!(after("grok", file, text, &steps), text);
    let text = "[skills]\ndisabled = [\"one\", \"two\"]\nb = 1\n";
    assert_eq!(
        after("grok", file, text, &[("one", true)]),
        "[skills]\ndisabled = [\"two\"]\nb = 1\n"
    );
}

/// Nobody can tell from the file afterwards what was there. It says the same.
#[test]
fn what_was_empty_can_look_different_afterwards() {
    let steps = [("demo", false), ("demo", true)];
    for (text, result) in [
        (
            "{\n  \"a\": 1,\n  \"skillOverrides\": {}\n}\n",
            "{\n  \"a\": 1\n}\n",
        ),
        ("{ }", "{}"),
        ("", "{}\n"),
    ] {
        assert_eq!(after("claude", CLAUDE, text, &steps), result);
    }
    for (agent, file) in TOML {
        assert_eq!(after(agent, file, "", &steps), "");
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
    let manifest = "{\n  \"entries\": [{ \"path\": \"shared\", \"exclude\": [\"keep\"] }],\n  \"inherits\": [{ \"path\": \"../base/skills.json\" }]\n}\n";
    let file = ".gemini/config/skills.json";
    let off = after("antigravity", file, manifest, &[("demo", false)]);
    assert_eq!(
        off,
        manifest.replace("\n}\n", ",\n  \"exclude\": [\n    \"demo\"\n  ]\n}\n")
    );
    assert_eq!(
        after("antigravity", file, &off, &[("demo", true)]),
        manifest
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
        (
            "antigravity",
            ".gemini/config/skills.json",
            "{\"exclude\": {\"demo\": 1}}",
        ),
        (
            "antigravity",
            ".gemini/config/skills.json",
            "{\"exclude\": \"demo\"}",
        ),
        ("grok", ".grok/config.toml", "skills = 1\n"),
    ];
    for (agent, file, text) in texts {
        let path = below(home.path(), file);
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
    for agent in [
        "claude",
        "copilot",
        "gemini",
        "antigravity",
        "codex",
        "grok",
    ] {
        let agent = find_agent(agent).unwrap();
        write(agent, home.path(), None, "demo", Path::new("/x"), true).unwrap();
    }
    assert_eq!(std::fs::read_dir(home.path()).unwrap().count(), 0);
}
