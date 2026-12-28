//! The user or the system asks to stop midway.

use std::io;
#[cfg(unix)]
use std::{future, process::Command};

#[cfg(unix)]
use tokio::signal::unix::{Signal, SignalKind, signal};

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Interrupt {
    /// Ctrl-C.
    Key,
    /// SIGTERM, as sent by `timeout`, `docker stop` and many CI systems.
    #[cfg_attr(not(unix), allow(dead_code))]
    Terminate,
    /// The terminal window closed or SSH dropped.
    #[cfg_attr(not(unix), allow(dead_code))]
    Hangup,
}

impl Interrupt {
    /// Exit code by shell convention: 128 plus the signal number.
    pub fn code(self) -> u8 {
        match self {
            Self::Key => 130,
            Self::Terminate => 143,
            Self::Hangup => 129,
        }
    }
}

/// Kept for the whole run, otherwise a signal between two collections is missed.
#[cfg(unix)]
pub struct Interrupts {
    key: Signal,
    terminate: Signal,
    hangup: Option<Signal>,
}

#[cfg(unix)]
impl Interrupts {
    /// From now on a stop signal no longer kills the program at once.
    pub fn listen() -> io::Result<Self> {
        Ok(Self {
            key: signal(SignalKind::interrupt())?,
            terminate: signal(SignalKind::terminate())?,
            hangup: match ignores_hangup() {
                true => None,
                false => Some(signal(SignalKind::hangup())?),
            },
        })
    }

    pub async fn next(&mut self) -> Interrupt {
        let hangup = async {
            match &mut self.hangup {
                Some(signal) => signal.recv().await,
                None => future::pending().await,
            }
        };
        tokio::select! {
            _ = self.key.recv() => Interrupt::Key,
            _ = self.terminate.recv() => Interrupt::Terminate,
            _ = hangup => Interrupt::Hangup,
        }
    }
}

/// A command run through `nohup` must survive the terminal closing, and listening for this signal undoes
/// `nohup`. Children inherit ignored signals, so probe on one to avoid unsafe code.
#[cfg(unix)]
fn ignores_hangup() -> bool {
    let mut shell = Command::new("/bin/sh");
    let survived = shell.args(["-c", "kill -HUP $$"]).status();
    survived.is_ok_and(|status| status.success())
}

#[cfg(not(unix))]
pub struct Interrupts;

#[cfg(not(unix))]
impl Interrupts {
    pub fn listen() -> io::Result<Self> {
        Ok(Self)
    }

    pub async fn next(&mut self) -> Interrupt {
        if tokio::signal::ctrl_c().await.is_err() {
            std::future::pending::<()>().await;
        }
        Interrupt::Key
    }
}
