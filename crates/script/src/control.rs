//! Shared between the script thread and whoever waits for the result: when to stop, and the tests with results.

use std::{
    sync::{
        Arc, Mutex, MutexGuard, PoisonError,
        atomic::{AtomicBool, Ordering},
    },
    time::{Duration, Instant},
};

use crate::TestResult;

/// Enough to gather the results after a script is stopped, while still stopping a user getter that runs forever at this step.
const FINISH_TIME: Duration = Duration::from_secs(1);

/// Time the script stands waiting for the user to answer. Not counted against the script's time limit.
#[derive(Default)]
pub(crate) struct Rest(Mutex<Resting>);

#[derive(Default)]
struct Resting {
    /// Number of things waiting for the user.
    count: u32,
    since: Option<Instant>,
    total: Duration,
}

impl Rest {
    pub(crate) fn begin(&self) {
        let mut rest = self.lock();
        rest.count += 1;
        rest.since.get_or_insert_with(Instant::now);
    }

    pub(crate) fn end(&self) {
        let mut rest = self.lock();
        rest.count = rest.count.saturating_sub(1);
        if rest.count == 0
            && let Some(since) = rest.since.take()
        {
            rest.total += since.elapsed();
        }
    }

    /// Includes the wait still going on.
    pub(crate) fn total(&self) -> Duration {
        let rest = self.lock();
        rest.total + rest.since.map_or(Duration::ZERO, |since| since.elapsed())
    }

    fn lock(&self) -> MutexGuard<'_, Resting> {
        self.0.lock().unwrap_or_else(PoisonError::into_inner)
    }
}

pub(crate) struct Control {
    cancelled: AtomicBool,
    skipped: AtomicBool,
    /// With the paused time at the moment the deadline was set, to later add only the new pause.
    deadline: Mutex<Option<(Instant, Duration)>>,
    rest: Arc<Rest>,
    /// With the place in the report. Kept here so a thread stuck in a built-in function does not lose the tests that ran.
    tests: Mutex<Vec<(u32, TestResult)>>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Stop {
    /// Nobody waits for the result anymore.
    Cancelled,
    /// `pm.execution.skipRequest()`.
    Skipped,
    Timeout,
    /// Only repeating timers are left.
    Idle,
}

impl Control {
    pub(crate) fn new(rest: Arc<Rest>) -> Self {
        Self {
            cancelled: AtomicBool::default(),
            skipped: AtomicBool::default(),
            deadline: Mutex::default(),
            rest,
            tests: Mutex::default(),
        }
    }

    pub(crate) fn cancel(&self) {
        self.cancelled.store(true, Ordering::Relaxed);
    }

    pub(crate) fn skip(&self) {
        self.skipped.store(true, Ordering::Relaxed);
    }

    pub(crate) fn set_deadline(&self, deadline: Option<Instant>) {
        let rested = self.rest.total();
        *self.deadline.lock().unwrap_or_else(PoisonError::into_inner) =
            deadline.map(|deadline| (deadline, rested));
    }

    pub(crate) fn deadline(&self) -> Option<Instant> {
        let (deadline, rested) = (*self.deadline.lock().unwrap_or_else(PoisonError::into_inner))?;
        let more = self.rest.total().saturating_sub(rested);
        Some(deadline.checked_add(more).unwrap_or(deadline))
    }

    pub(crate) fn stop(&self) -> Option<Stop> {
        if self.cancelled.load(Ordering::Relaxed) {
            Some(Stop::Cancelled)
        } else if self.skipped.load(Ordering::Relaxed) {
            Some(Stop::Skipped)
        } else if self
            .deadline()
            .is_some_and(|deadline| Instant::now() >= deadline)
        {
            Some(Stop::Timeout)
        } else {
            None
        }
    }

    pub(crate) fn add_test(&self, place: u32, result: TestResult) {
        self.tests
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .push((place, result));
    }

    /// The tests with results, in report order.
    pub(crate) fn take_tests(&self) -> Vec<TestResult> {
        let mut tests =
            std::mem::take(&mut *self.tests.lock().unwrap_or_else(PoisonError::into_inner));
        tests.sort_by_key(|(place, _)| *place);
        tests.into_iter().map(|(_, test)| test).collect()
    }

    /// Lets JavaScript run a little more to gather results.
    pub(crate) fn allow_finish(&self) {
        self.skipped.store(false, Ordering::Relaxed);
        self.set_deadline(Some(Instant::now() + FINISH_TIME));
    }
}
