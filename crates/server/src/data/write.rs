//! Một luồng ghi duy nhất: gom nhiều việc vào một giao dịch, mỗi việc một `SAVEPOINT`, và chỉ trả lời
//! sau khi `COMMIT` xong. Nhanh hơn nhiều lần so với để mỗi kết nối tự mở giao dịch.

use std::{
    cell::RefCell,
    collections::{HashSet, VecDeque},
    panic::{AssertUnwindSafe, catch_unwind},
    sync::{Arc, mpsc},
    thread,
    time::{Duration, Instant, SystemTime},
};

use rusqlite::{Connection, TransactionBehavior};
use tokio::sync::oneshot;

use super::{Blobs, epoch};
use crate::{clock::Clock, door::error::Trouble};

const QUEUE: usize = 256;
const BATCH: usize = 64;
const WATCH: Duration = Duration::from_secs(10);

/// Những gì một đợt ghi vừa đổi, để báo cho người đang chờ.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Changes {
    pub workspaces: HashSet<String>,
    /// Tài khoản vừa đổi quyền hay trạng thái.
    pub accounts: HashSet<String>,
    /// Khóa vừa bị thu hay tắt.
    pub credentials: HashSet<String>,
    /// Đổi thứ đụng tới nhiều người, ai cũng phải xem lại.
    pub everyone: bool,
}

impl Changes {
    pub fn is_empty(&self) -> bool {
        *self == Self::default()
    }

    fn merge(&mut self, other: Self) {
        self.workspaces.extend(other.workspaces);
        self.accounts.extend(other.accounts);
        self.credentials.extend(other.credentials);
        self.everyone |= other.everyone;
    }
}

/// Giao dịch đang mở của một việc.
pub struct Tx<'a> {
    pub db: &'a Connection,
    /// Mili giây từ 1970.
    pub now: i64,
    pub blobs: &'a Blobs,
    changes: RefCell<Changes>,
}

impl<'a> Tx<'a> {
    pub fn new(db: &'a Connection, now: i64, blobs: &'a Blobs) -> Self {
        Self {
            db,
            now,
            blobs,
            changes: RefCell::default(),
        }
    }

    pub fn changed(&self, mark: impl FnOnce(&mut Changes)) {
        mark(&mut self.changes.borrow_mut());
    }
}

trait Job: Send {
    /// Trả đúng khi việc này hỏng, cần quay lui phần nó đã ghi.
    fn run(&mut self, tx: &Tx) -> bool;
    fn finish(self: Box<Self>, committed: Result<(), Trouble>);
}

struct Typed<T, F> {
    work: Option<F>,
    result: Option<Result<T, Trouble>>,
    reply: oneshot::Sender<Result<T, Trouble>>,
}

impl<T: Send, F: FnOnce(&Tx) -> Result<T, Trouble> + Send> Job for Typed<T, F> {
    fn run(&mut self, tx: &Tx) -> bool {
        let Some(work) = self.work.take() else {
            return true;
        };
        let result = catch_unwind(AssertUnwindSafe(|| work(tx)))
            .unwrap_or_else(|_| Err(Trouble::Internal("một việc ghi bị panic".into())));
        let failed = result.is_err();
        self.result = Some(result);
        failed
    }

    fn finish(self: Box<Self>, committed: Result<(), Trouble>) {
        let result = match (self.result, committed) {
            // Lỗi của riêng việc này nói rõ hơn lỗi của cả đợt.
            (Some(Err(own)), _) => Err(own),
            (_, Err(batch)) => Err(batch),
            (Some(done), Ok(())) => done,
            (None, Ok(())) => Err(Trouble::Internal("việc ghi chưa chạy".into())),
        };
        // Người chờ đã bỏ đi thì thôi.
        let _ = self.reply.send(result);
    }
}

pub struct Writer {
    queue: Option<mpsc::SyncSender<Box<dyn Job>>>,
    thread: Option<thread::JoinHandle<()>>,
}

pub struct Writing {
    pub db: Connection,
    pub clock: Clock,
    pub blobs: Arc<Blobs>,
    /// Gọi sau mỗi `COMMIT` có đổi gì đó.
    pub notify: Box<dyn Fn(Changes) + Send>,
    /// Mở đời mới khi đồng hồ của máy nhảy, vì máy ảo có thể vừa quay về ảnh chụp cũ.
    pub watch_clock: bool,
}

