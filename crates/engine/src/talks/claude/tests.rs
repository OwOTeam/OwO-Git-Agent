use super::*;
use serde_json::json;

fn talk(lines: &[Value]) -> Talk {
    let mut reader = Reader::default();
    for line in lines {
        let text = line.to_string();
        assert!(is_useful(&text), "{text}");
        reader.take(serde_json::from_str(&text).unwrap());
    }
    reader.finish("x").unwrap()
}

fn user(at: &str, text: &str) -> Value {
    json!({ "parentUuid": null, "type": "user", "timestamp": at, "cwd": "/a", "message": { "content": text } })
}

fn assistant(at: &str, stop: &str, blocks: Value) -> Value {
    json!({ "parentUuid": null, "type": "assistant", "timestamp": at,
        "message": { "content": blocks, "stop_reason": stop } })
}

fn plan(input: Value) -> Value {
    json!([{ "type": "tool_use", "name": "mcp__ccd_turn__update_plan", "input": input }])
}

fn steps(ask: &Ask) -> Vec<(&str, bool)> {
    let steps = ask.steps.iter();
    steps.map(|step| (step.text.as_str(), step.done)).collect()
}

#[test]
fn reads_requests_closing_words_and_the_title() {
    let talk = talk(&[
        user("1", "fix it"),
        assistant(
            "2",
            "tool_use",
            json!([{ "type": "text", "text": "Looking" }]),
        ),
        assistant(
            "3",
            "end_turn",
            json!([{ "type": "text", "text": "Fixed" }]),
        ),
        json!({ "type": "ai-title", "aiTitle": "Guess" }),
        json!({ "type": "custom-title", "customTitle": "[done] Fix" }),
        user("4", "<task-notification>x</task-notification>"),
        user("5", "thanks"),
    ]);
    assert_eq!(
        (talk.title.as_str(), talk.updated_at.as_str()),
        ("[done] Fix", "5")
    );
    let requests = talk
        .requests
        .iter()
        .map(|ask| (ask.text.as_str(), ask.reply.as_str()));
    assert_eq!(
        requests.collect::<Vec<_>>(),
        [("fix it", "Fixed"), ("thanks", "")]
    );
}

#[test]
fn names_the_model_that_answered_last() {
    let answer = |model: &str| json!({ "type": "assistant", "timestamp": "2", "message": { "model": model } });
    let mut side = answer("claude-haiku-5-5");
    side["isSidechain"] = json!(true);
    let lines = [user("1", "go"), answer("claude-opus-5-6"), side];
    let failed = [answer("<synthetic>")];
    assert_eq!(
        talk(&[&lines[..], &failed].concat()).model,
        "claude-opus-5-6"
    );
    assert_eq!(talk(&lines[..1]).model, "");
}

#[test]
fn follows_the_task_list() {
    let items = json!({ "items": [
        { "content": "a", "status": "in_progress" }, { "content": "b", "status": "pending" }] });
    let start = [user("1", "go"), assistant("2", "tool_use", plan(items))];
    let open = talk(&start);
    assert_eq!(steps(&open.requests[0]), [("a", false), ("b", false)]);
    let next = assistant("3", "tool_use", plan(json!({ "advance": true })));
    let end = assistant("4", "end_turn", json!([{ "type": "text", "text": "ok" }]));
    // The last step still runs when the answer ends, and counts as done.
    let done = talk(&[&start[..], &[next, end.clone()]].concat());
    assert_eq!(steps(&done.requests[0]), [("a", true), ("b", true)]);
    let left = talk(&[&start[..], std::slice::from_ref(&end)].concat());
    assert_eq!(steps(&left.requests[0]), [("a", false), ("b", false)]);
    // An answer of two lines ends twice, and the next request has no list.
    let next = assistant("3", "tool_use", plan(json!({ "advance": true })));
    let thought = assistant("4", "end_turn", json!([{ "type": "thinking" }]));
    let more = [next, thought, end.clone(), user("5", "thanks"), end];
    let both = talk(&[&start[..], &more].concat());
    assert_eq!(steps(&both.requests[0]), [("a", true), ("b", true)]);
    assert_eq!(steps(&both.requests[1]), []);
}

#[test]
fn keeps_proposals_but_not_tasks_the_user_ordered() {
    let offer = |kind: &str| {
        json!([{ "type": "tool_use", "name": "mcp__ccd_session__start_session",
        "input": { "title": kind, "initiation": kind, "background": "why" } }])
    };
    let talk = talk(&[
        user("1", "go"),
        assistant("2", "tool_use", offer("own_initiative")),
        assistant("3", "tool_use", offer("user_asked")),
    ]);
    assert_eq!(talk.offers.len(), 1);
    assert_eq!(talk.offers[0].note, "why");
}

#[test]
fn skips_the_bulk_of_a_file() {
    for line in [
        r#"{"type":"api-request-blob","message":"x"}"#,
        r#"{"parentUuid":"1","message":{"content":[{"type":"tool_result","content":"x"}]}}"#,
    ] {
        assert!(!is_useful(line), "{line}");
    }
    assert_eq!(
        folder_name(Path::new("/home/me/my_app.x")),
        "-home-me-my-app-x"
    );
}

#[test]
fn notes_what_can_be_found_again_in_a_copy() {
    let mut asked = user("1", "fix it");
    asked["uuid"] = json!("u1");
    let part = |at: &str, block: Value| {
        let mut line = assistant(at, "tool_use", json!([block]));
        line["message"]["id"] = json!("m1");
        line
    };
    let call =
        |name: &str, input: Value| json!({ "type": "tool_use", "name": name, "input": input });
    let looks = part("3", call("Bash", json!({ "command": "git status" })));
    let words = part("2", json!({ "type": "text", "text": "Looking" }));
    let letter = "<cross-session-message from=\"local_x\">Go on</cross-session-message>";
    let mut failed = assistant("6", "stop_sequence", json!([]));
    failed["isApiErrorMessage"] = json!(true);
    // The id of an error can be there twice, but not at the same time.
    let mut again = failed.clone();
    again["message"]["id"] = json!("e");
    again["timestamp"] = json!("7");
    let start = [asked, words, looks, user("5", letter), failed, again];
    let marks = |talk: &Talk| -> Vec<(String, String, String, bool)> {
        let trail = talk.course.trail.iter();
        trail
            .map(|mark| {
                (
                    mark.id.clone(),
                    mark.at.clone(),
                    mark.until.clone(),
                    mark.changes,
                )
            })
            .collect()
    };
    let is = |id: &str, at: &str, until: &str, changes: bool| {
        (id.to_owned(), at.to_owned(), until.to_owned(), changes)
    };
    let found = talk(&start);
    let trail = &found.course.trail;
    assert_eq!(
        marks(&found),
        [
            is("u1", "1", "1", false),
            is("m1", "2", "3", false),
            is("5", "5", "5", false),
            is("6", "6", "6", false),
            is("e 7", "7", "7", false)
        ]
    );
    assert_eq!(trail[3].kind, Kind::Answered { done: false });
    let edits = part("4", call("Edit", json!({ "file_path": "/a/b" })));
    let found = talk(&[&start[..3], &[edits]].concat());
    assert_eq!(marks(&found)[1], is("m1", "2", "4", true));
}
