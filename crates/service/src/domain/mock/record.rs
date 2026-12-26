//! Nhận lời gọi từ mock, ghi vào lịch sử và báo cho cửa sổ theo từng đợt.

use std::{
    collections::BTreeMap,
    sync::{
        Arc, Mutex, PoisonError, RwLock,
        atomic::{AtomicU32, Ordering},
    },
    time::Duration,
};

use s1post_local::MockCallRow;
use s1post_mock::{CallKind, CallRecord, Mask, Watcher};
use s1post_runner::Redactor;
use serde::{Deserialize, Serialize};
use tokio::{sync::mpsc, task::JoinHandle};
use ts_rs::TS;

use crate::{AppEvent, app::WeakApp};

/// Lời gọi chờ ghi. Đầy thì bỏ phần chi tiết chứ không bắt người gọi đợi.
const QUEUE: usize = 1024;
/// Gom lời gọi trong chừng này rồi mới ghi và báo.
const BATCH: Duration = Duration::from_millis(100);
/// Nhiều hơn chừng này trong một đợt thì chỉ báo số đếm, cửa sổ tự đọc lại.
const SHOWN: usize = 200;

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase", default)]
pub struct MockCounts {
    pub total: u32,
    pub matched: u32,
    pub unmatched: u32,
    pub faulted: u32,
    /// Số lời gọi không ghi kịp.
    pub dropped: u32,
    /// Số lần gọi của từng request.
    pub requests: BTreeMap<String, u32>,
}

impl MockCounts {
    fn add(&mut self, call: &CallRecord) {
        if call.kind != CallKind::Call {
            return;
        }
        self.total += 1;
        match &call.example {
            Some(example) => {
                self.matched += 1;
                *self.requests.entry(example.request.clone()).or_default() += 1;
            }
            None if call.status == 404 => self.unmatched += 1,
            None => {}
        }
        self.faulted += u32::from(call.fault.is_some());
    }
}

/// Bộ che, được thay khi biến của workspace đổi.
pub(super) struct Hidden(pub RwLock<Redactor>);

impl Hidden {
    fn read<T>(&self, work: impl FnOnce(&Redactor) -> T) -> T {
        work(&self.0.read().unwrap_or_else(PoisonError::into_inner))
    }
}

impl Mask for Hidden {
    fn field(&self, name: &str, value: &str) -> String {
        self.read(|redactor| redactor.field(name, value))
    }

    fn url(&self, url: &str) -> String {
        self.read(|redactor| redactor.url(url))
    }

    fn body(&self, text: &str) -> String {
        self.read(|redactor| redactor.body(text))
    }
}

pub(super) struct Recorder {
    calls: mpsc::Sender<CallRecord>,
    dropped: Arc<AtomicU32>,
    pub counts: Arc<Mutex<MockCounts>>,
    stop: Box<dyn Fn() + Send + Sync>,
}

impl Watcher for Recorder {
    fn record(&self, call: CallRecord) {
        self.counts
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .add(&call);
        if self.calls.try_send(call).is_err() {
            self.dropped.fetch_add(1, Ordering::Relaxed);
        }
    }

    fn stop_asked(&self) {
        (self.stop)();
    }
}

/// Đợi nhật ký của một mock vừa tắt được ghi hết, để đọc ngay là thấy đủ.
pub(crate) async fn settled(written: JoinHandle<()>) {
    // Kết nối đang treo có thể giữ mock lâu hơn, khi đó phần còn lại ghi sau.
    let _ = tokio::time::timeout(Duration::from_secs(2), written).await;
}

/// Bắt đầu ghi cho một lần chạy. Ghi xong phần còn lại khi mock bỏ `Recorder`.
pub(super) fn start(
    app: WeakApp,
    workspace: String,
    run: i64,
    stop: Box<dyn Fn() + Send + Sync>,
) -> (Recorder, JoinHandle<()>) {
    let (calls, mut waiting) = mpsc::channel::<CallRecord>(QUEUE);
    let dropped = Arc::new(AtomicU32::new(0));
    let counts = Arc::new(Mutex::new(MockCounts::default()));
    let (seen, lost) = (counts.clone(), dropped.clone());
    let written = tokio::spawn(async move {
        while let Some(first) = waiting.recv().await {
            tokio::time::sleep(BATCH).await;
            let mut batch = vec![first];
            while let Ok(call) = waiting.try_recv() {
                batch.push(call);
            }
            let mut counts = seen.lock().unwrap_or_else(PoisonError::into_inner).clone();
            counts.dropped = lost.load(Ordering::Relaxed);
            let Some(app) = app.upgrade() else { return };
            let workspace = workspace.clone();
            let _ = tokio::task::spawn_blocking(move || {
                let rows: Vec<MockCallRow> = batch.iter().map(stored).collect();
                let saved = serde_json::to_value(&counts).unwrap_or_default();
                if let Err(error) = app.db().add_mock_calls(run, &rows, &saved) {
                    app.diary()
                        .note(&format!("không ghi được nhật ký mock: {error}"));
                }
                let rows = if batch.len() > SHOWN {
                    vec![]
                } else {
                    batch.into_iter().map(without_detail).collect()
                };
                app.emit(Some(workspace), AppEvent::MockCalls { run, rows, counts });
            })
            .await;
        }
        if let Some(app) = app.upgrade() {
            let _ = app.db().finish_mock_run(run, "stopped");
            app.emit(Some(workspace), AppEvent::MocksChanged);
        }
    });
    let recorder = Recorder {
        calls,
        dropped,
        counts,
        stop,
    };
    (recorder, written)
}

fn without_detail(call: CallRecord) -> CallRecord {
    CallRecord {
        detail: None,
        ..call
    }
}

fn stored(call: &CallRecord) -> MockCallRow {
    let kind = match call.kind {
        CallKind::Call => "call",
        CallKind::System => "system",
    };
    MockCallRow {
        seq: call.seq,
        at: i64::try_from(call.at).unwrap_or(i64::MAX),
        kind: kind.into(),
        method: call.method.clone(),
        path: call.path.clone(),
        status: call.status,
        row: serde_json::to_string(&without_detail(call.clone())).unwrap_or_default(),
        detail: call
            .detail
            .as_ref()
            .and_then(|detail| serde_json::to_vec(detail).ok()),
    }
}
