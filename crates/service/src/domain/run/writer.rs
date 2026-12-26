//! Ghi kết quả xuống đĩa và báo cho giao diện, từng loạt một.

use std::{
    sync::{
        Arc,
        atomic::{AtomicU32, Ordering},
        mpsc::{Receiver, RecvTimeoutError},
    },
    time::{Duration, Instant},
};

use s1post_local::NewRunItem;
use s1post_store::RunBodies;

use super::{
    live::{Done, IDLE, Message},
    record::{Recorded, record},
    result::{RowOutcome, RunCounts, RunRow},
    tally::Tally,
};
use crate::{
    ApiError, AppEvent, ctx::Ctx, domain::request::report::millis, settings::HistorySettings,
    space::lock,
};

const BEAT: Duration = Duration::from_millis(100);
/// Loạt nào lớn hơn thế này thì ghi ngay, không đợi tới nhịp.
const BATCH: usize = 8 * 1024 * 1024;
/// Tổng số body giữ cho một lần chạy.
const BODIES: usize = 200 * 1024 * 1024;

pub(super) struct Writer {
    pub ctx: Ctx,
    pub run: i64,
    pub inbox: Receiver<Message>,
    pub now: Arc<AtomicU32>,
    pub started: Instant,
    pub bodies: RunBodies,
    pub limits: HistorySettings,
    pub batch: Batch,
    pub totals: Totals,
}

#[derive(Default)]
pub(super) struct Batch {
    rows: Vec<RunRow>,
    items: Vec<NewRunItem>,
    bytes: usize,
    /// Request đang chạy mà giao diện đã được báo.
    told: Option<u32>,
}

#[derive(Default)]
pub(super) struct Totals {
    pub counts: RunCounts,
    pub tally: Tally,
    pub dropped: u32,
    pub error: Option<String>,
    /// Số byte body đã giữ.
    pub kept: usize,
}

impl Writer {
    /// Chạy tới khi nhận [`Message::End`].
    pub fn work(mut self) -> Totals {
        let mut beat = Instant::now() + BEAT;
        loop {
            let left = beat.saturating_duration_since(Instant::now());
            match self.inbox.recv_timeout(left) {
                Ok(Message::Done(done)) => {
                    self.take(&done);
                    if self.batch.bytes < BATCH && Instant::now() < beat {
                        continue;
                    }
                }
                Err(RecvTimeoutError::Timeout) => {}
                Ok(Message::End) | Err(RecvTimeoutError::Disconnected) => {
                    self.flush();
                    return self.totals;
                }
            }
            self.flush();
            beat = Instant::now() + BEAT;
        }
    }

    fn take(&mut self, done: &Done) {
        let Recorded {
            row,
            mut detail,
            body,
        } = record(done, self.totals.counts.done);
        self.totals.counts.add(&row);
        self.totals.tally.add(&row);
        self.totals.tally.add_certificates(&detail.report);
        let body = body.filter(|body| !body.is_empty());
        let had_body = body.is_some();
        let body = body.and_then(|body| self.keep(&row, &body, done));
        detail.body_dropped = had_body && body.is_none();
        if detail.body_dropped {
            // Phần xem trước do script dựng từ body, nên không giữ body thì cũng không giữ nó.
            detail.report.visualizer = None;
        }
        let encoded = serde_json::to_string(&row).and_then(|text| {
            let detail = serde_json::to_vec(&detail)?;
            Ok((text, detail))
        });
        match encoded {
            Ok((text, detail)) => {
                self.batch.bytes += detail.len() + body.as_ref().map_or(0, Vec::len);
                self.batch.items.push(NewRunItem {
                    seq: row.seq,
                    row: text,
                    detail,
                    body,
                });
            }
            Err(error) => self.fail(error.into()),
        }
        self.batch.rows.push(row);
    }

    fn keep(&mut self, row: &RunRow, body: &[u8], done: &Done) -> Option<Vec<u8>> {
        let failed = matches!(row.outcome, RowOutcome::Failed | RowOutcome::Error);
        let wanted = match self.bodies {
            RunBodies::All => true,
            RunBodies::Failed => failed,
            RunBodies::None => false,
        };
        if !wanted || !self.limits.save_responses {
            return None;
        }
        if !self.limits.saves(body.len()) || self.totals.kept + body.len() > BODIES {
            self.totals.dropped += 1;
            return None;
        }
        self.totals.kept += body.len();
        lock(&done.scene.hider).response_body(body)
    }

    fn flush(&mut self) {
        let now = Some(self.now.load(Ordering::Relaxed)).filter(|now| *now != IDLE);
        let batch = std::mem::take(&mut self.batch);
        self.batch.told = now;
        if batch.rows.is_empty() && batch.told == now {
            return;
        }
        let elapsed = millis(self.started.elapsed());
        let counts = self.totals.counts;
        if !batch.items.is_empty() {
            // Ghi trước rồi mới báo, để cửa sổ mở kết quả ngay lúc đó không thiếu dòng nào.
            let written = serde_json::to_value(counts)
                .map_err(ApiError::from)
                .and_then(|counts| {
                    let db = self.ctx.db();
                    Ok(db.add_run_items(self.run, &batch.items, &counts, elapsed)?)
                });
            if let Err(error) = written {
                self.fail(error);
            }
        }
        self.ctx.emit(AppEvent::RunProgress {
            run: self.run,
            rows: batch.rows,
            counts,
            elapsed,
            now,
        });
    }

    fn fail(&mut self, error: ApiError) {
        self.totals.error.get_or_insert(error.message);
    }
}