impl Writer {
    pub fn start(writing: Writing) -> Result<Self, Trouble> {
        let (queue, jobs) = mpsc::sync_channel(QUEUE);
        let thread = thread::Builder::new()
            .name("s1post-writer".into())
            .spawn(move || run(writing, &jobs))?;
        Ok(Self {
            queue: Some(queue),
            thread: Some(thread),
        })
    }

    /// Chạy `work` trong giao dịch chung và trả kết quả sau khi đã nằm trên đĩa.
    pub async fn run<T: Send + 'static>(
        &self,
        work: impl FnOnce(&Tx) -> Result<T, Trouble> + Send + 'static,
    ) -> Result<T, Trouble> {
        let (reply, answer) = oneshot::channel();
        let job = Typed {
            work: Some(work),
            result: None,
            reply,
        };
        let queue = self.queue.as_ref().ok_or_else(Trouble::busy)?;
        queue.try_send(Box::new(job)).map_err(|_| Trouble::busy())?;
        answer
            .await
            .unwrap_or_else(|_| Err(Trouble::Internal("luồng ghi đã dừng".into())))
    }
}

impl Drop for Writer {
    /// Ghi nốt những việc đã nhận rồi mới dừng.
    fn drop(&mut self) {
        drop(self.queue.take());
        if let Some(thread) = self.thread.take() {
            let _ = thread.join();
        }
    }
}

fn run(mut writing: Writing, jobs: &mpsc::Receiver<Box<dyn Job>>) {
    let mut waiting: VecDeque<Box<dyn Job>> = VecDeque::new();
    let mut seen = (SystemTime::now(), Instant::now());
    loop {
        if waiting.is_empty() {
            match jobs.recv_timeout(WATCH) {
                Ok(job) => waiting.push_back(job),
                Err(mpsc::RecvTimeoutError::Timeout) => {}
                Err(mpsc::RecvTimeoutError::Disconnected) => return,
            }
        }
        while waiting.len() < BATCH {
            let Ok(job) = jobs.try_recv() else { break };
            waiting.push_back(job);
        }
        if writing.watch_clock {
            let now = (SystemTime::now(), Instant::now());
            if now.1.duration_since(seen.1) >= WATCH {
                if epoch::jumped(seen, now)
                    && let Err(error) = epoch::start(&writing.db, writing.clock.now())
                {
                    crate::log::problem(&error.to_string());
                }
                seen = now;
            }
        }
        if !waiting.is_empty() {
            batch(&mut writing, &mut waiting);
        }
    }
}

/// Chạy các việc đang chờ trong một giao dịch. Việc chưa kịp chạy thì ở lại cho đợt sau.
fn batch(writing: &mut Writing, waiting: &mut VecDeque<Box<dyn Job>>) {
    let now = writing.clock.now();
    let transaction = match writing
        .db
        .transaction_with_behavior(TransactionBehavior::Immediate)
    {
        Ok(transaction) => transaction,
        Err(error) => {
            let text = error.to_string();
            for job in waiting.drain(..) {
                job.finish(Err(Trouble::Internal(text.clone())));
            }
            return;
        }
    };
    let mut done = vec![];
    let mut changes = Changes::default();
    let mut broken = None;
    while done.len() < BATCH && broken.is_none() {
        let Some(mut job) = waiting.pop_front() else {
            break;
        };
        let tx = Tx::new(&transaction, now, &writing.blobs);
        if let Err(error) = transaction.execute_batch("SAVEPOINT job") {
            broken = Some(error.to_string());
        } else {
            let failed = job.run(&tx);
            // Đầy ổ hay lỗi đĩa thì SQLite tự quay lui cả giao dịch.
            if transaction.is_autocommit() {
                broken = Some("giao dịch bị SQLite hủy, thường là do hết chỗ trên đĩa".into());
            } else {
                let end = if failed {
                    "ROLLBACK TO job; RELEASE job"
                } else {
                    changes.merge(tx.changes.take());
                    "RELEASE job"
                };
                if let Err(error) = transaction.execute_batch(end) {
                    broken = Some(error.to_string());
                }
            }
        }
        done.push(job);
    }
    let committed = match broken {
        Some(error) => Err(error),
        None => transaction.commit().map_err(|error| error.to_string()),
    };
    // `commit` hỏng hay bị bỏ qua thì `Transaction` tự quay lui khi ra khỏi hàm.
    if committed.is_ok() && !changes.is_empty() {
        (writing.notify)(changes);
    }
    for job in done {
        job.finish(committed.clone().map_err(Trouble::Internal));
    }
}

#[cfg(test)]
mod tests;
