//! Reads an entry of a directory. Everything in it may be missing or of another
//! kind; that is then as if it was not there. The README is dropped here.

use owo_git_domain::mcp_market::{Argument, Entry, Input, Package, Remote};
use serde_json::Value;

/// More than any real entry has.
const MOST_PARTS: usize = 200;
const OFFICIAL: &str = "io.modelcontextprotocol.registry/official";
const BY_PUBLISHER: &str = "io.modelcontextprotocol.registry/publisher-provided";

/// `None` if it does not even have a name.
pub fn read(value: &Value) -> Option<Entry> {
    let server = &value["server"];
    let name = server["name"].as_str()?;
    let state = &value["_meta"][OFFICIAL];
    // What the directory of GitHub adds. Others leave it out.
    let github = &server["_meta"][BY_PUBLISHER]["github"];
    Some(Entry {
        name: short(name),
        title: first(&[&server["title"], &github["displayName"]]),
        about: text(&server["description"]),
        version: text(&server["version"]),
        status: text(&state["status"]),
        published: text(&state["publishedAt"]),
        updated: first(&[&github["pushedAt"], &state["updatedAt"]]),
        source: text(&server["repository"]["url"]),
        website: text(&server["websiteUrl"]),
        licence: text(&github["license"]),
        stars: github["stargazerCount"].as_u64(),
        packages: list(&server["packages"], package),
        remotes: list(&server["remotes"], remote),
    })
}

/// Letters. The rules take no text that is nearly as long, so what is cut here
/// is refused there, or it is only looked at and says that it was cut.
const LONGEST_TEXT: usize = 10_000;

fn text(value: &Value) -> String {
    short(value.as_str().unwrap_or_default())
}

fn short(text: &str) -> String {
    text.chars().take(LONGEST_TEXT).collect()
}

fn first(values: &[&Value]) -> String {
    let texts = values.iter().map(|value| text(value));
    texts
        .into_iter()
        .find(|text| !text.is_empty())
        .unwrap_or_default()
}

/// Defaults and choices are sometimes numbers, or `true`.
fn plain(value: &Value) -> Option<String> {
    match value {
        Value::String(text) => Some(short(text)),
        Value::Bool(_) | Value::Number(_) => Some(value.to_string()),
        _ => None,
    }
}

fn list<T>(value: &Value, read: impl Fn(&Value) -> T) -> Vec<T> {
    let items = value.as_array().into_iter().flatten();
    items.take(MOST_PARTS).map(read).collect()
}

fn package(value: &Value) -> Package {
    Package {
        kind: text(&value["registryType"]),
        registry: text(&value["registryBaseUrl"]),
        name: text(&value["identifier"]),
        version: text(&value["version"]),
        transport: text(&value["transport"]["type"]),
        before: list(&value["runtimeArguments"], argument),
        after: list(&value["packageArguments"], argument),
        variables: list(&value["environmentVariables"], input),
    }
}

fn remote(value: &Value) -> Remote {
    Remote {
        transport: text(&value["type"]),
        url: text(&value["url"]),
        headers: list(&value["headers"], input),
        variables: named(&value["variables"]),
    }
}

fn argument(value: &Value) -> Argument {
    Argument {
        named: value["type"] == "named",
        hint: text(&value["valueHint"]),
        input: input(value),
    }
}

fn input(value: &Value) -> Input {
    Input {
        name: text(&value["name"]),
        about: text(&value["description"]),
        required: value["isRequired"] == true,
        secret: value["isSecret"] == true,
        switch: value["format"] == "boolean",
        value: plain(&value["value"]),
        default: plain(&value["default"]).unwrap_or_default(),
        choices: list(&value["choices"], |choice| {
            plain(choice).unwrap_or_default()
        }),
        variables: named(&value["variables"]),
    }
}

