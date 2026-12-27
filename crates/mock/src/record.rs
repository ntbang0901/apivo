//! Ghi những dòng nhật ký không phải lời gọi, như `console.log` của code.

use std::{
    sync::{
        Arc,
        atomic::{AtomicU64, Ordering},
    },
    time::{SystemTime, UNIX_EPOCH},
};

use crate::log::{CallKind, CallRecord, Mask, Watcher};

/// Một dòng console dài hơn thế này thì cắt.
const LONGEST_NOTE: usize = 4096;

#[derive(Clone)]
pub(crate) struct Recorder {
    pub watcher: Arc<dyn Watcher>,
    pub mask: Arc<dyn Mask>,
    pub seq: Arc<AtomicU64>,
}

pub(crate) fn now_ms() -> u64 {
    let since = SystemTime::now().duration_since(UNIX_EPOCH);
    since.map_or(0, |since| since.as_millis() as u64)
}

impl Recorder {
    pub fn next(&self) -> u64 {
        self.seq.fetch_add(1, Ordering::Relaxed) + 1
    }

    pub fn row(
        &self,
        kind: CallKind,
        scenario: &str,
        method: &str,
        path: &str,
        note: &str,
        call: Option<u64>,
    ) {
        // Che trước rồi mới cắt, để không còn nửa giá trị bí mật.
        let mut note = self.mask.body(note);
        if let Some((end, _)) = note.char_indices().nth(LONGEST_NOTE) {
            note.truncate(end);
            note.push('…');
        }
        self.watcher.record(CallRecord {
            seq: self.next(),
            at: now_ms(),
            kind,
            method: method.to_owned(),
            path: self.mask.body(path),
            scenario: scenario.to_owned(),
            note: Some(note),
            call,
            ..CallRecord::default()
        });
    }
}
