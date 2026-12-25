//! `owo-git-agent queue`: heavy work waits for its turn. What this program has
//! to say goes to the standard error, so the output stays that of the command.

use std::ffi::OsString;
use std::path::Path;
use std::process::Stdio;
use std::time::Duration;

use clap::{Args, Subcommand, ValueEnum};
use owo_git_domain::queue::{Importance, Queue, Ticket, Who};
use owo_git_engine::queue::{Line, Notice, Outlook, Request, Stop, program};
use owo_git_engine::store::Home;
use owo_git_engine::{EngineError, Result};
use tokio::process::Command;

#[derive(Args)]
#[command(args_conflicts_with_subcommands = true)]
pub struct Options {
    #[command(subcommand)]
    action: Option<Action>,
    /// How much others need the result.
    #[arg(long, value_enum, default_value_t = Level::Normal)]
    importance: Level,
    /// Ends the command after so many minutes. 0 means never.
    #[arg(long, value_name = "MINUTES", default_value_t = 120.0)]
    limit: f64,
    /// The command, after `--`. It runs here, with this input and output.
    #[arg(last = true, value_name = "COMMAND")]
    words: Vec<OsString>,
}

#[derive(Subcommand)]
enum Action {
    /// Show what runs, what waits, and about how long. The same as `queue`.
    List,
    /// Take commands of this folder out of the line.
    Cancel {
        /// Number from the list. Without it, everything that still waits.
        number: Option<u64>,
    },
}

#[derive(Clone, Copy, ValueEnum)]
enum Level {
    /// The user has asked for exactly this.
    Asked,
    /// Others cannot go on without it.
    Blocking,
    Normal,
    /// Whenever nothing else waits.
    Later,
}

impl From<Level> for Importance {
    fn from(level: Level) -> Self {
        match level {
            Level::Asked => Importance::Asked,
            Level::Blocking => Importance::Blocking,
            Level::Normal => Importance::Normal,
            Level::Later => Importance::Later,
        }
    }
}

/// Returns what this program should end with.
pub async fn run(options: Options) -> Result<i32> {
    let line = Line::of(&Home::locate()?);
    match options.action {
        Some(Action::Cancel { number }) => cancel(&line, number).await?,
        Some(Action::List) => list(&line)?,
        None if options.words.is_empty() => list(&line)?,
        None => return start(&line, options).await,
    }
    Ok(0)
}

async fn start(line: &Line, options: Options) -> Result<i32> {
    let request = Request {
        folder: std::env::current_dir()?,
        importance: options.importance.into(),
        who: who(),
        words: options.words,
    };
    // What is no length of time, such as a negative number, is no limit.
    let limit = Duration::try_from_secs_f64(options.limit * 60.0).ok();
    let limit = limit.filter(|limit| !limit.is_zero());
    let command = || {
        let mut command = Command::new(program(&request.words[0]));
        command
            .args(&request.words[1..])
            .stdin(Stdio::inherit())
            .stdout(Stdio::inherit())
            .stderr(Stdio::inherit());
        command
    };
    let ending = line.run(&request, limit, command, |notice| {
        eprintln!("owo-git-agent: {}", said(&notice));
    });
    Ok(ending.await?.code)
}

/// Agents mark the shells they open.
fn who() -> Who {
    let has = |name: &str| std::env::var_os(name).is_some();
    if has("CLAUDECODE") {
        Who::Claude
    } else if has("CODEX_THREAD_ID") || has("CODEX_SANDBOX") {
        Who::Codex
    } else {
        Who::Terminal
    }
}

fn said(notice: &Notice) -> String {
    match notice {
        Notice::NotQueued(error) => {
            let code = owo_git_domain::codes::find(error.code);
            let detail = [": ", &error.detail].concat();
            let detail = if error.detail.is_empty() { "" } else { &detail };
            format!(
                "running without the queue. {} ({}){detail}",
                code.message,
                code.full()
            )
        }
        Notice::Inside => "already has its turn, running at once".to_owned(),
        Notice::Waits(outlook) => format!(
            "number {} in the queue, {}",
            outlook.id,
            prospect(outlook, "waiting for")
        ),
        Notice::Starts { waited } => format!("starting after {}", length(*waited)),
        Notice::Stopped(Stop::Cancelled) => "taken out of the queue".to_owned(),
        Notice::Stopped(Stop::Outdated) => {
            "not run: the same command was asked for again, for a newer commit".to_owned()
        }
        Notice::TimedOut(limit) => format!(
            "ended, because it took longer than {}. `--limit` changes that",
            length(limit.as_secs() as i64)
        ),
        Notice::CannotStart(error) => format!("the command cannot be started: {error}"),
    }
}

