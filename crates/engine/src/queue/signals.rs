//! Who can end a command while it waits or runs: the terminal and other
//! programs with a signal, or a part of this program that has started it.

use std::sync::Arc;

use tokio::sync::Notify;

use crate::error::Result;
use crate::tree::Signal;

/// Says when a command is not wanted any more.
pub struct Caller(Kind);

enum Kind {
    System(Signals),
    Program(Arc<Notify>),
}

impl Caller {
    /// Signals for this program. It does not end by itself any more, so this
    /// is nothing for the service.
    pub fn system() -> Result<Self> {
        Ok(Caller(Kind::System(Signals::listen()?)))
    }

    pub fn program(stop: Arc<Notify>) -> Self {
        Caller(Kind::Program(stop))
    }

    /// What has been said while nobody listened. Between two looks, this
    /// program does other things, such as asking Git. A moment is needed until
    /// a signal of the system arrives here.
    pub(super) async fn already(&mut self) -> Option<Heard> {
        let moment = std::time::Duration::from_millis(5);
        tokio::time::timeout(moment, self.next()).await.ok()
    }

    pub(super) async fn next(&mut self) -> Heard {
        match &mut self.0 {
            Kind::System(signals) => signals.next().await,
            Kind::Program(stop) => {
                stop.notified().await;
                Heard {
                    signal: Signal::Kill,
                    by_all: false,
                }
            }
        }
    }
}

/// A signal, and whether the command has received it, too.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) struct Heard {
    pub signal: Signal,
    /// Ctrl+C reaches everybody at the terminal by itself.
    pub by_all: bool,
}

impl Heard {
    /// What a shell reports for a program that ended because of it.
    pub(super) fn code(self) -> i32 {
        if cfg!(windows) {
            // "Ended by Ctrl+C", as Windows has it.
            return 0xC000_013A_u32 as i32;
        }
        128 + match self.signal {
            Signal::HangUp => 1,
            Signal::Interrupt => 2,
            Signal::Kill => 9,
            Signal::End => 15,
        }
    }
}

#[cfg(unix)]
struct Signals {
    streams: Vec<(Signal, tokio::signal::unix::Signal)>,
    terminal: bool,
}

#[cfg(unix)]
impl Signals {
    fn listen() -> Result<Self> {
        use std::io::IsTerminal;
        use tokio::signal::unix::{SignalKind, signal};

        // `nohup` and a shell that starts something in the background switch
        // signals off. Whoever listens would switch them on again, also for
        // the command.
        let off = switched_off();
        let mut streams = Vec::new();
        for (name, kind) in [
            (Signal::HangUp, SignalKind::hangup()),
            (Signal::Interrupt, SignalKind::interrupt()),
            (Signal::End, SignalKind::terminate()),
        ] {
            if off & (1 << (kind.as_raw_value() - 1)) == 0 {
                streams.push((name, signal(kind)?));
            }
        }
        Ok(Signals {
            streams,
            terminal: std::io::stdin().is_terminal()
                || std::io::stdout().is_terminal()
                || std::io::stderr().is_terminal(),
        })
    }

    async fn next(&mut self) -> Heard {
        let signal = std::future::poll_fn(|context| {
            for (name, stream) in &mut self.streams {
                if stream.poll_recv(context).is_ready() {
                    return std::task::Poll::Ready(*name);
                }
            }
            std::task::Poll::Pending
        })
        .await;
        Heard {
            signal,
            by_all: signal == Signal::Interrupt && self.terminal,
        }
    }
}

/// One bit for each signal that this program was told to ignore.
#[cfg(target_os = "linux")]
fn switched_off() -> u64 {
    let text = std::fs::read_to_string("/proc/self/status").unwrap_or_default();
    let line = text.lines().find_map(|line| line.strip_prefix("SigIgn:"));
    line.map_or(0, bits)
}

/// `ps` of macOS cannot tell. But whoever is started by this program ignores the
/// same signals, so shells send them to themselves, and say which one they
/// have survived.
#[cfg(any(all(unix, not(target_os = "linux")), all(test, target_os = "linux")))]
fn survived() -> u64 {
    let all = "for one in 1 2 15; do sh -c \"kill -$one \\$\\$\" && echo $one; done";
    let mut command = std::process::Command::new("sh");
    command.args(["-c", all]).stdin(std::process::Stdio::null());
    let output = command.output().map(|output| output.stdout);
    let said = String::from_utf8_lossy(&output.unwrap_or_default()).into_owned();
    let numbers = said.lines().filter_map(|line| line.parse::<u32>().ok());
    numbers.fold(0, |all, number| all | 1 << (number - 1))
}

#[cfg(all(unix, not(target_os = "linux")))]
fn switched_off() -> u64 {
    survived()
}

#[cfg(target_os = "linux")]
fn bits(text: &str) -> u64 {
    u64::from_str_radix(text.trim().trim_start_matches("0x"), 16).unwrap_or(0)
}

#[cfg(windows)]
struct Signals {
    interrupt: tokio::signal::windows::CtrlC,
    stop: tokio::signal::windows::CtrlBreak,
    close: tokio::signal::windows::CtrlClose,
}

/// All of them go to every program of the console.
#[cfg(windows)]
impl Signals {
    fn listen() -> Result<Self> {
        use tokio::signal::windows::{ctrl_break, ctrl_c, ctrl_close};
        Ok(Signals {
            interrupt: ctrl_c()?,
            stop: ctrl_break()?,
            close: ctrl_close()?,
        })
    }

    async fn next(&mut self) -> Heard {
        let signal = tokio::select! {
            _ = self.interrupt.recv() => Signal::Interrupt,
            _ = self.stop.recv() => Signal::End,
            _ = self.close.recv() => Signal::HangUp,
        };
        let by_all = true;
        Heard { signal, by_all }
    }
}

#[cfg(all(test, target_os = "linux"))]
mod tests {
    use super::*;

    /// Linux can tell, so it can be compared here.
    #[test]
    fn shells_find_out_which_signals_are_off() {
        let these = 1 | 1 << 1 | 1 << 14;
        assert_eq!(survived(), switched_off() & these);
    }
}
