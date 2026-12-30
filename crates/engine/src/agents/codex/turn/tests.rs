use super::*;
use owo_git_domain::task::Outcome;

fn told(run: &mut Run, method: &str, params: Value) -> Vec<Event> {
    run.read(&json!({ "method": method, "params": params })).0
}

#[test]
fn follows_a_turn() {
    let mut run = Run::default();
    told(&mut run, "turn/started", json!({ "turn": { "id": "t1" } }));
    assert_eq!(run.turn.as_deref(), Some("t1"));
    let command =
        json!({ "id": "c", "type": "commandExecution", "command": "ls", "status": "declined" });
    assert_eq!(
        told(&mut run, "item/started", json!({ "item": command })),
        [Event::Tool {
            id: "c".into(),
            name: "command".into(),
            about: "ls".into(),
            display: None
        }]
    );
    assert_eq!(
        told(&mut run, "item/completed", json!({ "item": command })),
        [Event::ToolEnded {
            id: "c".into(),
            outcome: Outcome::Refused,
            output: None
        }]
    );
    let said = json!({ "id": "m", "type": "agentMessage", "text": "Hello" });
    assert!(told(&mut run, "item/started", json!({ "item": said })).is_empty());
    assert_eq!(
        told(&mut run, "item/completed", json!({ "item": said })),
        [Event::Text("Hello".into())]
    );
    let turn = json!({ "turn": { "id": "t1", "status": "interrupted" } });
    assert_eq!(
        told(&mut run, "turn/completed", turn),
        [Event::Ended(End::Stopped)]
    );
    assert_eq!(run.turn, None);
}

#[test]
fn a_request_names_the_files_and_is_answered_under_its_own_id() {
    let mut run = Run::default();
    let change = json!({ "id": "f", "type": "fileChange", "changes": [{ "path": "a.rs" }, { "path": "b.rs" }] });
    told(&mut run, "item/started", json!({ "item": change }));
    let request = json!({ "id": 7, "method": "item/fileChange/requestApproval", "params": { "itemId": "f" } });
    let (events, answered) = run.read(&request);
    assert_eq!(answered, None);
    assert_eq!(
        events,
        [Event::Asks {
            id: "7".into(),
            name: "edit".into(),
            about: "a.rs, b.rs".into(),
            display: None
        }]
    );
    let waiting = run.waiting.remove("7").unwrap();
    assert_eq!(
        answer(&waiting, false),
        json!({ "id": 7, "result": { "decision": "decline" } })
    );
}

#[test]
fn a_stop_that_comes_too_early_is_not_lost() {
    let mut run = Run {
        stopping: true,
        ..Run::default()
    };
    let started = json!({ "method": "turn/started", "params": { "turn": { "id": "t" } } });
    let (_, answered) = run.read(&started);
    assert_eq!(answered.unwrap()["params"]["turnId"], "t");
    let over = json!({ "id": "stop", "error": { "message": "no turn" } });
    assert_eq!(run.read(&over), (Vec::new(), None));
}

#[test]
fn refuses_what_it_does_not_know() {
    let request = json!({ "id": "x", "method": "item/tool/requestUserInput", "params": {} });
    let (events, answered) = Run::default().read(&request);
    assert!(events.is_empty());
    assert_eq!(answered.unwrap()["error"]["code"], -32601);
}
