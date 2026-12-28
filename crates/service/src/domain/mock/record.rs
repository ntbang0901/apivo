//! Receives calls from the mock, logs them and tells the window in batches.

use std::{
    sync::{
        Arc, Mutex, PoisonError, RwLock,
        atomic::{AtomicU32, Ordering},
    },
    time::Duration,
};

use s1post_local::MockCallRow;
use s1post_mock::{CallRecord, Mask, MockCounts, Watcher};
use s1post_runner::Redactor;
use tokio::{sync::mpsc, task::JoinHandle};

use crate::{AppEvent, app::WeakApp};

/// Calls waiting to be written. When full, details are dropped rather than making the caller wait.
const QUEUE: usize = 1024;
/// Calls within this window are batched before writing and reporting.
const BATCH: Duration = Duration::from_millis(100);
/// More than this in one batch only reports the count; the window rereads.
const SHOWN: usize = 200;

/// The masker, replaced when workspace variables change.
pub(super) struct Hidden(pub RwLock<Redactor>);

impl Hidden {
    pub fn replace(&self, redactor: Redactor) {
        *self.0.write().unwrap_or_else(PoisonError::into_inner) = redactor;
    }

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

/// Waits for a just stopped mock's log to be written, so an immediate read is complete.
pub(crate) async fn settled(written: JoinHandle<()>) {
    // A hanging connection may keep the mock longer; the rest is written later.
    let _ = tokio::time::timeout(Duration::from_secs(2), written).await;
}

/// Starts logging a run. Writes the rest when the mock drops the `Recorder`.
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
                        .note(&format!("could not write the mock log: {error}"));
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
    MockCallRow {
        seq: call.seq,
        at: i64::try_from(call.at).unwrap_or(i64::MAX),
        kind: call.kind.name().into(),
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
