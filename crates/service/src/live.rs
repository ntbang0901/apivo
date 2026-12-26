//! Kho tin của các kết nối đang mở: nằm trong bộ nhớ, giao diện xin từng trang.

// TODO: bỏ khi có phiên nối đẩy tin vào.
#![allow(dead_code)]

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

/// Vượt một trong hai trần thì tin cũ nhất bị bỏ. Tin mới nhất luôn được giữ.
pub(crate) const MAX_MESSAGES: usize = 100_000;
pub(crate) const MAX_BYTES: usize = 50 * 1024 * 1024;

/// Tin tới dồn dập thì cửa sổ chỉ cần biết chừng này một lần.
const TICK: Duration = Duration::from_millis(100);

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "lowercase")]
#[ts(rename = "MessageSide")]
pub(crate) enum Side {
    Received,
    Sent,
    /// Việc của kết nối, không phải tin đi hay tới.
    Other,
}

/// Một tin sắp vào kho.
pub(crate) struct NewMessage {
    pub side: Side,
    /// Tên sự kiện, topic hay loại tin. Được để trống.
    pub label: String,
    pub tags: Vec<(String, String)>,
    pub kind: PayloadKind,
    pub data: Bytes,
    /// Chữ ngắn đổi được về sau bằng [`Log::mark`].
    pub state: String,
    /// Số thứ tự của tin đi đôi.
    pub pair: Option<u64>,
    /// Mili giây từ 1970. `None` là bây giờ.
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

/// Tên và nhãn cũng do server đặt, nên cũng phải tính vào trần.
fn weight(label: &str, tags: &[(String, String)], data: &[u8]) -> usize {
    let tags = tags.iter().map(|(name, value)| name.len() + value.len());
    label.len() + tags.sum::<usize>() + data.len()
}

#[derive(Clone, Debug)]
struct Message {
    /// Tăng dần từ 1, không dùng lại kể cả sau khi xóa.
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

/// Các tin đang giữ, số thứ tự liền nhau.
#[derive(Default)]
struct Held {
    messages: VecDeque<Message>,
    bytes: usize,
    /// Số tin đã bỏ để nhường chỗ.
    dropped: u64,
}

impl Held {
    /// Vị trí của tin mang số thứ tự này, hoặc 0 khi nó đã bị bỏ.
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
    /// Những tin vừa xóa, còn đưa lại được.
    cleared: Option<Held>,
    /// Số thứ tự của tin vào sau cùng.
    newest: u64,
    /// Những bộ lọc hỏi gần đây, mới dùng nhất ở cuối.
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
    /// Chỉ những giá trị lấy từ két, che lúc đọc và lúc lưu.
    vaulted: Mutex<Redactor>,
    /// Đã hẹn báo cho các cửa sổ mà chưa tới giờ.
    pending: AtomicBool,
    tell: Box<dyn Fn(AppEvent) + Send + Sync>,
    runtime: Handle,
}

/// Tin của một phiên. Bản sao dùng chung một kho.
#[derive(Clone)]
pub(crate) struct Log(Arc<Shared>);

impl Log {
    /// Thay bộ che bằng bản mới nhất của `Recorder::vaulted`, vốn cộng dồn theo thời gian.
    pub fn protect(&self, vaulted: Redactor) {
        *lock(&self.0.vaulted) = vaulted;
    }

    /// Trả về số thứ tự của tin.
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
        // Đang trống mà thay chỗ thì mất những tin đã xóa trước.
        if inner.held.messages.is_empty() {
            return;
        }
        inner.cleared = Some(mem::take(&mut inner.held));
        inner.filters.clear();
        drop(inner);
        self.changed();
    }

    /// Đưa lại những tin đã xóa. `false` khi không còn gì để đưa lại.
    pub fn restore(&self) -> bool {
        let mut inner = lock(&self.0.inner);
        // Sau khi xóa mà đã đầy tới mức phải bỏ tin, thì những tin đã xóa còn cũ hơn.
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
            // Hạ cờ trước khi đọc, để tin vào ngay lúc này được hẹn báo lần nữa.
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

/// Kho tin của mọi phiên trong một workspace, tra theo tên phiên.
#[derive(Default)]
pub(crate) struct Logs(Mutex<HashMap<String, Log>>);

impl Logs {
    /// Kho tin của phiên `name`, tạo mới khi chưa có. Phải gọi trong tokio.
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

    /// Bỏ kho của phiên, để phiên sau cùng tên bắt đầu trống và không đưa lại được tin cũ.
    pub fn forget(&self, name: &str) {
        lock(&self.0).remove(name);
    }
}

#[cfg(test)]
mod tests;