fn prospect(outlook: &Outlook, waits_for: &str) -> String {
    let others = match outlook.ahead {
        0 => "next".to_owned(),
        1 => format!("{waits_for} 1 other"),
        more => format!("{waits_for} {more} others"),
    };
    match outlook.starts_in {
        Some(0) => format!("{others}, starts soon"),
        Some(seconds) => format!("{others}, about {}", length(seconds)),
        None => format!("{others}, the queue is paused"),
    }
}

/// For people: nobody needs the seconds of an hour.
fn length(seconds: i64) -> String {
    match seconds {
        ..60 => format!("{seconds} s"),
        60..3600 => format!("{} min", (seconds + 30) / 60),
        _ => format!("{} h {} min", seconds / 3600, seconds % 3600 / 60),
    }
}

fn list(line: &Line) -> Result<()> {
    let (queue, outlook) = line.look()?;
    print!("{}", table(&queue, &outlook, now()));
    Ok(())
}

fn table(queue: &Queue, outlook: &[Outlook], now: i64) -> String {
    if queue.tickets.is_empty() {
        return "Nothing runs and nothing waits.\n".to_owned();
    }
    let mut text = String::new();
    for ticket in &queue.tickets {
        let Some(started) = ticket.started_at else {
            continue;
        };
        let mut state = format!("running for {}", length((now - started).max(0)));
        if let Some(expected) = ticket.expected {
            state.push_str(&format!(" of about {}", length(expected)));
        }
        text.push_str(&entry(ticket, &state));
    }
    for one in outlook {
        if let Some(ticket) = queue.find(one.id) {
            text.push_str(&entry(ticket, &prospect(one, "waits for")));
        }
    }
    text
}

fn entry(ticket: &Ticket, state: &str) -> String {
    let place = match &ticket.branch {
        Some(branch) => format!("{} ({branch})", ticket.project),
        None => ticket.project.clone(),
    };
    let who = match ticket.who {
        Who::Terminal => "terminal",
        Who::Claude => "Claude Code",
        Who::Codex => "Codex",
        Who::Check => "check of a task",
    };
    let level = match ticket.importance {
        Importance::Asked => ", asked for",
        Importance::Blocking => ", blocking",
        Importance::Normal => "",
        Importance::Later => ", later",
    };
    format!(
        "{:>4}  {state}{level}\n      {}\n      {place}, {who}\n",
        ticket.id, ticket.command
    )
}

/// Only what belongs to this folder: another one may be somebody else's work.
async fn cancel(line: &Line, number: Option<u64>) -> Result<()> {
    let own = Request {
        folder: std::env::current_dir()?,
        words: Vec::new(),
        importance: Importance::Normal,
        who: Who::Terminal,
    };
    let own = own.root().await;
    let (queue, _) = line.look()?;
    let is_own = |ticket: &Ticket| Path::new(&ticket.folder) == own;
    let chosen: Vec<u64> = match number {
        Some(id) => {
            let gone = || EngineError::new("queue_gone", id.to_string());
            let ticket = queue.find(id).ok_or_else(gone)?;
            if !is_own(ticket) {
                return Err(EngineError::new("queue_not_yours", ticket.folder.clone()));
            }
            vec![id]
        }
        None => {
            let waiting = queue.tickets.iter().filter(|ticket| !ticket.runs());
            let own = waiting.filter(|ticket| is_own(ticket));
            own.map(|ticket| ticket.id).collect()
        }
    };
    for id in &chosen {
        line.cancel(*id)?;
    }
    println!("{} taken out of the queue.", chosen.len());
    Ok(())
}

fn now() -> i64 {
    let since = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH);
    since.map_or(0, |since| since.as_secs() as i64)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn says_lengths_as_people_do() {
        for (seconds, text) in [
            (0, "0 s"),
            (59, "59 s"),
            (89, "1 min"),
            (90, "2 min"),
            (7260, "2 h 1 min"),
        ] {
            assert_eq!(length(seconds), text);
        }
    }

    #[test]
    fn an_empty_line_is_no_empty_answer() {
        let text = table(&Queue::default(), &[], 0);
        assert_eq!(text, "Nothing runs and nothing waits.\n");
    }
}
