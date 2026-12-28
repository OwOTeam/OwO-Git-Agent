//! A conversation copy must never open the local tools, even if an agent
//! starts a configured bridge or hook in spite of its settings.

use std::ffi::OsString;
use std::process::ExitCode;

use owo_git_domain::codes;
use owo_git_engine::agents::ASK_COPY;

pub fn refuse(options: &[OsString]) -> Option<ExitCode> {
    std::env::var_os(ASK_COPY)?;
    if options
        .first()
        .is_some_and(|verb| verb == "agent-step" || verb == "agent-hold")
    {
        // Drain the pipe just like the normal hooks, without contacting the service.
        let _ = std::io::copy(&mut std::io::stdin().lock(), &mut std::io::sink());
        return Some(ExitCode::SUCCESS);
    }
    let code = codes::find("ask_nested");
    eprintln!("error: {} ({})", code.message, code.full());
    Some(ExitCode::FAILURE)
}
