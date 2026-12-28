//! Message logs of open connections: in memory, paged to the UI.

mod read;

use std::{
    collections::{HashMap, VecDeque},
    mem,
    sync::{
        Arc, Mutex,
        atomic::{AtomicBool, Ordering},
    },
    time::Duration,
};

use bytes::Bytes;
use s1post_inspect::payload::PayloadKind;
use s1post_local::now;
use s1post_runner::Redactor;
use serde::{Deserialize, Serialize};
use tokio::runtime::Handle;
use ts_rs::TS;

use crate::{ApiError, AppEvent, ctx::Ctx, space::lock};

pub(crate) use read::{Filter, MessagePage, MessageText};

/// Beyond either limit the oldest messages are dropped. The latest is always kept.
pub(crate) const MAX_MESSAGES: usize = 100_000;
pub(crate) const MAX_BYTES: usize = 50 * 1024 * 1024;

/// With a flood of messages the window only needs to know this often.
const TICK: Duration = Duration::from_millis(100);

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "lowercase")]
#[ts(rename = "MessageSide")]
pub(crate) enum Side {
    Received,
    Sent,
    /// Events of the connection, not messages sent or received.
    Other,
}

/// A message about to enter the log.
pub(crate) struct NewMessage {
    pub side: Side,
    /// Event name, topic or message kind. May be empty.
    pub label: String,
    pub tags: Vec<(String, String)>,
    pub kind: PayloadKind,
    pub data: Bytes,
    /// A short note changeable later with [`Log::mark`].
    pub state: String,
    /// Sequence number of the paired message.
    pub pair: Option<u64>,
    /// Unix milliseconds. `None` means now.
    pub at: Option<i64>,
}

impl NewMessage {
    pub fn new(side: Side, kind: PayloadKind, data: impl Into<Bytes>) -> Self {
        Self {
            side,
            label: String::new(),
            tags: vec![],
            kind,
            data: data.into(),
            state: String::new(),
            pair: None,
            at: None,
        }
    }
}

/// Names and tags are set by the server too, so they count toward the limit.
fn weight(label: &str, tags: &[(String, String)], data: &[u8]) -> usize {
    let tags = tags.iter().map(|(name, value)| name.len() + value.len());
    label.len() + tags.sum::<usize>() + data.len()
}

#[derive(Clone, Debug)]
struct Message {
    /// Increases from 1, never reused even after clearing.
    seq: u64,
    at: i64,
    side: Side,
    label: String,
    tags: Vec<(String, String)>,
    kind: PayloadKind,
    data: Bytes,
    state: String,
    pair: Option<u64>,
}

/// Held messages, with consecutive numbers.
#[derive(Default)]
struct Held {
    messages: VecDeque<Message>,
    bytes: usize,
    /// Messages dropped to make room.
    dropped: u64,
}

impl Held {
    /// Position of the message with this number, or 0 when it was dropped.
    fn index(&self, seq: u64) -> usize {
        let first = self.messages.front().map_or(seq, |message| message.seq);
        usize::try_from(seq.saturating_sub(first)).unwrap_or(usize::MAX)
    }

    fn get(&self, seq: u64) -> Option<&Message> {
        let message = self.messages.get(self.index(seq))?;
        (message.seq == seq).then_some(message)
    }

    fn mark(&mut self, seq: u64, state: &str) -> bool {
        let index = self.index(seq);
        let message = self.messages.get_mut(index);
        let found = message.filter(|message| message.seq == seq);
        found
            .map(|message| state.clone_into(&mut message.state))
            .is_some()
    }
}

#[derive(Default)]
struct Inner {
    held: Held,
    /// Just cleared messages, still restorable.
    cleared: Option<Held>,
    /// Number of the last message that came in.
    newest: u64,
    /// Recently asked filters, most recently used last.
    filters: Vec<read::Matched>,
}

impl Inner {
    fn trim(&mut self) {
        let held = &mut self.held;
        while held.messages.len() > MAX_MESSAGES
            || (held.bytes > MAX_BYTES && held.messages.len() > 1)
        {
            let Some(gone) = held.messages.pop_front() else {
                return;
            };
            held.bytes -= weight(&gone.label, &gone.tags, &gone.data);
            held.dropped += 1;
            for filter in &mut self.filters {
                filter.forget(gone.seq);
            }
        }
    }
}

struct Shared {
    name: String,
    inner: Mutex<Inner>,
    /// Only vault values, masked on read and save.
    vaulted: Mutex<Redactor>,
    /// A notification to windows is scheduled but not due.
    pending: AtomicBool,
    tell: Box<dyn Fn(AppEvent) + Send + Sync>,
    runtime: Handle,
}

