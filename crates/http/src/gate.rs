use std::time::Duration;

use tokio::sync::watch;

/// How long to wait for the server to allow the body. Old servers that do not understand `Expect`
/// stay silent, so this cannot wait forever.
const PATIENCE: Duration = Duration::from_secs(1);

#[derive(Clone, Copy, PartialEq, Eq)]
enum Signal {
    Wait,
    Go,
    Stop,
}

/// Holds the body back when there is `Expect: 100-continue`. The reader opens the gate, the writer waits.
pub(crate) struct Gate(watch::Sender<Signal>);

impl Gate {
    pub fn new(closed: bool) -> Self {
        let start = if closed { Signal::Wait } else { Signal::Go };
        Self(watch::Sender::new(start))
    }

    pub fn open(&self) {
        self.0.send_if_modified(|signal| {
            let waiting = *signal == Signal::Wait;
            if waiting {
                *signal = Signal::Go;
            }
            waiting
        });
    }

    /// The server finished its response without needing the body.
    pub fn refuse(&self) {
        self.0.send_if_modified(|signal| {
            let waiting = *signal == Signal::Wait;
            if waiting {
                *signal = Signal::Stop;
            }
            waiting
        });
    }

    pub fn is_closed(&self) -> bool {
        *self.0.borrow() == Signal::Wait
    }

    /// Returns whether the body may be sent.
    pub async fn wait(&self) -> bool {
        let mut signal = self.0.subscribe();
        let changed = signal.wait_for(|s| *s != Signal::Wait);
        match tokio::time::timeout(PATIENCE, changed).await {
            Ok(Ok(signal)) => *signal == Signal::Go,
            _ => {
                self.open();
                true
            }
        }
    }
}
