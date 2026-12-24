//! Reads what a skill says about itself: the head of its `SKILL.md`.

use std::collections::BTreeMap;

use serde::Serialize;

/// How a skill starts.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Trigger {
    /// The agent decides from the description; the user can also call it.
    #[default]
    Automatic,
    /// Like `Automatic`, but only while working on matching files.
    Paths,
    /// Only when the user calls it.
    User,
    /// Only by the agent; it is hidden from the user.
    Agent,
}

#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize)]
pub struct SkillInfo {
    pub name: String,
    pub description: String,
    pub when_to_use: Option<String>,
    pub author: Option<String>,
    pub version: Option<String>,
    pub license: Option<String>,
    pub compatibility: Option<String>,
    pub trigger: Trigger,
    pub paths: Vec<String>,
    /// What may follow the name when the user calls it.
    pub argument_hint: Option<String>,
    /// Tools the skill may use without asking.
    pub allowed_tools: Vec<String>,
}

/// `folder` is the name used when the file does not give one.
pub fn read_skill(text: &str, folder: &str) -> SkillInfo {
    let fields = head(text);
    let one = |names: &[&str]| {
        names
            .iter()
            .find_map(|name| fields.get(*name))
            .map(|value| value.join(" ").trim().to_owned())
            .filter(|value| !value.is_empty())
    };
    let list = |names: &[&str]| {
        let values = names.iter().find_map(|name| fields.get(*name));
        values.map(|values| split_list(values)).unwrap_or_default()
    };
    let flag = |name: &str| one(&[name]).map(|value| value.eq_ignore_ascii_case("true"));
    let paths = list(&["paths", "globs"]);
    SkillInfo {
        name: one(&["name"]).unwrap_or_else(|| folder.to_owned()),
        description: one(&["description"]).unwrap_or_default(),
        when_to_use: one(&["when_to_use", "when-to-use"]),
        // The specification has no field for these; `metadata` is the custom.
        author: one(&["metadata.author", "author"]),
        version: one(&["metadata.version", "version"]),
        license: one(&["license"]),
        compatibility: one(&["compatibility"]),
        trigger: if flag("disable-model-invocation") == Some(true) {
            Trigger::User
        } else if flag("user-invocable") == Some(false) {
            Trigger::Agent
        } else if paths.is_empty() {
            Trigger::Automatic
        } else {
            Trigger::Paths
        },
        paths,
        argument_hint: one(&["argument-hint"]),
        allowed_tools: list(&["allowed-tools"]),
    }
}

/// The text below the head.
pub fn body(text: &str) -> &str {
    let text = text.trim_start_matches('\u{feff}');
    let Some(rest) = text.strip_prefix("---") else {
        return text;
    };
    match rest.find("\n---") {
        Some(end) => rest[end + 4..].trim_start_matches('-').trim_start(),
        None => text,
    }
}

/// Reads the part of YAML that skills use: values, texts over several lines,
/// lists and one level below `metadata`. A strict reader would refuse many
/// real skills, for example because of a colon in a description.
fn head(text: &str) -> BTreeMap<String, Vec<String>> {
    let mut fields: BTreeMap<String, Vec<String>> = BTreeMap::new();
    let mut lines = text.trim_start_matches('\u{feff}').lines();
    if lines.next().map(str::trim_end) != Some("---") {
        return fields;
    }
    let mut parent = String::new();
    let mut current = String::new();
    // Inside a text that was announced with `|` or `>`, nothing is a key.
    let mut block = false;
    for line in lines.take_while(|line| line.trim_end() != "---") {
        let content = line.trim();
        let indented = line.starts_with([' ', '\t']);
        if content.is_empty() || (content.starts_with('#') && !block) {
            continue;
        }
        if indented && (block || content.starts_with("- ")) {
            let value = if block { content } else { plain(&content[2..]) };
            fields
                .entry(current.clone())
                .or_default()
                .push(value.to_owned());
            continue;
        }
        if !indented && content.starts_with("- ") {
            fields
                .entry(current.clone())
                .or_default()
                .push(plain(&content[2..]).to_owned());
            continue;
        }
        let pair = content.split_once(':').filter(|(key, value)| {
            let word = key
                .chars()
                .all(|c| c.is_ascii_alphanumeric() || matches!(c, '-' | '_' | '/' | '.'));
            let ended = value.is_empty() || value.starts_with([' ', '\t']);
            // Below a value, only `metadata` has keys of its own.
            word && ended && (!indented || parent == "metadata")
        });
        let Some((key, value)) = pair else {
            // The value goes on in the next line.
            if let Some(last) = fields.get_mut(&current) {
                last.push(plain(content).to_owned());
            }
            continue;
        };
        let value = value.trim();
        if indented {
            current = format!("{parent}.{key}");
        } else {
            parent = key.to_owned();
            current = key.to_owned();
        }
        block = matches!(value.chars().next(), Some('|' | '>')) && value.len() <= 3;
        let values = fields.entry(current.clone()).or_default();
        if !block && !value.is_empty() {
            values.push(plain(value).to_owned());
        }
    }
    fields
}

