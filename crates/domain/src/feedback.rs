//! Prepares the public issue for both preview and submission.

use serde::{Deserialize, Serialize};

use crate::model::{Interface, Language};
use crate::secrets::{Care, Scanner};

const TITLE_LIMIT: usize = 240;
const FIELD_LIMIT: usize = 8_000;
// GitHub's published REST schema gives no length bounds. Stay within the
// limits observed in its issue validation, including the template itself.
const ISSUE_TITLE_LIMIT: usize = 256;
const ISSUE_BODY_LIMIT: usize = 65_536;

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Draft {
    kind: Kind,
    title: String,
    fields: Fields,
    impact: Option<Impact>,
    environment: Option<Environment>,
}

#[derive(Clone, Copy, Deserialize)]
#[serde(rename_all = "snake_case")]
enum Kind {
    Bug,
    Feature,
    Docs,
    Other,
}

#[derive(Default, Deserialize)]
#[serde(default, deny_unknown_fields)]
struct Fields {
    happened: String,
    reproduce: String,
    expected: String,
    wanted: String,
    example: String,
    workaround: String,
    location: String,
    problem: String,
    suggestion: String,
    content: String,
}

#[derive(Clone, Copy, Deserialize)]
#[serde(rename_all = "snake_case")]
enum Impact {
    DataLoss,
    Blocked,
    Minor,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Environment {
    version: String,
    build: String,
    interface: Interface,
    language: Language,
}

#[derive(Clone, Copy, Serialize)]
pub struct Platform {
    pub system: &'static str,
    pub arch: &'static str,
}

#[derive(Debug, PartialEq, Eq, Serialize)]
pub struct Issue {
    pub title: String,
    pub body: String,
    #[serde(skip)]
    pub label: &'static str,
}

/// Identifies a field without carrying any of its text.
#[derive(Debug, PartialEq, Eq)]
pub enum Invalid {
    Required(&'static str),
    TooLong(&'static str, usize),
    Secret(&'static str),
    Input,
}

pub fn prepare(draft: &Draft, platform: Platform) -> Result<Issue, Invalid> {
    let input = checked("title", &draft.title, true, TITLE_LIMIT)?.trim();
    if input.chars().any(char::is_control) {
        return Err(Invalid::Input);
    }
    let (prefix, label) = match draft.kind {
        Kind::Bug => ("[Bug] ", "bug"),
        Kind::Feature => ("[Feature] ", "enhancement"),
        Kind::Docs => ("[Docs] ", "documentation"),
        Kind::Other => ("", "question"),
    };
    let title = format!("{prefix}{input}");
    let mut sections = Vec::new();
    let fields = &draft.fields;
    let template: &[(&str, &str, &str, bool)] = match draft.kind {
        Kind::Bug => &[
            ("happened", "What happened", &fields.happened, true),
            ("reproduce", "Steps to reproduce", &fields.reproduce, true),
            ("expected", "Expected behavior", &fields.expected, false),
        ],
        Kind::Feature => &[
            ("wanted", "What would you like", &fields.wanted, true),
            ("example", "Example", &fields.example, true),
            (
                "workaround",
                "Current workaround",
                &fields.workaround,
                false,
            ),
        ],
        Kind::Docs => &[
            ("location", "Where", &fields.location, true),
            (
                "problem",
                "What is unclear or incorrect",
                &fields.problem,
                true,
            ),
            ("suggestion", "Suggested wording", &fields.suggestion, false),
        ],
        Kind::Other => &[("content", "Details", &fields.content, true)],
    };
    for (field, heading, value, required) in template {
        let value = checked(field, value, *required, FIELD_LIMIT)?;
        if !value.is_empty() {
            sections.push(format!("### {heading}\n\n{value}"));
        }
    }
    if matches!(draft.kind, Kind::Bug) {
        let impact = match draft.impact.ok_or(Invalid::Required("impact"))? {
            Impact::DataLoss => "Data loss or app won't open",
            Impact::Blocked => "A feature is unusable",
            Impact::Minor => "Minor issue",
        };
        sections.push(format!("### Impact\n\n{impact}"));
    }
    if let Some(environment) = &draft.environment {
        let line = environment.line(platform)?;
        sections.push(format!("### Version and system\n\n{line}"));
    }
    let body = sections.join("\n\n");
    within("title", &title, ISSUE_TITLE_LIMIT)?;
    within("body", &body, ISSUE_BODY_LIMIT)?;
    Ok(Issue { title, body, label })
}

fn checked<'a>(
    field: &'static str,
    value: &'a str,
    required: bool,
    limit: usize,
) -> Result<&'a str, Invalid> {
    within(field, value, limit)?;
    if value.trim().is_empty() {
        return if required {
            Err(Invalid::Required(field))
        } else {
            Ok("")
        };
    }
    // Scan only the selected template's fields. All other issue text is fixed
    // or restricted to the version, build and platform formats below.
    let mut scanner = Scanner::for_models(Care::Settings);
    if value.lines().any(|line| !scanner.line(line).is_empty()) {
        return Err(Invalid::Secret(field));
    }
    Ok(value)
}

fn within(field: &'static str, value: &str, limit: usize) -> Result<(), Invalid> {
    let length = value.chars().count();
    if length > limit {
        return Err(Invalid::TooLong(field, length - limit));
    }
    Ok(())
}

impl Environment {
    fn line(&self, platform: Platform) -> Result<String, Invalid> {
        let version = &self.version;
        let build = &self.build;
        let mut parts = version.split('.');
        let numeric_part = |part: &str| {
            (1..=4).contains(&part.len()) && part.bytes().all(|byte| byte.is_ascii_digit())
        };
        if !(0..3).all(|_| parts.next().is_some_and(numeric_part))
            || parts.next().is_some()
            || !is_build(build)
        {
            return Err(Invalid::Input);
        }
        let interface = match self.interface {
            Interface::Glass => "glass",
            Interface::Classic => "classic",
        };
        let language = match self.language {
            Language::English => "en",
            Language::Chinese => "zh-CN",
            Language::German => "de",
        };
        Ok(format!(
            "{version} (build {build}) · {} {} · {interface} · {language}",
            platform.system, platform.arch
        ))
    }
}

fn is_build(build: &str) -> bool {
    if build == "dev" {
        return true;
    }
    let (time, commit) = build
        .split_once('-')
        .map_or((build, None), |(time, commit)| (time, Some(commit)));
    time.len() == 12
        && time.bytes().all(|byte| byte.is_ascii_digit())
        && commit.is_none_or(|commit| {
            let commit = commit.strip_suffix('+').unwrap_or(commit);
            (7..=40).contains(&commit.len()) && commit.bytes().all(|byte| byte.is_ascii_hexdigit())
        })
}

#[cfg(test)]
mod tests;