/// Here the names are the keys.
fn named(value: &Value) -> Vec<Input> {
    let items = value.as_object().into_iter().flatten().take(MOST_PARTS);
    let one = |(name, value): (&String, &Value)| Input {
        name: short(name),
        // Names inside of names are not a thing.
        variables: Vec::new(),
        ..input(value)
    };
    items.map(one).collect()
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;

    #[test]
    fn reads_what_the_directory_of_github_says() {
        let entry = read(&json!({
            "server": {
                "name": "io.github.example/demo",
                "description": "Reads tables",
                "version": "2.4.1",
                "repository": { "url": "https://github.com/example/demo", "source": "github" },
                "packages": [{
                    "registryType": "npm", "identifier": "@example/demo", "version": "2.4.1",
                    "transport": { "type": "stdio" },
                    "runtimeArguments": [{ "type": "positional", "value": "-y" }],
                    "packageArguments": [{ "type": "named", "name": "--port", "default": 80 }],
                    "environmentVariables": [{ "name": "DSN", "isSecret": true, "isRequired": true,
                        "value": "x{y}", "variables": { "y": { "description": "Y" } } }],
                }],
                "remotes": [{ "type": "sse", "url": "https://example.com" }],
                "_meta": { BY_PUBLISHER: { "github": {
                    "displayName": "Demo", "stargazerCount": 7, "license": "MIT License",
                    "pushedAt": "2026-12-26T10:51:19Z", "readme": "A long text" } } },
            },
            "_meta": { OFFICIAL: { "status": "active", "publishedAt": "2026-12-20T00:00:00Z" } },
        }));
        let entry = entry.unwrap();
        assert_eq!((entry.title.as_str(), entry.stars), ("Demo", Some(7)));
        assert_eq!(
            (entry.status.as_str(), entry.licence.as_str()),
            ("active", "MIT License")
        );
        let package = &entry.packages[0];
        assert_eq!(package.before[0].input.value.as_deref(), Some("-y"));
        assert!(package.after[0].named && package.after[0].input.default == "80");
        let variable = &package.variables[0];
        assert!(variable.secret && variable.required);
        assert_eq!(variable.variables[0].about, "Y");
        assert_eq!(entry.remotes[0].transport, "sse");
        assert!(!format!("{entry:?}").contains("A long text"));
    }

    #[test]
    fn keeps_no_text_that_is_longer_than_the_rules_take() {
        let long = "{".repeat(1_000_000);
        let value = json!({ "server": {
            "name": "a/b", "title": long, "description": long, "version": long,
            "repository": { "url": long }, "websiteUrl": long,
            "packages": [{
                "registryType": "npm", "identifier": long, "version": long,
                "runtimeArguments": [{ "type": "named", "name": long, "value": long }],
                "packageArguments": [{ "type": "positional", "valueHint": long, "default": long }],
                "environmentVariables": [{ "name": "A", "value": long, "choices": [long, long],
                    "variables": { &long: { "description": long } } }],
            }],
            "remotes": [{ "type": "streamable-http", "url": long,
                "headers": [{ "name": "X", "value": long }] }],
        } });
        let entry = read(&value).unwrap();
        // About twenty texts of at most ten thousand letters.
        assert!(format!("{entry:?}").len() < 400_000);
        let server = owo_git_domain::mcp_market::read(&entry).unwrap();
        assert!(server.ways.is_empty() && server.refusal.is_some());
    }

    #[test]
    fn takes_wrong_kinds_for_missing() {
        for odd in [
            json!(null),
            json!([]),
            json!("x"),
            json!({ "server": 7 }),
            json!({ "server": { "name": ["a/b"] } }),
        ] {
            assert!(read(&odd).is_none(), "{odd}");
        }
        let odd = json!({ "server": { "name": "a/b", "title": 1, "version": null, "packages": {},
            "remotes": [null, 3, "x"], "repository": "x", "_meta": [] }, "_meta": "x" });
        let entry = read(&odd).unwrap();
        assert!(entry.title.is_empty() && entry.packages.is_empty());
        assert_eq!(entry.remotes.len(), 3);
    }
}
