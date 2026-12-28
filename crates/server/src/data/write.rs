//! A single writer thread: several jobs gathered into one transaction, each in its own `SAVEPOINT`,
//! answered only after `COMMIT`. Many times faster than letting each connection open its own
//! transaction.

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

/// What one batch of writes changed, to tell those waiting.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Changes {
    pub workspaces: HashSet<String>,
    /// Accounts whose rights or state just changed.
    pub accounts: HashSet<String>,
    /// Keys just revoked or disabled.
    pub credentials: HashSet<String>,
    /// Something that affects many people changed, so everyone has to look again.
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

/// The open transaction of one job.
pub struct Tx<'a> {
    pub db: &'a Connection,
    /// Milliseconds since 1970.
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
    /// Returns true when this job failed and what it wrote has to be rolled back.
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
            .unwrap_or_else(|_| Err(Trouble::Internal("a write panicked".into())));
        let failed = result.is_err();
        self.result = Some(result);
        failed
    }

    fn finish(self: Box<Self>, committed: Result<(), Trouble>) {
        let result = match (self.result, committed) {
            // The job's own error says more than the batch's.
            (Some(Err(own)), _) => Err(own),
            (_, Err(batch)) => Err(batch),
            (Some(done), Ok(())) => done,
            (None, Ok(())) => Err(Trouble::Internal("the write did not run".into())),
        };
        // Whoever was waiting has left, never mind.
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
    /// Called after every `COMMIT` that changed something.
    pub notify: Box<dyn Fn(Changes) + Send>,
    /// Starts a new epoch when the machine's clock jumps, because a virtual machine may just have
    /// returned to an old snapshot.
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

    /// Runs `work` in the shared transaction and returns the result once it is on disk.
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
            .unwrap_or_else(|_| Err(Trouble::Internal("the writer thread has stopped".into())))
    }
}

impl Drop for Writer {
    /// Finishes the accepted jobs before stopping.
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

/// Runs the waiting jobs in one transaction. Those not reached stay for the next batch.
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
            // On a full disk or a disk error SQLite rolls the whole transaction back by itself.
            if transaction.is_autocommit() {
                broken =
                    Some("SQLite aborted the transaction, usually because the disk is full".into());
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
    // If `commit` fails or is skipped, `Transaction` rolls back on leaving the function.
    if committed.is_ok() && !changes.is_empty() {
        (writing.notify)(changes);
    }
    for job in done {
        job.finish(committed.clone().map_err(Trouble::Internal));
    }
}

#[cfg(test)]
mod tests;
