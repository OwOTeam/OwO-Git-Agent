use super::*;
use owo_git_domain::zone::Zone;

#[tokio::test]
async fn an_unconfirmed_send_keeps_the_slot_without_inventing_a_charge() {
    for (state, slots, entries) in [
        (TurnState::Reserved, 10, 0),
        (TurnState::Sent, 9, 0),
        (TurnState::Accepted, 9, 1),
    ] {
        let home = tempfile::tempdir().unwrap();
        let ws = Workspace::open(Home::isolated_in(home.path())).unwrap();
        let ask = Ask {
            id: "one".into(),
            asker: Asker {
                connection: "bridge".into(),
                name: None,
                agent: None,
            },
            agent: Agent::Codex,
            talk: "one".into(),
            title: String::new(),
            talk_tokens: None,
            question: "why?".into(),
            answer: None,
            state: State::Running,
            error: None,
            tokens: None,
            payer: PayerView::Unknown,
            cost: None,
            started_at: rfc3339(now()),
            ended_at: None,
        };
        let mut running = ws.begin_ask("project", ask, Deadline::after(30)).unwrap();
        running.started = state;
        if state == TurnState::Reserved {
            running
                .finish(&Err(EngineError::code("ask_version")))
                .unwrap();
        }
        drop(running);
        let view = History::open(&ws.ask_file("project")).unwrap().view();
        assert_eq!(view.left_this_hour, slots);
        if state == TurnState::Reserved {
            assert_eq!(view.asks[0].state, State::Failed);
            assert_eq!(view.asks[0].error.as_deref(), Some("ask_version"));
        }
        assert!(view.asks[0].cost.is_none() && view.asks[0].tokens.is_none());
        let usage = ws.usage(3, &Zone::fixed(0), true).unwrap();
        assert_eq!(usage.total.requests, entries);
    }
}
