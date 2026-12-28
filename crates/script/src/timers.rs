//! The clock for `setTimeout`, `setInterval` and `setImmediate`.

use std::{
    collections::{BTreeMap, HashMap},
    time::{Duration, Instant},
};

/// Call order: earlier due time first, at the same time in the order set.
type Key = (Instant, u64);

#[derive(Default)]
pub(crate) struct Timers {
    queue: BTreeMap<Key, Timer>,
    keys: HashMap<u32, Key>,
    placed: u64,
    /// Number of timers in `queue` that may repeat forever. Counted ahead because the loop asks after every job.
    endless: usize,
    background: usize,
}

struct Timer {
    id: u32,
    may_run_forever: bool,
    /// Does not keep the script running once everything else is done.
    is_background: bool,
}

impl Timers {
    pub(crate) fn start(&mut self, id: u32, wait: Duration, may_run_forever: bool) {
        self.stop(id);
        self.placed += 1;
        let key = (Instant::now() + wait, self.placed);
        self.keys.insert(id, key);
        self.endless += usize::from(may_run_forever);
        self.queue.insert(
            key,
            Timer {
                id,
                may_run_forever,
                is_background: false,
            },
        );
    }

    pub(crate) fn unref(&mut self, id: u32) {
        let timer = self.keys.get(&id).and_then(|key| self.queue.get_mut(key));
        if let Some(timer) = timer.filter(|timer| !timer.is_background) {
            timer.is_background = true;
            self.background += 1;
        }
    }

    pub(crate) fn stop(&mut self, id: u32) {
        if let Some(timer) = self
            .keys
            .remove(&id)
            .and_then(|key| self.queue.remove(&key))
        {
            self.forget(&timer);
        }
    }

    /// Takes out a timer that is due.
    pub(crate) fn pop_due(&mut self) -> Option<u32> {
        let entry = self.queue.first_entry()?;
        if entry.key().0 > Instant::now() {
            return None;
        }
        let timer = entry.remove();
        self.keys.remove(&timer.id);
        self.forget(&timer);
        Some(timer.id)
    }

    fn forget(&mut self, timer: &Timer) {
        self.endless -= usize::from(timer.may_run_forever);
        self.background -= usize::from(timer.is_background);
    }

    pub(crate) fn next_due(&self) -> Option<Instant> {
        self.queue.first_key_value().map(|(key, _)| key.0)
    }

    pub(crate) fn only_background(&self) -> bool {
        self.background == self.queue.len()
    }

    pub(crate) fn only_endless(&self) -> bool {
        self.endless > 0 && self.endless == self.queue.len()
    }
}
