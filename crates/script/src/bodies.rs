//! Bodies of responses the script still uses.

use std::collections::HashMap;

use bytes::Bytes;

/// Bodies are out of QuickJS's sight. It does not know how heavy they are, so it does not collect early by itself.
const MIN_HELD_BYTES: usize = 64 * 1024 * 1024;

#[derive(Default)]
pub(crate) struct Bodies {
    kept: HashMap<u32, Bytes>,
    next: u32,
    /// Total bytes held.
    size: usize,
    allowed: usize,
}

impl Bodies {
    pub(crate) fn keep(&mut self, body: Bytes) -> u32 {
        self.next += 1;
        self.size += body.len();
        self.kept.insert(self.next, body);
        self.next
    }

    pub(crate) fn get(&self, id: u32) -> Bytes {
        self.kept.get(&id).cloned().unwrap_or_default()
    }

    /// Called when JavaScript has no response using this body anymore.
    pub(crate) fn drop(&mut self, id: u32) {
        if let Some(body) = self.kept.remove(&id) {
            self.size -= body.len();
        }
    }

    pub(crate) fn size(&self) -> usize {
        self.size
    }

    /// Time to ask QuickJS to collect dropped responses, so their bodies are released.
    pub(crate) fn hold_too_much(&self) -> bool {
        self.size > self.allowed.max(MIN_HELD_BYTES)
    }

    /// What is left after collecting is really in use, so the next collection waits until it doubles.
    pub(crate) fn allow_more(&mut self) {
        self.allowed = self.size.saturating_mul(2);
    }
}