/// Removes quotation marks and a comment at the end.
fn plain(value: &str) -> &str {
    let value = value.trim();
    for mark in ['"', '\''] {
        if let Some(rest) = value.strip_prefix(mark) {
            return rest.strip_suffix(mark).unwrap_or(rest);
        }
    }
    value.split(" #").next().unwrap_or(value).trim_end()
}

/// `[a, b]`, `a, b`, `a b` or one per line. Blanks inside brackets belong to
/// a value: `Bash(git *)`.
fn split_list(values: &[String]) -> Vec<String> {
    let mut found = vec![String::new()];
    let mut depth = 0;
    for value in values {
        for letter in value.trim_matches(['[', ']']).chars() {
            match letter {
                '(' | '{' => depth += 1,
                ')' | '}' => depth -= 1,
                _ => {}
            }
            if depth <= 0 && matches!(letter, ',' | ' ') {
                found.push(String::new());
            } else if let Some(last) = found.last_mut() {
                last.push(letter);
            }
        }
        found.push(String::new());
    }
    found
        .iter()
        .map(|value| plain(value).to_owned())
        .filter(|value| !value.is_empty())
        .collect()
}

/// A name that is safe as a folder: the rule of the open specification, a
/// little wider for existing skills.
pub fn is_folder_name(name: &str) -> bool {
    (1..=64).contains(&name.len())
        && !name.starts_with(['.', '-'])
        && name
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || matches!(c, '-' | '_' | '.'))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_the_usual_styles() {
        let text = "---\nname: demo\ndescription: >-\n  First line: with colon,\n  second line. Use it when\n  asked.\nlicense: MIT # short\nmetadata:\n  author: \"Ann\"\n  version: '1.2'\nallowed-tools: Bash(git *), Read\n---\n\n# Body\n";
        let skill = read_skill(text, "folder");
        assert_eq!(skill.name, "demo");
        assert_eq!(
            skill.description,
            "First line: with colon, second line. Use it when asked."
        );
        assert_eq!(skill.author.as_deref(), Some("Ann"));
        assert_eq!(skill.version.as_deref(), Some("1.2"));
        assert_eq!(skill.license.as_deref(), Some("MIT"));
        assert_eq!(skill.allowed_tools, ["Bash(git *)", "Read"]);
        assert_eq!(skill.trigger, Trigger::Automatic);
        assert_eq!(body(text), "# Body\n");
    }

    #[test]
    fn tells_how_a_skill_starts() {
        let trigger = |line: &str| read_skill(&format!("---\n{line}\n---\n"), "x").trigger;
        assert_eq!(trigger("disable-model-invocation: true"), Trigger::User);
        assert_eq!(trigger("user-invocable: false"), Trigger::Agent);
        assert_eq!(trigger("paths:\n  - src/**\n  - \"*.rs\""), Trigger::Paths);
        assert_eq!(trigger("user-invocable: true"), Trigger::Automatic);
    }

    #[test]
    fn survives_unusual_files() {
        let plain_text = read_skill("# No head", "folder");
        assert_eq!(
            (plain_text.name.as_str(), plain_text.description.as_str()),
            ("folder", "")
        );
        assert_eq!(body("# No head"), "# No head");
        let open = read_skill("---\ndescription: Use when: always: yes", "x");
        assert_eq!(open.description, "Use when: always: yes");
        let windows = read_skill("\u{feff}---\r\nname: a\r\n---\r\nx", "f");
        assert_eq!(windows.name, "a");
        let list = read_skill("---\npaths: [\"a/*\", b]\n---", "f");
        assert_eq!(list.paths, ["a/*", "b"]);
    }

    #[test]
    fn folder_names_cannot_leave_the_folder() {
        assert!(is_folder_name("pdf") && is_folder_name("a.b_c-1"));
        for name in ["", "..", "a/b", "a\\b", ".git", "-x", "ü"] {
            assert!(!is_folder_name(name), "{name}");
        }
    }
}
