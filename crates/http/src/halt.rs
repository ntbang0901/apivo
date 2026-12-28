use std::sync::atomic::{AtomicBool, Ordering};

use tokio::sync::Notify;

/// The stop button of one send, pressed from elsewhere. Unlike dropping the future, what was already
/// received stays in the returned error.
#[derive(Default)]
pub struct Halt {
    stopped: AtomicBool,
    wake: Notify,
}

impl Halt {
    pub fn stop(&self) {
        self.stopped.store(true, Ordering::SeqCst);
        self.wake.notify_waiters();
    }

    pub fn is_stopped(&self) -> bool {
        self.stopped.load(Ordering::SeqCst)
    }

    pub async fn stopped(&self) {
        // Register before reading the flag, so a press between the two is not missed.
        let pressed = self.wake.notified();
        if !self.is_stopped() {
            pressed.await;
        }
    }
}
