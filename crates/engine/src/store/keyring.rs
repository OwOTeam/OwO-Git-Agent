//! The keyring of the operating system, behind a small interface, so that a
//! test can put another one in its place.

use std::io::ErrorKind;
use std::sync::{Arc, Mutex, PoisonError};

use keyring_core::{Entry, Error};

const SERVICE: &str = "owo-git-agent";

/// Why the keyring gave nothing. Its own words stay out on purpose: another
/// program writes them, and an error can carry the raw content of an entry.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Refusal {
    /// This system has no keyring, which is usual for a server.
    NoKeyring,
    /// It has answered that there is no such entry.
    NoEntry,
    /// It has said no, for example because it is locked. To ask again at once
    /// would only bring back the question for the password.
    Refused,
    /// It did not answer. That can pass.
    Silent,
}

pub type Answer<T> = std::result::Result<T, Refusal>;

/// Every call waits for another program, so none of them belongs on a thread
/// that serves requests.
pub trait Keyring: Send + Sync {
    fn read(&self, id: &str) -> Answer<String>;
    fn write(&self, id: &str, secret: &str) -> Answer<()>;
    /// `NoEntry` if there was none.
    fn delete(&self, id: &str) -> Answer<()>;
}

pub(super) struct SystemKeyring;

impl Keyring for SystemKeyring {
    fn read(&self, id: &str) -> Answer<String> {
        with_entry(id, Entry::get_password)
    }

    fn write(&self, id: &str, secret: &str) -> Answer<()> {
        with_entry(id, |entry| entry.set_password(secret))
    }

    fn delete(&self, id: &str) -> Answer<()> {
        with_entry(id, |entry| match entry.delete_credential() {
            // Two programs that saved at the same moment. None of them may stay.
            Err(Error::Ambiguous(same)) => same.iter().try_for_each(Entry::delete_credential),
            deleted => deleted,
        })
    }
}

/// The library knows one connection for the whole program.
static CONNECTED: Mutex<bool> = Mutex::new(false);

fn with_entry<T>(id: &str, action: impl FnOnce(&Entry) -> keyring_core::Result<T>) -> Answer<T> {
    {
        let mut connected = CONNECTED.lock().unwrap_or_else(PoisonError::into_inner);
        if !*connected {
            connect().map_err(|error| match is_missing(&error) {
                true => Refusal::NoKeyring,
                false => meaning(&error),
            })?;
            *connected = true;
        }
    }
    let answer = Entry::new(SERVICE, id).and_then(|entry| action(&entry));
    answer.map_err(|error| {
        let refusal = meaning(&error);
        if refusal == Refusal::Silent {
            // A keyring that was started anew says that it does not know this
            // connection, and would say so until the program ends.
            *CONNECTED.lock().unwrap_or_else(PoisonError::into_inner) = false;
        }
        refusal
    })
}

fn connect() -> keyring_core::Result<()> {
    #[cfg(windows)]
    let store = windows_native_keyring_store::Store::new()?;
    #[cfg(target_os = "macos")]
    let store = apple_native_keyring_store::keychain::Store::new()?;
    #[cfg(target_os = "linux")]
    let store = zbus_secret_service_keyring_store::Store::new()?;
    keyring_core::set_default_store(store);
    Ok(())
}

/// Only for an error of `connect`. On Linux the keyring is a program of its own,
/// and it is reached over the session bus. Whatever is not known here counts as
/// silence, and nothing is lost by that.
fn is_missing(error: &Error) -> bool {
    // The types of these belong to a library of the library, so the text has to do.
    const SAID: [&str; 3] = [
        "no secret service provider or dbus session found",
        // A bus without a keyring, or with one that cannot be started.
        "org.freedesktop.DBus.Error.ServiceUnknown",
        "org.freedesktop.DBus.Error.Spawn.",
    ];
    let text = error.to_string();
    cfg!(target_os = "linux") && (has_no_bus(error) || SAID.iter().any(|said| text.contains(said)))
}

/// There is no session bus, as on a server, or it has ended.
fn has_no_bus(error: &Error) -> bool {
    let mut cause = std::error::Error::source(error);
    while let Some(error) = cause {
        let shared = error.downcast_ref::<Arc<std::io::Error>>();
        if let Some(error) = shared.map(Arc::as_ref).or(error.downcast_ref()) {
            return matches!(
                error.kind(),
                ErrorKind::NotFound | ErrorKind::ConnectionRefused
            );
        }
        cause = error.source();
    }
    false
}

fn meaning(error: &Error) -> Refusal {
    match error {
        Error::NoEntry => Refusal::NoEntry,
        Error::NoDefaultStore => Refusal::NoKeyring,
        // Windows says this of a session without a keyring, such as over SSH.
        Error::NoStorageAccess(_) if cfg!(windows) => Refusal::NoKeyring,
        Error::PlatformFailure(_) => Refusal::Silent,
        _ => Refusal::Refused,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_a_clear_answer_counts_as_no_such_key() {
        let failed = || Box::new(std::io::Error::other("made up"));
        assert_eq!(meaning(&Error::NoEntry), Refusal::NoEntry);
        assert_eq!(meaning(&Error::NoDefaultStore), Refusal::NoKeyring);
        assert_eq!(meaning(&Error::PlatformFailure(failed())), Refusal::Silent);
        assert_eq!(meaning(&Error::BadEncoding(vec![0])), Refusal::Refused);
        assert!(!is_missing(&Error::PlatformFailure(failed())));
    }

    #[cfg(target_os = "linux")]
    #[test]
    fn a_locked_keyring_is_not_a_missing_one() {
        let locked = Error::NoStorageAccess(Box::new(std::io::Error::other("locked")));
        assert_eq!(meaning(&locked), Refusal::Refused);
    }

    /// In a process of its own, because the address of the bus is in the
    /// environment. No real keyring is behind either of these addresses.
    #[cfg(target_os = "linux")]
    #[test]
    fn a_system_without_a_bus_has_no_keyring() {
        const NAME: &str = "store::keyring::tests::a_system_without_a_bus_has_no_keyring";
        const INSIDE: &str = "OWO_GIT_AGENT_TEST_NO_BUS";
        if std::env::var_os(INSIDE).is_some() {
            assert_eq!(SystemKeyring.read("made-up"), Err(Refusal::NoKeyring));
            return;
        }
        let folder = tempfile::tempdir().unwrap();
        let ended = folder.path().join("ended");
        drop(std::os::unix::net::UnixListener::bind(&ended).unwrap());
        for path in [folder.path().join("nothing"), ended] {
            let address = format!("unix:path={}", path.display());
            let run = std::process::Command::new(std::env::current_exe().unwrap())
                .args([NAME, "--exact"])
                .env(INSIDE, "1")
                .env("DBUS_SESSION_BUS_ADDRESS", address)
                .output()
                .unwrap();
            assert!(run.status.success(), "{run:?}");
            assert!(String::from_utf8_lossy(&run.stdout).contains("1 passed"));
        }
    }
}
