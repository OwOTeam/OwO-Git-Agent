//! Exercise the hook without starting the app or an agent. The local stand-in
//! can answer only the first question. It must not learn the command.

use std::net::TcpListener;

use super::*;
use crate::ledger::now;
use crate::store::write_json;
use owo_git_domain::programs::Program;

fn message(home: &Home, line: &str) -> Vec<u8> {
    json!({
        "hook_event_name": "PreToolUse", "tool_name": "Bash", "cwd": home.data,
        "tool_input": { "command": line }
    })
    .to_string()
    .into_bytes()
}

fn run(home: &Home, agent: Agent, line: &str) -> Option<String> {
    let clock = Clock::start(Duration::from_secs(3));
    decide(agent, home, &message(home, line)[..], &clock, false, false)
}

fn wants_git(home: &Home) {
    write_json(
        &home.config.join("held.json"),
        &json!({ "projects": ["p"] }),
    )
    .unwrap();
}

#[test]
fn idle_and_expired_signs_do_not_even_read_the_command() {
    // When neither wants a command, only the drain at the end reads it.
    struct Unread;
    impl Read for Unread {
        fn read(&mut self, _: &mut [u8]) -> std::io::Result<usize> {
            panic!("reading a command")
        }
    }
    let folder = tempfile::tempdir().unwrap();
    let home = Home::isolated_in(folder.path());
    let clock = Clock::start(Duration::from_secs(3));
    let idle = |agent| assert!(decide(agent, &home, Unread, &clock, false, false).is_none());
    idle(Agent::Claude);
    let port = 1;
    let mut signs = ReserveGates::default();
    signs
        .publish(&home, port, &[(Program::Claude, now())])
        .unwrap();
    idle(Agent::Claude);
    signs.close(&home);
}

#[test]
fn most_lines_are_not_even_sent() {
    let folder = tempfile::tempdir().unwrap();
    let home = Home::isolated_in(folder.path());
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    listener.set_nonblocking(true).unwrap();
    let port = listener.local_addr().unwrap().port();
    let mut signs = ReserveGates::default();
    let current = now() + 60;
    signs
        .publish(&home, port, &[(Program::Claude, current)])
        .unwrap();
    for line in [
        "git status",
        "git add a && git commit -m x",
        "git diff --stat",
    ] {
        assert!(run(&home, Agent::Claude, line).is_none());
    }
    for line in [
        "echo claude -p text",
        "env echo claude -p text",
        "claude --version",
        "npm test",
        "git commit -m 'claude -p example'",
        "bash -c 'echo claude --resume id'",
    ] {
        assert!(run(&home, Agent::Codex, line).is_none());
    }
    // Even when the caller has reached its line, a launch checks the target.
    for line in [
        "codex exec test",
        "env A=b nohup codex e test",
        "bash -lc 'agy -p test'",
    ] {
        assert!(run(&home, Agent::Claude, line).is_none());
    }
    let clock = Clock::start(Duration::from_secs(3));
    let input = message(&home, "npm test");
    assert!(decide(Agent::Claude, &home, &input[..], &clock, true, true).is_none());
    signs.close(&home);
    assert!(run(&home, Agent::Codex, "claude -p test").is_none());
    wants_git(&home);
    Gate::open(&home, port).unwrap();
    for line in [
        "npm test",
        "git status",
        "git diff | head",
        "echo 'git push'",
    ] {
        assert!(run(&home, Agent::Claude, line).is_none());
    }
    assert!(listener.accept().is_err());
    assert!(!home.data.join("missed-commands.jsonl").exists());
}

#[test]
fn without_a_confirmed_stop_the_agent_goes_on() {
    let folder = tempfile::tempdir().unwrap();
    let home = Home::isolated_in(folder.path());
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let port = listener.local_addr().unwrap().port();
    let mut signs = ReserveGates::default();
    signs
        .publish(&home, port, &[(Program::Claude, now() + 60)])
        .unwrap();
    drop(listener);
    assert!(run(&home, Agent::Claude, "npm test").is_none());
    assert!(!home.data.join("missed-commands.jsonl").exists());
}

/// Run up to one greeting. The fake server then closes the connection.
fn greeted(home: &Home, agent: Agent, line: &str, git: bool, answer: Value) -> Option<String> {
    ask_for(home, agent, agent.into(), line, git, answer)
}

fn ask_for(
    home: &Home,
    agent: Agent,
    target: Program,
    line: &str,
    git: bool,
    answer: Value,
) -> Option<String> {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let port = listener.local_addr().unwrap().port();
    let mut signs = ReserveGates::default();
    signs.publish(home, port, &[(target, now() + 60)]).unwrap();
    let gate = if git {
        wants_git(home);
        Gate::open(home, port).unwrap()
    } else {
        signs.sign(target).unwrap().gate.clone()
    };

    std::thread::scope(|scope| {
        let hook = scope.spawn(|| run(home, agent, line));
        listener.set_nonblocking(true).unwrap();
        let mut caller = loop {
            if let Ok((caller, _)) = listener.accept() {
                break caller;
            }
            assert!(!hook.is_finished(), "the hook did not ask");
            std::thread::sleep(Duration::from_millis(1));
        };
        caller.set_nonblocking(false).unwrap();
        let mut received = String::new();
        let mut byte = [0];
        while !received.ends_with("\r\n\r\n") {
            caller.read_exact(&mut byte).unwrap();
            received.push(char::from(byte[0]));
        }
        assert!(received.starts_with("GET /api/v1/agents/holds "));
        assert!(!received.contains(line) && !received.contains(&gate.answer));
        assert!(received.contains(&gate.key));
        let body = answer.to_string().replace("PROOF", &gate.answer);
        let size = body.len();
        write!(
            caller,
            "HTTP/1.1 200 OK\r\nContent-Length: {size}\r\n\r\n{body}"
        )
        .unwrap();
        drop(caller);
        hook.join().unwrap()
    })
}

