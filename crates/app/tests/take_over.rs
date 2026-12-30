//! A service closes its port before it has finished with its files. The next one
//! must wait for it, or there is none after an installation.
#![allow(clippy::unwrap_used)]

mod service;

use std::fs::File;
use std::net::TcpListener;
use std::process::{Child, Command, Stdio};
use std::time::Duration;

use service::wait_for;

struct Service(Child);

impl Drop for Service {
    fn drop(&mut self) {
        let _ = self.0.kill();
        let _ = self.0.wait();
    }
}

#[test]
fn a_service_waits_until_the_last_one_has_let_go() {
    let home = tempfile::tempdir().unwrap();
    let last = File::options()
        .create(true)
        .truncate(false)
        .write(true)
        .open(home.path().join("service.lock"))
        .unwrap();
    last.try_lock().unwrap();
    let port = TcpListener::bind("127.0.0.1:0")
        .unwrap()
        .local_addr()
        .unwrap()
        .port();
    let next = Command::new(env!("CARGO_BIN_EXE_owo-git-agent"))
        .args(["serve", "--port", &port.to_string()])
        .env("OWO_GIT_AGENT_HOME", home.path())
        .env_remove("OWO_GIT_AGENT_TASK_URL")
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
        .unwrap();
    let mut next = Service(next);

    std::thread::sleep(Duration::from_millis(1500));
    assert!(next.0.try_wait().unwrap().is_none(), "it gave up");
    let answers = || std::net::TcpStream::connect(("127.0.0.1", port)).ok();
    assert!(answers().is_none(), "two of them use the same files");

    drop(last);
    wait_for("the next service", answers);
}