/// A session's messages. Clones share one log.
#[derive(Clone)]
pub(crate) struct Log(Arc<Shared>);

impl Log {
    /// Replaces the masker with the latest of `Recorder::vaulted`, which accumulates over time.
    pub fn protect(&self, vaulted: Redactor) {
        *lock(&self.0.vaulted) = vaulted;
    }

    /// Returns the message's sequence number.
    pub fn push(&self, message: NewMessage) -> u64 {
        let mut inner = lock(&self.0.inner);
        inner.newest += 1;
        let seq = inner.newest;
        inner.held.bytes += weight(&message.label, &message.tags, &message.data);
        inner.held.messages.push_back(Message {
            seq,
            at: message.at.unwrap_or_else(now),
            side: message.side,
            label: message.label,
            tags: message.tags,
            kind: message.kind,
            data: message.data,
            state: message.state,
            pair: message.pair,
        });
        inner.trim();
        drop(inner);
        self.changed();
        seq
    }

    pub fn is_empty(&self) -> bool {
        lock(&self.0.inner).held.messages.is_empty()
    }

    pub fn mark(&self, seq: u64, state: &str) {
        let mut inner = lock(&self.0.inner);
        let cleared = inner.cleared.as_mut();
        if cleared.is_some_and(|held| held.mark(seq, state)) {
            return;
        }
        if inner.held.mark(seq, state) {
            drop(inner);
            self.changed();
        }
    }

    pub fn clear(&self) {
        let mut inner = lock(&self.0.inner);
        // Replacing while empty would lose the earlier cleared messages.
        if inner.held.messages.is_empty() {
            return;
        }
        inner.cleared = Some(mem::take(&mut inner.held));
        inner.filters.clear();
        drop(inner);
        self.changed();
    }

    /// Restores cleared messages. `false` when there is nothing to restore.
    pub fn restore(&self) -> bool {
        let mut inner = lock(&self.0.inner);
        // If since clearing it filled enough to drop messages, the cleared ones are older still.
        if inner.held.dropped > 0 {
            return false;
        }
        let Some(mut held) = inner.cleared.take() else {
            return false;
        };
        held.messages.append(&mut inner.held.messages);
        held.bytes += inner.held.bytes;
        inner.held = held;
        inner.filters.clear();
        inner.trim();
        drop(inner);
        self.changed();
        true
    }

    fn changed(&self) {
        if self.0.pending.swap(true, Ordering::SeqCst) {
            return;
        }
        let shared = Arc::downgrade(&self.0);
        self.0.runtime.spawn(async move {
            tokio::time::sleep(TICK).await;
            let Some(shared) = shared.upgrade() else {
                return;
            };
            // Lower the flag before reading, so a message arriving now schedules another
            // notification.
            shared.pending.store(false, Ordering::SeqCst);
            let inner = lock(&shared.inner);
            let held = &inner.held;
            let event = AppEvent::LiveChanged {
                log: shared.name.clone(),
                total: held.dropped + held.messages.len() as u64,
                last: held.messages.back().map_or(0, |message| message.seq),
                dropped: held.dropped,
            };
            drop(inner);
            (shared.tell)(event);
        });
    }
}

/// Message logs of every session of a workspace, by session name.
#[derive(Default)]
pub(crate) struct Logs(Mutex<HashMap<String, Log>>);

impl Logs {
    /// The log of session `name`, created when missing. Must be called inside tokio.
    pub fn open(&self, ctx: &Ctx, name: &str) -> Result<Log, ApiError> {
        let space = Some(ctx.space()?.id.clone());
        let app = ctx.app.downgrade();
        let tell = move |event| {
            if let Some(app) = app.upgrade() {
                app.emit(space.clone(), event);
            }
        };
        let log = || {
            Log(Arc::new(Shared {
                name: name.to_owned(),
                inner: Mutex::default(),
                vaulted: Mutex::default(),
                pending: AtomicBool::default(),
                tell: Box::new(tell),
                runtime: Handle::current(),
            }))
        };
        let mut logs = lock(&self.0);
        Ok(logs.entry(name.to_owned()).or_insert_with(log).clone())
    }

    pub fn get(&self, name: &str) -> Option<Log> {
        lock(&self.0).get(name).cloned()
    }

    pub fn remove(&self, name: &str) {
        lock(&self.0).remove(name);
    }
}

#[cfg(test)]
mod tests;