#[test]
fn a_stranger_cannot_deny_and_a_real_service_must_still_say_stop() {
    let folder = tempfile::tempdir().unwrap();
    let home = Home::isolated_in(folder.path());
    let line = "npm test";
    for answer in [
        json!({ "proof": "stranger", "reason": "stop" }),
        json!({ "proof": "PROOF" }),
        json!({ "proof": "PROOF", "reason": "" }),
        json!({}),
    ] {
        assert!(greeted(&home, Agent::Claude, line, false, answer).is_none());
    }
    let no = json!({ "proof": "PROOF", "reason": "stop here" });
    for agent in [Agent::Claude, Agent::Codex] {
        for line in [line, "git status && npm test", "git add a && git push"] {
            let said = greeted(&home, agent, line, false, no.clone()).unwrap();
            let output: Value = serde_json::from_str(&said).unwrap();
            assert!(output.get("continue").is_none() && output.get("stopReason").is_none());
            let decision = &output["hookSpecificOutput"];
            assert_eq!(decision["permissionDecision"], "deny");
            assert_eq!(decision["permissionDecisionReason"], "stop here");
        }
    }
}

#[test]
fn saving_work_still_asks_for_git_permission() {
    let folder = tempfile::tempdir().unwrap();
    let home = Home::isolated_in(folder.path());
    // The usual Git key is sent, even though a reserve sign exists as well.
    let line = "git add a && git commit -m x";
    assert!(greeted(&home, Agent::Claude, line, true, json!({})).is_none());
}

#[test]
fn the_launched_agent_must_have_a_confirmed_stop_of_its_own() {
    let folder = tempfile::tempdir().unwrap();
    let home = Home::isolated_in(folder.path());
    for (caller, target, line) in [
        (
            Agent::Codex,
            Program::Claude,
            "claude -p --resume abc --fork-session 'review'",
        ),
        (
            Agent::Codex,
            Program::Claude,
            "env A=b nohup bash -lc 'claude --print review'",
        ),
        (Agent::Claude, Program::Codex, "codex exec review"),
        (
            Agent::Claude,
            Program::Codex,
            "bash -c 'env X=1 /bin/codex e review'",
        ),
        (
            Agent::Claude,
            Program::Codex,
            "git status && codex resume abc",
        ),
        (Agent::Codex, Program::Antigravity, "nohup agy -p review"),
        (
            Agent::Codex,
            Program::Claude,
            "agy -p first; claude --resume abc",
        ),
        (Agent::Codex, Program::Codex, "claude -p review; npm test"),
    ] {
        let no = json!({ "proof": "PROOF", "reason": target.name() });
        let said = ask_for(&home, caller, target, line, false, no).unwrap();
        let reply: Value = serde_json::from_str(&said).unwrap();
        assert_eq!(reply["hookSpecificOutput"]["permissionDecision"], "deny");
        assert_eq!(
            reply["hookSpecificOutput"]["permissionDecisionReason"],
            target.name()
        );
    }
    for answer in [
        json!({"proof": "PROOF"}),
        json!({"proof": "wrong", "reason": "deny"}),
    ] {
        assert!(
            ask_for(
                &home,
                Agent::Codex,
                Program::Claude,
                "claude -p review",
                false,
                answer
            )
            .is_none()
        );
    }
}

#[test]
fn only_the_subscription_in_use_needs_confirmation() {
    use Program::{Antigravity, Claude, Codex};
    let folder = tempfile::tempdir().unwrap();
    let home = Home::isolated_in(folder.path());
    let mut service = ReserveGates::default();
    let at = now() + 60;
    service
        .publish(&home, 7, &[(Claude, at), (Antigravity, at)])
        .unwrap();
    let signs = ReserveGates::find(&home).unwrap();
    let event = |agent, line| read(agent, &message(&home, line)).unwrap();
    for (agent, line, expected) in [
        (
            Agent::Codex,
            "claude -p --resume abc --fork-session review",
            Claude,
        ),
        (
            Agent::Codex,
            "env A=1 nohup bash -lc 'claude --print review'",
            Claude,
        ),
        (Agent::Codex, "bash -c 'agy -p review'", Antigravity),
        (Agent::Claude, "codex e review && npm test", Claude),
    ] {
        let held = event(agent, line);
        let reason = reserve_denial(&held, false, &signs, |sign| {
            let (target, proof) = service.answer(&sign.gate.key).unwrap();
            assert!(proof == sign.gate.answer);
            Some(target.name().to_owned())
        });
        assert_eq!(reason.as_deref(), Some(expected.name()), "{line}");
        assert!(reserve_denial(&held, false, &signs, |_| None).is_none());
    }
    for (agent, line) in [
        (Agent::Claude, "codex exec review"),
        (Agent::Claude, "env A=1 bash -c 'nohup codex resume abc'"),
        (Agent::Codex, "echo 'claude -p review'"),
        (Agent::Codex, "env echo claude -p review"),
        (Agent::Codex, "git commit -m 'mention claude --print'"),
    ] {
        let held = event(agent, line);
        assert!(reserve_denial(&held, false, &signs, |_| panic!("{line}")).is_none());
    }
    service.publish(&home, 7, &[(Codex, at)]).unwrap();
    let signs = ReserveGates::find(&home).unwrap();
    let held = event(Agent::Claude, "codex exec review");
    assert!(reserve_denial(&held, true, &signs, |_| Some("stop".into())).is_some());
    let own = event(Agent::Codex, "npm test");
    assert!(reserve_denial(&own, true, &signs, |_| panic!("mid-turn")).is_none());
}
