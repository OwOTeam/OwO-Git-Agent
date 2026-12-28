use super::*;
use crate::store::Home;
use crate::workspace::requests::ToolTime;
use std::time::Duration;

#[tokio::test]
async fn timeout_stops_the_process_and_its_child_and_keeps_no_answer() {
    let home = tempfile::tempdir().unwrap();
    let folder = home.path();
    let ws = Workspace::open(Home::isolated_in(folder)).unwrap();
    let visitor = Visitor::new("one", "reader", "");
    let (time, end) = ToolTime::asking();
    let window = time.deadline(&ws, &visitor).await;
    assert_eq!(end.wall - window.wall, 180);
    let agent = Agent::Claude;
    let access = ws.start_reading("project", &visitor, Some(agent), "one", time);
    let record = folder.join("one.jsonl");
    std::fs::write(&record, "").unwrap();
    let program = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/agents/claude");
    let copy = CopyTurn {
        agent,
        program: &program,
        folder,
        record: &record,
        id: "one",
        prompt: "wait-copy",
        pushing: &Pushing::Refused {
            remotes: vec![],
            push_only: vec![],
        },
        verify: &|_| Ok(None),
        update: &|_, _| {},
    };
    let ask = Ask {
        id: "question".into(),
        asker: Asker::from(&visitor),
        agent,
        talk: "one".into(),
        title: String::new(),
        talk_tokens: None,
        question: copy.prompt.into(),
        answer: None,
        state: State::Running,
        error: None,
        tokens: None,
        payer: PayerView::Unknown,
        cost: None,
        started_at: rfc3339(now()),
        ended_at: None,
    };
    let mut running = ws.begin_ask("project", ask, Deadline::after(4)).unwrap();
    let result = answer(&access, copy, &mut running).await;
    running.finish(&result).unwrap();
    assert_eq!(result.unwrap_err().code, "ask_too_slow");
    for name in ["ask-pid", "ask-child-pid"] {
        let pid = std::fs::read_to_string(folder.join(name)).unwrap();
        tokio::time::timeout(Duration::from_secs(10), async {
            loop {
                let status = std::process::Command::new("ps")
                    .args(["-p", &pid, "-o", "stat="])
                    .output()
                    .unwrap();
                let text = String::from_utf8_lossy(&status.stdout);
                if text.trim().is_empty() || text.trim().starts_with('Z') {
                    break;
                }
                tokio::time::sleep(Duration::from_millis(20)).await;
            }
        })
        .await
        .unwrap();
    }
}
